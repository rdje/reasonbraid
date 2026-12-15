//! Run authorized Codex wake checks on the managed mailbox stream.

pub(in crate::mailbox) mod policy;
mod terminal;
pub use terminal::run as run_codex_terminal;

use super::{
    attempt, read_ledger, receipt_path, Grant, Pairing, ReceiptStore, Status, WAKE_RECHECK,
};
use crate::{
    bootstrap_state::canonical_server,
    mailbox::{
        instance_lifetime::{wait_for_shutdown, InstanceLifetime},
        kimi_managed_wake, listener_path, listener_status, role_mailbox,
        terminal_process::drain_owned_group,
        ListenerStreamState,
    },
    state_store::{mailbox_workspace_root, read_mailbox_host_profile, MailboxRecord},
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{TenantId, UtcTimestamp};
use rustix::process::Pid;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    ffi::OsString,
    fs, io,
    os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt},
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    net::UnixStream,
    process::{Child, Command},
    sync::watch,
    time,
};
use uuid::Uuid;

const CONFIG: &str = "codex-managed-wake";
const OUTCOME: &str = "managed/codex-wake";
const LAUNCH_RETRY: Duration = Duration::from_secs(5);
const SOCKET_PROBE: Duration = Duration::from_millis(250);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ManagedGrant {
    revision: String,
    grant: Grant,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    daemon_state: Option<PathBuf>,
}

impl ManagedGrant {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Codex wake grant.".into()))
            })
            .transpose()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::mailbox) struct EnrollmentProfile {
    server: String,
    tenant_id: TenantId,
    role: String,
    grant: Grant<EnrollmentPairing>,
    daemon_state: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnrollmentPairing {
    thread_id: String,
    workspace: PathBuf,
    socket: PathBuf,
}

impl EnrollmentProfile {
    pub(in crate::mailbox) fn into_native_session(self) -> String {
        self.grant.pairing.thread_id
    }

    pub(in crate::mailbox) const ENVIRONMENT: &str = "REASONBRAID_CODEX_ONBOARDING_PROFILE";

    pub(in crate::mailbox) fn from_path(
        path: &Path,
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Self, CliError> {
        let invalid = || CliError::usage("Invalid host Codex onboarding profile.".into());
        let profile: Self =
            serde_json::from_slice(&read_mailbox_host_profile(path)?).map_err(|_| invalid())?;
        if canonical_server(&profile.server)? != server
            || profile.tenant_id != tenant
            || profile.role != role
        {
            return Err(CliError::usage(
                "The host Codex onboarding profile identifies a different mailbox enrollment."
                    .into(),
            ));
        }
        let pairing = &profile.grant.pairing;
        if !profile.grant.valid_policy()
            || !Uuid::parse_str(&pairing.thread_id)
                .is_ok_and(|id| id.to_string() == pairing.thread_id)
            || !profile_path(&pairing.workspace, true)
            || !profile_path(&pairing.socket, false)
            || !profile
                .daemon_state
                .as_deref()
                .is_none_or(|path| profile_path(path, false))
        {
            return Err(invalid());
        }
        Ok(profile)
    }

    pub(in crate::mailbox) fn install(
        self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
    ) -> Result<bool, CliError> {
        let root = mailbox_workspace_root()?;
        let Grant {
            pairing,
            senders,
            kinds,
            since,
            expires_at,
            paused,
        } = self.grant;
        let grant = Grant {
            pairing: Pairing {
                role_id: role.id.parse().map_err(|_| {
                    CliError::state("The saved Codex enrollment has an invalid role ID.".into())
                })?,
                thread_id: pairing.thread_id,
                workspace: root.join(pairing.workspace),
                socket: root.join(pairing.socket),
            },
            senders,
            kinds,
            since,
            expires_at,
            paused,
        };
        save_grant(
            &listener_path(cfg, api, role),
            grant,
            self.daemon_state,
            true,
        )
    }
}

fn profile_path(path: &Path, allow_root: bool) -> bool {
    (allow_root && path == Path::new("."))
        || (!path.as_os_str().is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(name) if name != ".git")))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Outcome {
    revision: String,
    at: UtcTimestamp,
    status: Status,
}

fn invalid_paths() -> CliError {
    CliError::usage("The managed Codex workspace and socket must be in this Git worktree.".into())
}

fn relative(root: &Path, path: &Path) -> Result<PathBuf, CliError> {
    path.strip_prefix(root)
        .map(Path::to_path_buf)
        .map_err(|_| invalid_paths())
}

fn directory(root: &Path, path: &Path) -> Result<PathBuf, CliError> {
    if path
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid_paths());
    }
    let path = root.join(path);
    let metadata = path.metadata().map_err(|_| invalid_paths())?;
    if !metadata.is_dir()
        || metadata.dev() != root.metadata().map_err(|_| invalid_paths())?.dev()
        || path.canonicalize().map_err(|_| invalid_paths())? != path
        || path
            .ancestors()
            .take_while(|ancestor| *ancestor != root)
            .any(|ancestor| ancestor.join(".git").symlink_metadata().is_ok())
    {
        return Err(invalid_paths());
    }
    Ok(path)
}

struct CodexSocket {
    logical: PathBuf,
    transport: PathBuf,
}

fn socket(root: &Path, path: &Path) -> Result<CodexSocket, CliError> {
    let parent = directory(root, path.parent().ok_or_else(invalid_paths)?)?;
    let device = parent.metadata().map_err(|_| invalid_paths())?.dev();
    let logical = parent.join(path.file_name().ok_or_else(invalid_paths)?);
    let transport = match fs::symlink_metadata(&logical) {
        Ok(metadata) if metadata.file_type().is_socket() && metadata.dev() == device => {
            logical.clone()
        }
        Ok(metadata)
            if metadata.is_symlink() && metadata.uid() == rustix::process::geteuid().as_raw() =>
        {
            private_directory(&parent)?;
            codex_runtime_socket(&logical)?
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => logical.clone(),
        _ => return Err(invalid_paths()),
    };
    Ok(CodexSocket { logical, transport })
}

fn resolve_pairing(root: &Path, pairing: &mut Pairing) -> Result<(), CliError> {
    pairing.workspace = directory(root, &pairing.workspace)?;
    pairing.socket = socket(root, &pairing.socket)?.transport;
    Ok(())
}

fn private_directory(path: &Path) -> Result<(), CliError> {
    let metadata = path.metadata().map_err(|_| invalid_paths())?;
    if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o077 != 0 {
        return Err(CliError::usage(
            "Use private host-owned directories for the Codex daemon state and socket.".into(),
        ));
    }
    Ok(())
}

fn private_socket(path: &Path) -> Result<(), CliError> {
    private_directory(path.parent().ok_or_else(invalid_paths)?)?;
    match fs::symlink_metadata(path) {
        Ok(metadata)
            if (metadata.file_type().is_socket() || metadata.is_symlink())
                && metadata.uid() == rustix::process::geteuid().as_raw() =>
        {
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(CliError::usage(
            "Use the host-owned Codex daemon socket.".into(),
        )),
    }
}

fn codex_runtime_socket(logical: &Path) -> Result<PathBuf, CliError> {
    let invalid = || CliError::usage("Use the host-owned Codex daemon socket.".into());
    let uid = rustix::process::geteuid().as_raw();
    // Stock Codex binds its advertised Unix socket in this protected OS runtime directory.
    let runtime = Path::new("/tmp")
        .canonicalize()
        .map_err(|_| invalid())?
        .join(format!("codex-daemon-{uid}"));
    let target = fs::read_link(logical).map_err(|_| invalid())?;
    let named_socket = target
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.len() == 64
                && name
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        });
    if target.parent() != Some(runtime.as_path()) || !named_socket {
        return Err(invalid());
    }
    match fs::symlink_metadata(&runtime) {
        Ok(metadata)
            if metadata.is_dir() && metadata.uid() == uid && metadata.mode() & 0o777 == 0o700 => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(target),
        _ => return Err(invalid()),
    }
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_socket() && metadata.uid() == uid => Ok(target),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(target),
        _ => Err(invalid()),
    }
}

fn daemon_temporary(root: &Path, state: &Path) -> Result<PathBuf, CliError> {
    let mut name = state.file_name().ok_or_else(invalid_paths)?.to_os_string();
    name.push(".reasonbraid-tmp");
    let path = state.with_file_name(name);
    let relative_path = relative(root, &path)?;
    match fs::DirBuilder::new().mode(0o700).create(&path) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
        Err(error) => {
            return Err(CliError::state(format!(
                "Could not prepare Codex temporary storage: {error}"
            )))
        }
    }
    let path = directory(root, &relative_path)?;
    private_directory(&path)?;
    Ok(path)
}

#[derive(Default)]
struct Daemon {
    child: Option<Child>,
    retry_after: Option<time::Instant>,
}

impl Daemon {
    async fn restore(
        &mut self,
        root: &Path,
        api: &ApiClient,
        role: &PrincipalRef,
        managed: &ManagedGrant,
        admitted: impl FnOnce() -> Result<bool, CliError>,
    ) -> Result<(), CliError> {
        if self
            .child
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(None)))
            || self
                .retry_after
                .is_some_and(|retry_after| time::Instant::now() < retry_after)
        {
            return Ok(());
        }
        self.child = None;
        let Some(mut command) = daemon_command(root, managed).await? else {
            return Ok(());
        };
        let instance = InstanceLifetime::observe(api, role).await?;
        if !admitted()? {
            return Ok(());
        }
        self.retry_after = Some(time::Instant::now() + LAUNCH_RETRY);
        // The native daemon owns its socket and survives a mailbox worker replacement.
        if let Some(instance) = instance {
            let executable = std::env::current_exe().map_err(|error| {
                CliError::state(format!("Could not locate the ReasonBraid CLI: {error}"))
            })?;
            command = Command::new(executable);
            command
                .args([
                    "--server",
                    &api.base,
                    "mailbox",
                    "wake",
                    "codex-instance-daemon",
                ])
                .arg(format!("--as={}", role.id))
                .args(["--revision", &managed.revision, "--lease"])
                .arg(instance.endpoint())
                .stdin(instance.attachment_stdin()?)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .process_group(0);
        }
        self.child = Some(command.spawn().map_err(|error| {
            CliError::state(format!(
                "Could not start the host-owned Codex daemon: {error}"
            ))
        })?);
        Ok(())
    }
}

async fn daemon_command(root: &Path, managed: &ManagedGrant) -> Result<Option<Command>, CliError> {
    let Some(state) = managed.daemon_state.as_deref() else {
        return Ok(None);
    };
    let state = directory(root, state)?;
    let pairing = &managed.grant.pairing;
    let workspace = directory(root, &pairing.workspace)?;
    let endpoint = socket(root, &pairing.socket)?;
    private_directory(&state)?;
    private_socket(&endpoint.logical)?;
    let absent = match time::timeout(SOCKET_PROBE, UnixStream::connect(&endpoint.transport)).await {
        Ok(Err(error)) => matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
        ),
        _ => false,
    };
    if !absent {
        return Ok(None);
    }
    let temporary = daemon_temporary(root, &state)?;
    let mut listen = OsString::from("unix://");
    listen.push(endpoint.logical);
    let mut command = Command::new("codex");
    command
        .args(["app-server", "--listen"])
        .arg(listen)
        .current_dir(workspace)
        .env("CODEX_HOME", &state)
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    Ok(Some(command))
}

/// Own one automatically started Codex daemon through mailbox worker replacement.
pub async fn run_instance_codex_daemon(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    revision: &str,
    endpoint: &Path,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let instance = InstanceLifetime::observe(&api, &role)
        .await?
        .filter(|instance| instance.endpoint() == endpoint)
        .ok_or_else(|| CliError::state("The Codex daemon's local instance has changed.".into()))?;
    let path = listener_path(cfg, &api, &role);
    let Some(managed) = ManagedGrant::read(&path)?
        .filter(|managed| managed.revision == revision && managed.grant.active())
    else {
        return Ok(String::new());
    };
    managed.grant.validate_role(&role.id)?;
    let root = mailbox_workspace_root()?;
    let Some(mut command) = daemon_command(&root, &managed).await? else {
        return Ok(String::new());
    };
    let launch_error = |error| {
        CliError::state(format!(
            "Could not run the instance's Codex daemon: {error}"
        ))
    };
    let mut child = tokio::select! {
        biased;
        stopped = wait_for_shutdown(Some(&instance)) => {
            stopped?;
            return Ok(String::new());
        }
        child = async { command.kill_on_drop(true).spawn() } => child.map_err(launch_error)?,
    };
    let group = child
        .id()
        .and_then(|id| i32::try_from(id).ok())
        .and_then(Pid::from_raw)
        .ok_or_else(|| CliError::state("Could not observe the Codex daemon group.".into()))?;
    let result = tokio::select! {
        stopped = wait_for_shutdown(Some(&instance)) => stopped,
        exit = child.wait() => exit.map(|_| ()).map_err(launch_error),
    };
    drain_owned_group(&mut child, group, Duration::from_secs(1)).await;
    result?;
    Ok(String::new())
}

pub(in crate::mailbox) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    Ok(ManagedGrant::read(path)?
        .is_some_and(|managed| managed.grant.reserves_binding(UtcTimestamp::now())))
}

/// Save or pause one host-authorized Codex wake grant for a saved role.
pub fn configure(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    configure_with_daemon(cfg, state, selected_role, explicit_server, None)
}

/// Save a wake grant and optionally allow its worker to start the host's daemon.
pub fn configure_with_daemon(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    daemon_state: Option<PathBuf>,
) -> Result<String, CliError> {
    let grant = Grant::read()?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    grant.validate_role(&role.id)?;
    save_grant(&listener_path(cfg, &api, &role), grant, daemon_state, false)?;
    Ok(json!({"status":"configured"}).to_string())
}

fn save_grant(
    binding: &Path,
    mut grant: Grant,
    daemon_state: Option<PathBuf>,
    preserve_existing: bool,
) -> Result<bool, CliError> {
    if preserve_existing && ManagedGrant::read(binding)?.is_some() {
        return Ok(false);
    }
    let root = mailbox_workspace_root()?;
    grant.pairing.workspace = relative(&root, &grant.pairing.workspace)?;
    grant.pairing.socket = relative(&root, &grant.pairing.socket)?;
    directory(&root, &grant.pairing.workspace)?;
    let endpoint = socket(&root, &grant.pairing.socket)?;
    if let Some(state) = daemon_state.as_deref() {
        private_directory(&directory(&root, state)?)?;
        private_socket(&endpoint.logical)?;
    }

    let _configuration = MailboxRecord::open(&binding.join("managed-wake-config"))?;
    if preserve_existing && ManagedGrant::read(binding)?.is_some() {
        return Ok(false);
    }
    if grant.reserves_binding(UtcTimestamp::now()) && kimi_managed_wake::reserves_binding(binding)?
    {
        return Err(CliError::usage(
            "Pause the existing managed Kimi wake grant for this role before enabling Codex wake."
                .into(),
        ));
    }
    if grant.reserves_binding(UtcTimestamp::now())
        && crate::mailbox::claude_wake::reserves_binding(binding)?
    {
        return Err(CliError::usage(
            "Pause the existing managed Claude Code wake grant for this role before enabling Codex wake.".into(),
        ));
    }
    if grant.reserves_binding(UtcTimestamp::now())
        && crate::mailbox::pi_managed_wake::reserves_binding(binding)?
    {
        return Err(CliError::usage(
            "Pause the existing managed Pi wake grant for this role before enabling Codex wake."
                .into(),
        ));
    }
    if grant.reserves_binding(UtcTimestamp::now())
        && crate::mailbox::dsh_managed_wake::reserves_binding(binding)?
    {
        return Err(CliError::usage(
            "Pause the existing managed DSH wake grant for this role before enabling Codex wake."
                .into(),
        ));
    }
    let managed = ManagedGrant {
        revision: Uuid::now_v7().to_string(),
        grant,
        daemon_state,
    };
    let bytes = serde_json::to_vec(&managed)
        .map_err(|_| CliError::state("Could not encode the managed Codex wake grant.".into()))?;
    MailboxRecord::open(&binding.join(CONFIG))?.publish(&bytes)?;
    Ok(true)
}

pub(in crate::mailbox) fn matches_session(
    path: &Path,
    role_id: &str,
    session: &str,
) -> Result<Option<bool>, CliError> {
    Ok(ManagedGrant::read(path)?.map(|managed| {
        managed.grant.validate_role(role_id).is_ok() && managed.grant.pairing.thread_id == session
    }))
}

pub(in crate::mailbox) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(managed) = ManagedGrant::read(path)? else {
        return Ok(None);
    };
    let mut last_attempt = None;
    let mut watching = false;
    if let Some(record) = MailboxRecord::reader(&path.join(OUTCOME))? {
        if MailboxRecord::is_owned(&path.join("managed"))? && record.is_owned()? {
            watching = true;
            last_attempt = record
                .read_current()?
                .map(|bytes| serde_json::from_slice::<Option<Outcome>>(&bytes))
                .transpose()
                .map_err(|_| CliError::state("Invalid managed Codex wake status.".into()))?
                .flatten()
                .filter(|outcome| outcome.revision == managed.revision);
        }
    }
    let hold_reason = managed.grant.hold_reason(UtcTimestamp::now());
    let state = if hold_reason.is_some() {
        "inactive"
    } else if watching {
        "watching"
    } else {
        "configured"
    };
    let quota_held = state == "watching"
        && last_attempt
            .as_ref()
            .is_some_and(|outcome| outcome.status == Status::QuotaHeld);
    let mut observation = json!({
        "state": state,
        "last_attempt": last_attempt.map(|outcome| json!({"status": outcome.status, "at": outcome.at})),
    });
    if let Some(reason) = hold_reason {
        observation["hold_reason"] = json!(reason);
    }
    let ledger = read_ledger(path, &managed.grant);
    if let Some(last_wake) = ledger.as_ref().and_then(|ledger| ledger.last_wake.as_ref()) {
        observation["last_wake"] = json!(last_wake);
    }
    if quota_held {
        let quota = if listener_status(path)
            .is_ok_and(|listener| listener.stream == Some(ListenerStreamState::Ready))
        {
            ledger.and_then(|ledger| ledger.quota_status(&managed.grant, UtcTimestamp::now()))
        } else {
            None
        };
        observation["quota"] = quota.unwrap_or_else(|| json!({"state":"unknown"}));
    }
    Ok(Some(observation))
}

pub(in crate::mailbox) fn open_outcome(path: &Path) -> Result<MailboxRecord, CliError> {
    let record = MailboxRecord::open(&path.join(OUTCOME))?;
    record.publish(b"null")?;
    Ok(record)
}

pub(in crate::mailbox) async fn watch(
    api: &ApiClient,
    role: &PrincipalRef,
    path: &Path,
    report: &MailboxRecord,
    mut inbox: watch::Receiver<bool>,
    running: impl Fn() -> Result<bool, CliError>,
) {
    let Ok(root) = mailbox_workspace_root() else {
        return;
    };
    let mut previous: Option<(String, Status)> = None;
    let mut daemon = Daemon::default();
    let mut daemon_revision = None;
    loop {
        let changed = tokio::select! {
            changed = inbox.changed() => {
                if changed.is_err() { return; }
                true
            }
            _ = time::sleep(WAKE_RECHECK), if *inbox.borrow() => false,
        };
        if !*inbox.borrow() {
            previous = None;
            continue;
        }
        let Ok(Some(managed)) = ManagedGrant::read(path) else {
            continue;
        };
        let revision = managed.revision.clone();
        if !changed
            && previous.as_ref().is_some_and(|(prior, status)| {
                prior == &revision && *status == Status::WaitingForMail
            })
        {
            continue;
        }
        let admitted = || {
            Ok(*inbox.borrow()
                && running()?
                && !kimi_managed_wake::reserves_binding(path)?
                && !crate::mailbox::claude_wake::reserves_binding(path)?
                && !crate::mailbox::pi_managed_wake::reserves_binding(path)?
                && !crate::mailbox::dsh_managed_wake::reserves_binding(path)?
                && ManagedGrant::read(path)?.is_some_and(|saved| saved.revision == revision))
        };
        let mut result = check(api, &role.id, path, &root, &managed.grant, &admitted).await;
        if result == Status::DaemonUnavailable && managed.daemon_state.is_some() {
            if daemon_revision.as_ref() != Some(&revision) {
                daemon = Daemon::default();
                daemon_revision = Some(revision.clone());
            }
            if daemon
                .restore(&root, api, role, &managed, || {
                    Ok(managed.grant.active() && admitted()?)
                })
                .await
                .is_err()
            {
                result = Status::DaemonLaunchUnavailable;
            }
        }
        if result != Status::Submitted
            && previous
                .as_ref()
                .is_some_and(|(prior, status)| prior == &revision && *status == result)
        {
            continue;
        }
        let outcome = Outcome {
            revision,
            at: UtcTimestamp::now(),
            status: result,
        };
        if let Ok(bytes) = serde_json::to_vec(&outcome) {
            if report.publish(&bytes).is_ok() {
                previous = Some((outcome.revision, result));
            }
        }
    }
}

async fn check(
    api: &ApiClient,
    role: &str,
    path: &Path,
    root: &Path,
    grant: &Grant,
    admitted: impl Fn() -> Result<bool, CliError>,
) -> Status {
    if !grant.active() {
        return Status::InactiveGrant;
    }
    let result = async {
        let mut grant = grant.clone();
        grant.validate_role(role)?;
        resolve_pairing(root, &mut grant.pairing)?;
        let receipts = ReceiptStore::open(&receipt_path(path, &grant))?;
        attempt(api, role, &grant, &receipts, admitted).await
    }
    .await;
    match result {
        Ok(status) => status,
        Err(error) => error.retry_status().unwrap_or(Status::DispatchUnavailable),
    }
}
