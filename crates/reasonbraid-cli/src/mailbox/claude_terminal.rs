//! Exclusive ownership for Claude Code sessions started by this host.

use super::{
    listener_path, mailbox_role_name,
    operator_alerts::{
        decode_operator, deliver_exact, delivery_digest, verify_source, OperatorAlertHarness,
    },
    role_mailbox, run_listener_start_when, stop_after_native_exit,
    terminal_process::ChildIdentity,
    HostWakeHarness, ListenerNativeSession, ListenerSessionExit, ListenerStartCondition,
};
use crate::{state_store, state_store::MailboxRecord, CliError, Config, StateFile};
use reasonbraid_core::UtcTimestamp;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Stdio,
};
use tokio::{io::AsyncWriteExt, process::Command};
use uuid::Uuid;

mod refusals;

const OWNER: &str = "claude-terminal-owner";
const ADMISSION: &str = "claude-terminal-admission";
const FAILURE: &str = "claude-terminal-api-failure";
const REFUSAL: &str = "claude-terminal-refusal";
const LAUNCH_ID: &str = "REASONBRAID_CLAUDE_LAUNCH_ID";
const TERMINAL_ROLE: &str = "REASONBRAID_CLAUDE_TERMINAL_ROLE";
const TERMINAL_CLI: &str = "REASONBRAID_CLAUDE_TERMINAL_RB";
const HOOK_LIMIT: u64 = 1024 * 1024;
const INITIALIZE: &[u8] = concat!(
    r#"{"type":"control_request","request_id":"reasonbraid-initialize","request":{"subtype":"initialize"}}"#,
    "\n"
).as_bytes();

enum Launch<'a> {
    Terminal(&'a Path),
    Recovery { managed_grant: Option<&'a str> },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    role_id: String,
    workspace: PathBuf,
    config_dir: PathBuf,
    session_id: String,
    #[serde(default)]
    admission_owner: Option<AdmissionOwner>,
    process: Process,
}

impl Binding {
    fn can_resume(&self) -> bool {
        match &self.process {
            Process::Exited { .. } => true,
            Process::Running { child } => child.departed(),
            Process::Launching => false,
        }
    }
}

#[derive(Deserialize, Serialize)]
struct AdmissionOwner {
    #[serde(with = "super::canonical_uuid")]
    id: Uuid,
    inherited: Option<AdmissionPhase>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum AdmissionPhase {
    Idle,
    Working,
    Held,
}

#[derive(Deserialize, Serialize)]
struct Admission {
    session_id: String,
    #[serde(with = "super::canonical_uuid")]
    launch_id: Uuid,
    phase: AdmissionPhase,
}

fn decode_admission(bytes: Option<Vec<u8>>) -> Result<Option<Admission>, CliError> {
    bytes
        .map(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|_| CliError::state("Invalid Claude Code wake admission record.".into()))
        })
        .transpose()
}

fn current_phase(binding: &Binding, admission: Option<Admission>) -> Option<AdmissionPhase> {
    let owner = binding.admission_owner.as_ref()?;
    let admission = admission?;
    (admission.session_id == binding.session_id && admission.launch_id == owner.id)
        .then_some(admission.phase)
}

fn saved_phase(path: &Path, binding: &Binding) -> Result<Option<AdmissionPhase>, CliError> {
    Ok(current_phase(
        binding,
        decode_admission(MailboxRecord::read_current(&path.join(ADMISSION))?)?,
    ))
}

fn current_launch(
    path: &Path,
    role_id: &str,
    session_id: &str,
    launch_id: Uuid,
) -> Result<Option<Binding>, CliError> {
    let Some(owner) = MailboxRecord::reader(&path.join(OWNER))? else {
        return Ok(None);
    };
    let Some(binding) = decode(owner.read_current()?.as_deref())? else {
        return Ok(None);
    };
    let same = binding.role_id == role_id
        && binding.session_id == session_id
        && binding
            .admission_owner
            .as_ref()
            .is_some_and(|entry| entry.id == launch_id)
        && !matches!(&binding.process, Process::Exited { .. })
        && owner.is_owned()?;
    Ok(same.then_some(binding))
}

/// Read or record admission for the mod running under the exact current owner.
pub fn admission(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    session_id: &str,
    launch_id: Uuid,
    phase: Option<AdmissionPhase>,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let changed = || CliError::state("The Claude Code wake admission owner changed.".into());
    let record = MailboxRecord::open_with_observers(&path.join(ADMISSION))?;
    let binding = current_launch(&path, &role.id, session_id, launch_id)?.ok_or_else(changed)?;
    let admission_owner = binding.admission_owner.as_ref().ok_or_else(changed)?;
    let phase = if let Some(phase) = phase {
        let admission = Admission {
            session_id: session_id.into(),
            launch_id,
            phase,
        };
        let bytes = serde_json::to_vec(&admission)
            .map_err(|_| CliError::state("Could not encode Claude Code wake admission.".into()))?;
        record.publish(&bytes)?;
        Some(phase)
    } else {
        current_phase(&binding, decode_admission(record.load()?)?).or(admission_owner.inherited)
    };
    Ok(json!({"phase":phase}).to_string())
}

#[derive(Deserialize)]
struct SessionHook {
    hook_event_name: String,
    session_id: String,
    cwd: PathBuf,
    reason: Option<String>,
    source: Option<String>,
    error: Option<ApiFailure>,
    turn_id: Option<String>,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ApiFailure {
    RateLimit,
    AuthenticationFailed,
    OauthOrgNotAllowed,
    AccountOnHold,
    BillingError,
    InvalidRequest,
    ModelNotFound,
    ServerError,
    MaxOutputTokens,
    CloudCredentialError,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FailureObservation {
    session_id: String,
    #[serde(with = "super::canonical_uuid")]
    launch_id: Uuid,
    error: ApiFailure,
    observed_at: UtcTimestamp,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RefusalObservation {
    session_id: String,
    #[serde(with = "super::canonical_uuid")]
    launch_id: Uuid,
    turn_id: String,
    observed_at: UtcTimestamp,
}

enum HookAction {
    Exit,
    Resume,
    ReportFailure(ApiFailure),
    ReportRefusal(String),
}

fn read_observation<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, CliError> {
    MailboxRecord::read_current(path)?
        .map(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|_| CliError::state("Invalid Claude Code terminal observation.".into()))
        })
        .transpose()
}

/// Observe Claude Code's native callbacks under the exact terminal owner.
pub async fn session_hook(
    cfg: &Config,
    state: &StateFile,
    explicit_server: bool,
) -> Result<String, CliError> {
    let Ok(name) = std::env::var(TERMINAL_ROLE) else {
        return Ok(String::new());
    };
    let Some(launch_id) = std::env::var(LAUNCH_ID)
        .ok()
        .and_then(|value| Uuid::parse_str(&value).ok())
    else {
        return Ok(String::new());
    };
    let hook: SessionHook = serde_json::from_reader(std::io::stdin().lock().take(HOOK_LIMIT))
        .map_err(|_| CliError::usage("Invalid Claude Code session hook input.".into()))?;
    let action = match (
        hook.hook_event_name.as_str(),
        hook.reason.as_deref(),
        hook.source.as_deref(),
    ) {
        ("SessionEnd", Some("prompt_input_exit"), _) => HookAction::Exit,
        ("SessionStart", _, Some("resume")) => HookAction::Resume,
        ("StopFailure", _, _) => HookAction::ReportFailure(hook.error.unwrap_or_default()),
        ("ReasonBraidTurnComplete", Some("refusal"), _) => {
            let turn = hook.turn_id.filter(|turn| {
                !turn.is_empty() && turn.len() <= 128 && !turn.chars().any(char::is_control)
            });
            HookAction::ReportRefusal(
                turn.ok_or_else(|| CliError::usage("Invalid Claude Code turn identity.".into()))?,
            )
        }
        _ => return Ok(String::new()),
    };
    let session_id = hook.session_id;
    let (api, role) = role_mailbox(cfg, state, Some(&name), explicit_server)?;
    let root = state_store::mailbox_workspace_root()?;
    let path = listener_path(cfg, &api, &role);
    let managed = path.join("managed");
    // Serialize the launch check with a replacement terminal publishing its identity.
    let admission = MailboxRecord::open_with_observers(&path.join(ADMISSION))?;
    let Some(binding) = current_launch(&path, &role.id, &session_id, launch_id)? else {
        return Ok(String::new());
    };
    if hook.cwd.strip_prefix(&root).ok() != Some(binding.workspace.as_path()) {
        return Ok(String::new());
    }

    match action {
        HookAction::ReportFailure(error) => {
            let observation = FailureObservation {
                session_id: binding.session_id,
                launch_id,
                error,
                observed_at: UtcTimestamp::now(),
            };
            let bytes = serde_json::to_vec(&observation).map_err(|_| {
                CliError::state("Could not encode the Claude Code failure observation.".into())
            })?;
            MailboxRecord::open_with_observers(&path.join(FAILURE))?.publish(&bytes)?;
        }
        HookAction::ReportRefusal(turn_id) => {
            let observation = RefusalObservation {
                session_id,
                launch_id,
                turn_id,
                observed_at: UtcTimestamp::now(),
            };
            refusals::retain(&path.join(REFUSAL), &role.id, observation)?;
        }
        HookAction::Exit => {
            let native = ListenerNativeSession::new(HostWakeHarness::Claude, session_id)?;
            stop_after_native_exit(&path, native)?;
        }
        HookAction::Resume => {
            let native = ListenerNativeSession::new(HostWakeHarness::Claude, session_id)?;
            let exit = ListenerSessionExit::for_native(&managed, &native)?;
            // The mod also needs admission when this same native session opens.
            // The detached supervisor rechecks the captured exit under its control lock.
            drop(admission);
            if let Some(exit) = exit {
                run_listener_start_when(
                    cfg,
                    state,
                    Some(&name),
                    explicit_server,
                    ListenerStartCondition::AfterSessionExit(exit),
                )
                .await?;
            }
        }
    }
    // SessionStart hook stdout would become model context.
    Ok(String::new())
}

pub(super) struct RecoveryTarget {
    pub session_id: String,
    pub workspace: PathBuf,
    pub config_dir: PathBuf,
    pub available: bool,
    pub admission: Option<AdmissionPhase>,
}

pub(super) fn recovery_target(path: &Path) -> Result<Option<RecoveryTarget>, CliError> {
    let Some(record) = MailboxRecord::reader(&path.join(OWNER))? else {
        return Ok(None);
    };
    let Some(binding) = decode(record.read_current()?.as_deref())? else {
        return Ok(None);
    };
    let available = !record.is_owned()? && binding.can_resume();
    let admission = saved_phase(path, &binding)?;
    Ok(Some(RecoveryTarget {
        session_id: binding.session_id,
        workspace: binding.workspace,
        config_dir: binding.config_dir,
        available,
        admission,
    }))
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
enum Process {
    Launching,
    Running { child: ChildIdentity },
    Exited { successful: bool },
}

fn decode(bytes: Option<&[u8]>) -> Result<Option<Binding>, CliError> {
    let invalid = || CliError::state("Invalid managed Claude Code terminal owner.".into());
    let Some(bytes) = bytes else { return Ok(None) };
    let owner: Option<Binding> = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if let Some(binding) = &owner {
        if !Uuid::parse_str(&binding.session_id)
            .is_ok_and(|id| id.to_string() == binding.session_id)
        {
            return Err(invalid());
        }
    }
    Ok(owner)
}

fn save(record: &MailboxRecord, binding: &Binding) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(binding).map_err(|_| {
        CliError::state("Could not serialize the managed Claude Code terminal owner.".into())
    })?;
    record.publish(&bytes)
}

pub(super) fn profile(root: &Path, relative: &Path) -> Result<PathBuf, CliError> {
    let invalid = || {
        CliError::usage(
            "Supply an existing private, ignored Claude Code configuration directory in this worktree.".into(),
        )
    };
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(invalid());
    }
    let path = root.join(relative);
    if MailboxRecord::reader(&path)?.is_none() {
        return Err(invalid());
    }
    let metadata = path.metadata().map_err(|_| invalid())?;
    if metadata.mode() & 0o077 != 0 || metadata.uid() != rustix::process::geteuid().as_raw() {
        return Err(invalid());
    }
    let mut git = std::process::Command::new("git");
    for (name, _) in
        std::env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("GIT_"))
    {
        git.env_remove(name);
    }
    let ignored = git
        .current_dir(root)
        .args(["check-ignore", "-q", "--"])
        .arg(relative)
        .status()
        .map_err(|_| invalid())?;
    if !ignored.success() {
        return Err(invalid());
    }
    Ok(path)
}

pub(super) fn work_directory(root: &Path) -> Result<(PathBuf, PathBuf), CliError> {
    let directory = std::env::current_dir().map_err(|error| {
        CliError::state(format!(
            "Could not resolve the Claude Code work directory: {error}"
        ))
    })?;
    let workspace = directory
        .strip_prefix(root)
        .map_err(|_| {
            CliError::usage("Run the Claude Code terminal from the authorized worktree.".into())
        })?
        .to_path_buf();
    Ok((directory, workspace))
}

/// Start or resume the exact session registered by this launcher for the saved role.
pub async fn run(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    config_dir: &Path,
) -> Result<String, CliError> {
    launch(
        cfg,
        state,
        selected_role,
        explicit_server,
        Launch::Terminal(config_dir),
    )
    .await
}

/// Reopen an owned conversation and give its existing mod the same lifecycle.
pub async fn recover(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    managed_grant: Option<&str>,
) -> Result<String, CliError> {
    launch(
        cfg,
        state,
        selected_role,
        explicit_server,
        Launch::Recovery { managed_grant },
    )
    .await
}

async fn launch(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    requested: Launch<'_>,
) -> Result<String, CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let root = state_store::mailbox_workspace_root()?;
    let (workdir, workspace) = work_directory(&root)?;
    let recovery = matches!(&requested, Launch::Recovery { .. });
    let terminal_cli = (!recovery)
        .then(std::env::current_exe)
        .transpose()
        .map_err(|error| CliError::state(format!("Could not locate rb: {error}")))?;
    let (terminal_profile, managed_grant) = match requested {
        Launch::Terminal(config_dir) => (Some((config_dir, profile(&root, config_dir)?)), None),
        Launch::Recovery { managed_grant } => (None, managed_grant),
    };
    let path = listener_path(cfg, &api, &role);
    let owner = MailboxRecord::open_with_observers(&path.join(OWNER))?;
    let previous = owner.load()?;
    let existing = decode(previous.as_deref())?;
    let first_configuration = (existing.is_none() && !recovery)
        .then(|| super::claude_wake::configuration_lock(&path))
        .transpose()?;
    let (mut binding, session_flag, config) = match existing {
        Some(binding) => {
            if binding.role_id != role.id
                || binding.workspace != workspace
                || terminal_profile
                    .as_ref()
                    .is_some_and(|(path, _)| binding.config_dir != *path)
            {
                return Err(CliError::usage(
                    "Use the saved Claude Code role, work directory and configuration directory."
                        .into(),
                ));
            }
            if !binding.can_resume() {
                return Err(CliError::state(
                    "The previous Claude Code owner is still live or could not be verified.".into(),
                ));
            }
            let config = match terminal_profile {
                Some((_, config)) => config,
                None => profile(&root, &binding.config_dir)?,
            };
            (binding, "--resume", config)
        }
        None => {
            let (config_dir, config) = terminal_profile.ok_or_else(|| {
                CliError::usage("This role has no host-owned Claude Code session to resume.".into())
            })?;
            let session_id =
                super::claude_wake::first_session(&path, &role.id, &workspace, config_dir)?
                    .unwrap_or_else(|| Uuid::now_v7().to_string());
            (
                Binding {
                    role_id: role.id.clone(),
                    workspace,
                    config_dir: config_dir.into(),
                    session_id,
                    admission_owner: None,
                    process: Process::Launching,
                },
                "--session-id",
                config,
            )
        }
    };
    let temporary = root.join(&path).join("claude-terminal-temp");
    drop(MailboxRecord::open(&temporary)?);
    let admission = MailboxRecord::open_with_observers(&path.join(ADMISSION))?;
    let phase = current_phase(&binding, decode_admission(admission.load()?)?);
    if let Some(revision) = managed_grant {
        super::claude_wake::authorize_launch(
            &path,
            &role.id,
            &binding.session_id,
            revision,
            phase,
        )?;
    }

    let launch_id = Uuid::now_v7();
    let inherited = binding
        .admission_owner
        .as_ref()
        .map(|_| phase.unwrap_or(AdmissionPhase::Held));
    binding.admission_owner = Some(AdmissionOwner {
        id: launch_id,
        inherited,
    });
    binding.process = Process::Launching;
    save(&owner, &binding)?;
    drop(first_configuration);
    drop(admission);
    let mut command = Command::new("claude");
    if recovery {
        command.env_remove(TERMINAL_ROLE).env_remove(TERMINAL_CLI);
        command.args([
            "--print",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
        ]);
    } else if let Some(rb) = terminal_cli {
        command.env(TERMINAL_ROLE, name).env(TERMINAL_CLI, rb);
    }
    let child = command
        .arg(session_flag)
        .arg(&binding.session_id)
        .current_dir(workdir)
        .env("CLAUDE_CONFIG_DIR", config)
        .env("CLAUDE_CODE_DISABLE_AGENT_VIEW", "1")
        .env("DISABLE_AUTOUPDATER", "1")
        .env(LAUNCH_ID, launch_id.to_string())
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .env("REASONBRAID_CLI_STATE", root.join(&cfg.state_dir))
        .env("REASONBRAID_SERVER", &api.base)
        .stdin(if recovery {
            Stdio::piped()
        } else {
            Stdio::inherit()
        })
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            owner.publish(previous.as_deref().unwrap_or(b"null"))?;
            return Err(CliError::state(format!(
                "Could not launch Claude Code: {error}"
            )));
        }
    };
    // A wrapper that disappears after spawn must leave a durable owner or an
    // uncertain launch, so a second wrapper cannot start an overlapping process.
    let identity = child.id().and_then(ChildIdentity::capture).ok_or_else(|| {
        CliError::state("Could not verify the native Claude Code process owner.".into())
    })?;
    binding.process = Process::Running { child: identity };
    save(&owner, &binding)?;
    // Keep the stream open without sending a user message. The installed mod
    // retains responsibility for admission, payloads and native wake receipts.
    let stream = if recovery {
        let mut input = child.stdin.take().ok_or_else(|| {
            CliError::state("Could not open Claude Code's initialization input.".into())
        })?;
        input.write_all(INITIALIZE).await.map_err(|error| {
            CliError::state(format!(
                "Could not initialize the resumed Claude Code session: {error}"
            ))
        })?;
        Some(input)
    } else {
        None
    };
    let exit = child.wait().await.map_err(|error| {
        CliError::state(format!(
            "Could not observe the Claude Code process exit: {error}"
        ))
    })?;
    drop(stream);
    binding.process = Process::Exited {
        successful: exit.success(),
    };
    save(&owner, &binding)?;
    if exit.success() {
        Ok(String::new())
    } else {
        Err(CliError::state(format!("Claude Code exited with {exit}.")))
    }
}

/// List exact terminal refusals from the selected role's local observation record.
pub fn list_refusals(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role).join(REFUSAL);
    let alerts = refusals::list(&path, &role.id)?;
    Ok(json!({"harness":"claude_code","alerts":alerts}).to_string())
}

/// Send one retained refusal through the separately approved Claude Code operator route.
pub async fn deliver_refusal(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    alert_id: &str,
) -> Result<String, CliError> {
    let (api, role) = verify_source(cfg, state, selected_role, explicit_server).await?;
    let path = listener_path(cfg, &api, &role);
    if !refusals::contains(&path.join(REFUSAL), &role.id, alert_id)? {
        return Err(CliError::usage(
            "Alert is absent from the retained Claude Code refusals.".into(),
        ));
    }
    let approval = OperatorAlertHarness::Claude.approval_record(&path);
    let missing =
        || CliError::usage("This role has no approved Claude Code alert operator.".into());
    if MailboxRecord::read_current(&approval)?.is_none() {
        return Err(missing());
    }
    // Keep approval stable through receipt recovery and the authorized send.
    let route = MailboxRecord::open_with_observers(&approval)?;
    let operator = decode_operator(route.load()?)?.ok_or_else(missing)?;
    if operator.to_string() == role.id {
        return Err(CliError::usage(
            "Choose a separate operator mailbox for the alert.".into(),
        ));
    }
    let digest = delivery_digest(&role, operator, alert_id);
    let receipt_path = path.join("claude-refusal-deliveries").join(&digest);
    let key = format!("claude-refusal-v1-{digest}");
    let notice = format!(
        "ReasonBraid observed a Claude Code refusal for role {}. \
         Retained alert {alert_id}. Review the retained alert before taking further action.",
        role.id,
    );
    let message_id = deliver_exact(&receipt_path, &api, &role, operator, &key, &notice).await?;
    Ok(json!({"harness":"claude_code","alert_id":alert_id,"message_id":message_id}).to_string())
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(record) = MailboxRecord::reader(&path.join(OWNER))? else {
        return Ok(None);
    };
    let Some(binding) = decode(record.read_current()?.as_deref())? else {
        return Ok(None);
    };
    let owned = record.is_owned()?;
    let phase = match &binding.process {
        Process::Launching if owned => "launching",
        Process::Running { .. } if owned => "running",
        Process::Running { child } if child.departed() => "departed",
        Process::Exited { successful: true } => "exited",
        Process::Exited { successful: false } => "failed",
        _ => "owner_unverified",
    };
    let mut status = json!({"session_id": binding.session_id, "state": phase});
    let from_current_launch = |session_id: &str, launch_id| {
        session_id == binding.session_id
            && binding
                .admission_owner
                .as_ref()
                .is_some_and(|owner| owner.id == launch_id)
    };
    match read_observation::<FailureObservation>(&path.join(FAILURE)) {
        Ok(Some(failure)) if from_current_launch(&failure.session_id, failure.launch_id) => {
            status["last_api_failure"] =
                json!({"error":failure.error,"observed_at":failure.observed_at});
        }
        Err(_) => status["last_api_failure"] = json!({"state":"unavailable"}),
        Ok(_) => {}
    }
    match refusals::latest(&path.join(REFUSAL), &binding.role_id) {
        Ok(Some(refusal)) if from_current_launch(&refusal.session_id, refusal.launch_id) => {
            status["last_refusal"] =
                json!({"turn_id":refusal.turn_id,"observed_at":refusal.observed_at});
        }
        Err(_) => status["last_refusal"] = json!({"state":"unavailable"}),
        Ok(_) => {}
    }
    Ok(Some(status))
}
