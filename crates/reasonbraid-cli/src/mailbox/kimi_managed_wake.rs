//! Dispatch saved Kimi wakes from the managed mailbox subscription.

use super::{
    events::can_reconnect,
    kimi_acp::{self, DispatchError, Grant, KimiReceiptAction, Status},
    kimi_cli, listener_path, role_mailbox, stop_after_native_exit,
    terminal_process::ChildIdentity,
    HostWakeHarness, ListenerNativeSession,
};
use crate::{
    bootstrap_state::canonical_server,
    state_store::{mailbox_workspace_root, read_mailbox_host_profile, MailboxRecord},
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{AgentRoleId, TenantId, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    process::Command,
    sync::watch,
    time::{sleep_until, Instant},
};
use uuid::Uuid;

const GRANT: &str = "kimi-managed-wake";
const OUTCOME: &str = "kimi-managed-wake-outcome";
const TERMINAL_OWNER: &str = "kimi-terminal-owner";
const TERMINAL_CHILD: &str = "kimi-terminal-child";
const TERMINAL_DEPARTURE: &str = "kimi-terminal-departure";
const OBSERVE_INTERVAL: Duration = Duration::from_secs(2);
const MAX_WAKE_RETRIES: u8 = 3;

#[derive(Deserialize, Serialize)]
struct ManagedGrant {
    generation: String,
    launch_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaces_launch_id: Option<String>,
    workspace: PathBuf,
    grant: Grant,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EnrollmentProfile {
    server: String,
    tenant_id: TenantId,
    role: String,
    launch_id: String,
    grant: Grant<Option<AgentRoleId>>,
}

impl EnrollmentProfile {
    pub(super) fn into_native_session(self) -> String {
        self.grant.session_id
    }

    pub(super) const ENVIRONMENT: &str = "REASONBRAID_KIMI_ONBOARDING_PROFILE";

    pub(super) fn from_path(
        path: &Path,
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Self, CliError> {
        let invalid = || CliError::usage("Invalid host Kimi Code onboarding profile.".into());
        let mut profile: Self =
            serde_json::from_slice(&read_mailbox_host_profile(path)?).map_err(|_| invalid())?;
        if canonical_server(&profile.server)? != server
            || profile.tenant_id != tenant
            || profile.role != role
        {
            return Err(CliError::usage(
                "The host Kimi Code onboarding profile identifies a different mailbox enrollment."
                    .into(),
            ));
        }
        let launch_id = Uuid::parse_str(&profile.launch_id).map_err(|_| invalid())?;
        if launch_id.is_nil() {
            return Err(invalid());
        }
        profile.launch_id = launch_id.to_string();
        profile.grant.validate()?;
        Ok(profile)
    }

    pub(super) fn install(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<bool, CliError> {
        let path = listener_path(cfg, api, role);
        let _configuration = MailboxRecord::open(&path.join("managed-wake-config"))?;
        if ManagedGrant::read(&path)?.is_some() {
            return Ok(false);
        }
        let grant = self.grant.bind(&role.id)?;
        check_conflicts(&path, &grant)?;
        let managed = ManagedGrant::prepare(grant, self.launch_id)?;
        kimi_cli::pair_for_enrollment(&path, &managed.grant.session_id, managed.launch_id.clone())?;
        managed.publish(&path)?;
        Ok(true)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TerminalChild {
    launch_id: String,
    session_id: String,
    identity: ChildIdentity,
}

impl TerminalChild {
    fn departed(
        path: &Path,
        session: &str,
        launch: &str,
    ) -> Result<Option<ChildIdentity>, CliError> {
        let Some(bytes) = MailboxRecord::read_current(&path.join(TERMINAL_CHILD))? else {
            return Ok(None);
        };
        let child: Self = serde_json::from_slice(&bytes)
            .map_err(|_| CliError::state("Invalid managed Kimi child identity.".into()))?;
        let exact_departure =
            child.session_id == session && child.launch_id == launch && child.identity.departed();
        Ok(exact_departure.then_some(child.identity))
    }
}

#[derive(Deserialize, Serialize)]
struct TerminalDeparture {
    launch_id: String,
    session_id: String,
}

#[derive(Clone, Eq, PartialEq)]
enum CloseEvidence {
    Recorded(UtcTimestamp),
    ProcessDeparture(ChildIdentity),
}

impl ManagedGrant {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        let directory = path.join(GRANT);
        if !directory.is_dir() {
            return Ok(None);
        }
        MailboxRecord::read(&directory)?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Kimi wake grant.".into()))
            })
            .transpose()
    }

    fn prepare(grant: Grant, launch_id: String) -> Result<Self, CliError> {
        grant.home()?;
        let root = mailbox_workspace_root()?;
        let workspace = kimi_acp::current_workspace()?;
        let workspace = workspace
            .strip_prefix(root)
            .map_err(|_| CliError::state("The Kimi work directory left its Git worktree.".into()))?
            .to_path_buf();
        Ok(Self {
            generation: Uuid::now_v7().to_string(),
            launch_id,
            replaces_launch_id: None,
            workspace,
            grant,
        })
    }

    fn publish(&self, path: &Path) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(self)
            .map_err(|_| CliError::state("Could not encode the managed Kimi wake grant.".into()))?;
        MailboxRecord::open(&path.join(GRANT))?.publish(&bytes)
    }

    fn prepare_terminal_launch(
        &mut self,
        path: &Path,
        previous: Option<&[u8]>,
    ) -> Result<(), CliError> {
        let session = self.grant.session_id.as_str();
        if previous != Some(self.launch_id.as_bytes())
            && kimi_cli::awaiting_first_signal(path, session, &self.launch_id)?
        {
            return Ok(());
        }

        let fresh = || {
            CliError::usage("Pair and configure a fresh host launch UUID for this terminal.".into())
        };
        // The caller holds the terminal owner lock through selection and rebinding.
        let paired = kimi_cli::paired_launch(path, session)?.ok_or_else(fresh)?;
        if previous != Some(paired.as_bytes()) {
            return Err(fresh());
        }
        let recorded = MailboxRecord::read_current(&path.join(TERMINAL_DEPARTURE))?
            .map(|bytes| {
                serde_json::from_slice::<TerminalDeparture>(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Kimi terminal departure.".into()))
            })
            .transpose()?
            .is_some_and(|departure| {
                departure.session_id == session && departure.launch_id == paired
            });
        if !recorded && TerminalChild::departed(path, session, &paired)?.is_none() {
            return Err(fresh());
        }
        if self.launch_id == paired {
            self.replaces_launch_id = Some(paired.clone());
            self.launch_id = Uuid::now_v7().to_string();
            self.generation = Uuid::now_v7().to_string();
            // Publish the replacement epoch before rebinding. A failed rebind can
            // retry only against the same recorded departure and former pairing.
            self.publish(path)?;
        } else if self.replaces_launch_id.as_deref() != Some(paired.as_str()) {
            return Err(fresh());
        }
        kimi_cli::rebind_terminal(path, session, &paired, &self.launch_id)
    }

    fn close_evidence(&self, path: &Path) -> Result<Option<CloseEvidence>, CliError> {
        let owner = path.join(TERMINAL_OWNER);
        if MailboxRecord::is_owned(&owner)? {
            return Ok(None);
        }
        if let Some(at) = kimi_cli::closed_at(path, &self.grant.session_id, &self.launch_id)? {
            return Ok(Some(CloseEvidence::Recorded(at)));
        }
        let Some(identity) =
            TerminalChild::departed(path, &self.grant.session_id, &self.launch_id)?
        else {
            return Ok(None);
        };
        if MailboxRecord::read_current(&owner)?.as_deref() != Some(self.launch_id.as_bytes())
            || MailboxRecord::is_owned(&owner)?
            || kimi_cli::paired_launch(path, &self.grant.session_id)?.as_deref()
                != Some(self.launch_id.as_str())
        {
            return Ok(None);
        }
        Ok(Some(CloseEvidence::ProcessDeparture(identity)))
    }

    fn workspace(&self) -> Result<PathBuf, CliError> {
        let invalid = || CliError::state("The authorized Kimi work directory changed.".into());
        let root = crate::state_store::mailbox_workspace_root()?;
        let workspace = root.join(&self.workspace);
        if self
            .workspace
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
            || workspace.canonicalize().map_err(|_| invalid())? != workspace
            || workspace.metadata().map_err(|_| invalid())?.dev()
                != root.metadata().map_err(|_| invalid())?.dev()
            || workspace
                .ancestors()
                .take_while(|path| *path != root)
                .any(|path| path.join(".git").symlink_metadata().is_ok())
            || !workspace.is_dir()
        {
            return Err(invalid());
        }
        Ok(workspace)
    }
}

#[derive(Deserialize, Serialize)]
struct Outcome {
    generation: String,
    at: UtcTimestamp,
    status: Status,
}

/// Save or pause one Kimi wake grant for the designated terminal launch.
pub fn configure(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let grant = Grant::read()?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    grant.validate_role(&role.id)?;
    let path = listener_path(cfg, &api, &role);
    let invalid_launch =
        || CliError::usage("Supply the launch UUID of the paired Kimi Code CLI session.".into());
    let launch_id = kimi_cli::launch_id()?.ok_or_else(invalid_launch)?;
    let _configuration = MailboxRecord::open(&path.join("managed-wake-config"))?;
    if kimi_cli::paired_launch(&path, &grant.session_id)?.as_deref() != Some(launch_id.as_str()) {
        return Err(invalid_launch());
    }
    let managed = ManagedGrant::prepare(grant, launch_id)?;
    check_conflicts(&path, &managed.grant)?;
    managed.publish(&path)?;
    Ok(json!({"status":"configured"}).to_string())
}

fn check_conflicts(path: &Path, grant: &Grant) -> Result<(), CliError> {
    if !grant.reserves_binding(UtcTimestamp::now()) {
        return Ok(());
    }
    if super::codex_wake::managed::reserves_binding(path)? {
        return Err(CliError::usage(
            "Pause the existing managed Codex wake grant for this role before enabling Kimi wake."
                .into(),
        ));
    }
    if super::claude_wake::reserves_binding(path)? {
        return Err(CliError::usage(
            "Pause the existing managed Claude Code wake grant for this role before enabling Kimi wake.".into(),
        ));
    }
    if super::pi_managed_wake::reserves_binding(path)? {
        return Err(CliError::usage(
            "Pause the existing managed Pi wake grant for this role before enabling Kimi wake."
                .into(),
        ));
    }
    if super::dsh_managed_wake::reserves_binding(path)? {
        return Err(CliError::usage(
            "Pause the existing managed DSH wake grant for this role before enabling Kimi wake."
                .into(),
        ));
    }
    Ok(())
}

pub(super) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    Ok(ManagedGrant::read(path)?
        .is_some_and(|managed| managed.grant.reserves_binding(UtcTimestamp::now())))
}

/// Record an explicit outcome from the owner of the saved wake grant.
pub fn reconcile(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    action: KimiReceiptAction,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let managed = ManagedGrant::read(&path)?.ok_or_else(|| {
        CliError::usage(
            "Configure the host's saved Kimi wake grant before resolving a receipt.".into(),
        )
    })?;
    managed.grant.validate_role(&role.id)?;
    let authorize = || {
        let launch = Some(managed.launch_id.as_str());
        if kimi_cli::launch_id()?.as_deref() != launch
            || kimi_cli::paired_launch(&path, &managed.grant.session_id)?.as_deref() != launch
        {
            return Err(CliError::usage(
                "Use the launch UUID of the paired Kimi session.".into(),
            ));
        }
        if !ManagedGrant::read(&path)?
            .is_some_and(|current| current.generation == managed.generation)
        {
            return Err(CliError::state(
                "The configured Kimi wake grant changed during receipt resolution.".into(),
            ));
        }
        if managed.workspace()? != kimi_acp::current_workspace()?
            || managed.close_evidence(&path)?.is_none()
        {
            return Err(CliError::usage(
                "Resolve the wake from the configured work directory after the paired terminal closes."
                    .into(),
            ));
        }
        Ok(())
    };
    authorize()?;
    kimi_acp::reconcile(&path, &managed.grant.session_id, action, authorize)
}

/// Run the designated interactive Kimi terminal and observe its exact child exit.
pub async fn run_terminal(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let configuration = MailboxRecord::open(&path.join("managed-wake-config"))?;
    let mut managed = ManagedGrant::read(&path)?.ok_or_else(|| {
        CliError::usage("Configure the host's saved Kimi wake grant before launching.".into())
    })?;
    managed.grant.validate_role(&role.id)?;
    let owner = MailboxRecord::open(&path.join(TERMINAL_OWNER))?;
    let previous = owner.load()?;
    let home = managed.grant.home()?;
    let workspace = managed.workspace()?;
    managed.prepare_terminal_launch(&path, previous.as_deref())?;
    let session = &managed.grant.session_id;
    let launch = &managed.launch_id;
    owner.publish(launch.as_bytes())?;
    drop(configuration);
    let child = Command::new("kimi")
        .args(["--session", session])
        .current_dir(workspace)
        .env("KIMI_CODE_HOME", home)
        .env("KIMI_CODE_NO_AUTO_UPDATE", "1")
        .env("REASONBRAID_CLI_STATE", &cfg.state_dir)
        .env("REASONBRAID_SERVER", &api.base)
        .env("REASONBRAID_KIMI_LAUNCH_ID", launch)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            owner.publish(previous.as_deref().unwrap_or_default())?;
            return Err(CliError::state(format!(
                "Could not launch Kimi Code CLI: {error}"
            )));
        }
    };
    if let Some(identity) = child.id().and_then(ChildIdentity::capture) {
        let evidence = TerminalChild {
            launch_id: launch.clone(),
            session_id: session.clone(),
            identity,
        };
        let publication = MailboxRecord::open(&path.join(TERMINAL_CHILD))
            .and_then(|record| record.publish(json!(evidence).to_string().as_bytes()));
        if let Err(error) = publication {
            eprintln!("ReasonBraid could not record the Kimi terminal child: {error}");
        }
    }
    let exit = child.wait().await.map_err(|error| {
        CliError::state(format!("Could not observe the Kimi Code CLI exit: {error}"))
    })?;
    kimi_cli::record_process_exit(&path, session, launch)?;
    let departed = TerminalDeparture {
        session_id: session.clone(),
        launch_id: launch.clone(),
    };
    MailboxRecord::open(&path.join(TERMINAL_DEPARTURE))?
        .publish(json!(departed).to_string().as_bytes())?;
    if exit.success() {
        if kimi_cli::confirmed_terminal_exit(&path, session, launch)? {
            let native = ListenerNativeSession::new(HostWakeHarness::Kimi, session.clone())?;
            stop_after_native_exit(&path, native)?;
        }
        Ok(String::new())
    } else {
        Err(CliError::state(format!(
            "Kimi Code CLI exited with {exit}."
        )))
    }
}

pub(super) fn owns_terminal_launch(path: &Path, launch: &str) -> Result<bool, CliError> {
    let Some(owner) = MailboxRecord::reader(&path.join(TERMINAL_OWNER))? else {
        return Ok(false);
    };
    Ok(owner.is_owned()?
        && owner.read_current()?.as_deref() == Some(launch.as_bytes())
        && ManagedGrant::read(path)?.is_some_and(|grant| grant.launch_id == launch))
}

pub(super) fn matches_session(
    path: &Path,
    role_id: &str,
    session: &str,
) -> Result<Option<bool>, CliError> {
    let Some(managed) = ManagedGrant::read(path)? else {
        return Ok(None);
    };
    if managed.grant.session_id != session || managed.grant.validate_role(role_id).is_err() {
        return Ok(Some(false));
    }
    Ok(kimi_cli::paired_launch(path, session)?.map(|launch_id| launch_id == managed.launch_id))
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(managed) = ManagedGrant::read(path)? else {
        return Ok(None);
    };
    let last = MailboxRecord::read(&path.join(OUTCOME))?
        .map(|bytes| {
            serde_json::from_slice::<Outcome>(&bytes)
                .map_err(|_| CliError::state("Invalid managed Kimi wake outcome.".into()))
        })
        .transpose()?
        .filter(|outcome| outcome.generation == managed.generation)
        .map(|outcome| json!({"status": outcome.status, "at": outcome.at}));
    if let Err(reason) = managed.grant.remaining_at(UtcTimestamp::now()) {
        return Ok(Some(json!({
            "state": "inactive",
            "hold_reason": reason,
            "last_attempt": last,
        })));
    }
    let close = managed.close_evidence(path)?;
    let state = if close.is_some() {
        "session_closed"
    } else {
        "awaiting_close"
    };
    let mut status = json!({"state": state, "last_attempt": last});
    if matches!(close, Some(CloseEvidence::ProcessDeparture(_))) {
        status["close_source"] = json!("host_process_departure");
    }
    Ok(Some(status))
}

pub(super) async fn watch(
    supervisor: &mut kimi_acp::Supervisor,
    cfg: &Config,
    api: &ApiClient,
    role_id: &str,
    path: &Path,
    mut inbox: watch::Receiver<bool>,
    running: impl Fn() -> Result<bool, CliError>,
) {
    let mut previous = None;
    let mut retries = 0;
    let mut candidate_retry_at: Option<Instant> = None;
    loop {
        let now = Instant::now();
        let observe_at = candidate_retry_at
            .filter(|deadline| *deadline > now)
            .unwrap_or(now + OBSERVE_INTERVAL);
        let changed = tokio::select! {
            change = inbox.changed() => {
                if change.is_err() {
                    return;
                }
                true
            },
            _ = sleep_until(observe_at), if *inbox.borrow() => false,
        };
        if !*inbox.borrow() {
            previous = None;
            candidate_retry_at = None;
            continue;
        }
        let Ok(Some(managed)) = ManagedGrant::read(path) else {
            continue;
        };
        let Ok(Some(close)) = managed.close_evidence(path) else {
            previous = None;
            candidate_retry_at = None;
            continue;
        };
        if managed.grant.validate_role(role_id).is_err() || managed.grant.remaining().is_zero() {
            previous = None;
            candidate_retry_at = None;
            continue;
        }
        let next = (&managed.generation, &close);
        if (changed && candidate_retry_at.is_none())
            || previous
                .as_ref()
                .map(|(generation, close)| (generation, close))
                != Some(next)
        {
            retries = MAX_WAKE_RETRIES + 1;
            previous = Some((managed.generation.clone(), close.clone()));
            candidate_retry_at = None;
        }
        if retries == 0 || candidate_retry_at.is_some_and(|deadline| Instant::now() < deadline) {
            continue;
        }
        let admitted = || {
            Ok(*inbox.borrow()
                && running()?
                && !super::claude_wake::reserves_binding(path)?
                && !super::pi_managed_wake::reserves_binding(path)?
                && !super::dsh_managed_wake::reserves_binding(path)?
                && ManagedGrant::read(path)?
                    .is_some_and(|grant| grant.generation == managed.generation)
                && managed.close_evidence(path)?.as_ref() == Some(&close))
        };
        let attempt = match managed.workspace() {
            Ok(workspace) => {
                supervisor
                    .dispatch(cfg, api, path, &workspace, &managed.grant, admitted)
                    .await
            }
            Err(error) => Err(DispatchError::Other(error)),
        };
        let status = match attempt {
            Ok(status) => status,
            Err(DispatchError::CandidateLookup(error)) if can_reconnect(&error) => {
                if retries > 1 {
                    Status::DispatchRetrying
                } else {
                    Status::DispatchRetryExhausted
                }
            }
            Err(_) => Status::DispatchUnavailable,
        };
        candidate_retry_at = (status == Status::DispatchRetrying).then(|| {
            let attempts_used = MAX_WAKE_RETRIES + 1 - retries;
            Instant::now() + OBSERVE_INTERVAL * (1 << attempts_used)
        });
        retries = match status {
            // The close hook can arrive before Kimi releases its native lock.
            Status::SessionHeld | Status::DispatchRetrying => retries - 1,
            _ => 0,
        };
        let outcome = Outcome {
            generation: managed.generation,
            at: UtcTimestamp::now(),
            status,
        };
        if let Ok(bytes) = serde_json::to_vec(&outcome) {
            if let Ok(record) = MailboxRecord::open(&path.join(OUTCOME)) {
                let _ = record.publish(&bytes);
            }
        }
    }
}
