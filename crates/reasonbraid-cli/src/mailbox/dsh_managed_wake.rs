//! Host enrollment and lifecycle for an exact private DSH supervisor.

use super::{
    claude_wake, codex_wake,
    dsh_acp_owner::{self, native_events},
    kimi_managed_wake, listener_path, mailbox_role_name, pi_managed_wake, role_mailbox,
    terminal_process::drain_owned_group,
    wake::WakeGrantHold,
    wake_launcher_health::{self, LaunchFailure, LaunchState, Reporter},
    wake_receipt::valid_session_name,
    HostWakeHarness, ListenerNativeSession,
};
use crate::{
    bootstrap_state::canonical_server,
    state_store::{
        mailbox_workspace_root, read_mailbox_host_profile, read_optional_mailbox_host_profile,
        MailboxRecord,
    },
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{TenantId, UtcTimestamp};
use rustix::process::Pid;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{self, IsTerminal},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    net::UnixDatagram,
    process::{Child, Command as AsyncCommand},
    sync::watch,
    time::Instant,
};

pub(super) mod frontend_events;
pub(super) mod refusal_delivery;

const CONFIG: &str = "dsh-managed-wake";
const HEALTH: &str = "dsh-launcher";
const RECHECK: Duration = Duration::from_secs(5);
const SHUTDOWN: Duration = Duration::from_secs(5);
const PAIRING_TIMEOUT: Duration = Duration::from_secs(20);
const INITIALIZE: &[u8] = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":1,\"clientCapabilities\":{}}}\n";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EnrollmentProfile {
    server: String,
    tenant_id: TenantId,
    role: String,
    session: String,
    dsh_home: PathBuf,
    patch: PathBuf,
    grant: PathBuf,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Grant {
    role: String,
    session: String,
    senders: Vec<String>,
    kinds: Vec<String>,
    since: UtcTimestamp,
    expires_at: UtcTimestamp,
    #[serde(default)]
    paused: bool,
}

impl Grant {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        let Some(bytes) = read_optional_mailbox_host_profile(path)? else {
            return Ok(None);
        };
        let invalid = || CliError::usage("Invalid private DSH wake grant.".into());
        let grant: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if grant.senders.is_empty()
            || grant.senders.iter().any(|sender| sender.trim().is_empty())
            || grant.kinds.is_empty()
            || grant.since >= grant.expires_at
            || grant.kinds.iter().any(|kind| {
                !matches!(
                    kind.as_str(),
                    "question" | "bug_report" | "feature_request" | "reply" | "other"
                )
            })
        {
            return Err(invalid());
        }
        Ok(Some(grant))
    }

    fn reserves_binding(&self, now: UtcTimestamp) -> bool {
        !self.paused && now < self.expires_at
    }

    fn active(&self, now: UtcTimestamp) -> bool {
        self.hold_reason(now).is_none()
    }

    fn hold_reason(&self, now: UtcTimestamp) -> Option<WakeGrantHold> {
        WakeGrantHold::for_window(self.paused, self.since, self.expires_at, now)
    }
}

impl EnrollmentProfile {
    pub(super) fn into_native_session(self) -> String {
        self.session
    }

    pub(super) const ENVIRONMENT: &str = "REASONBRAID_DSH_ONBOARDING_PROFILE";

    pub(super) fn from_path(
        path: &Path,
        server: &str,
        tenant: TenantId,
        role: &str,
    ) -> Result<Self, CliError> {
        let profile: Self = serde_json::from_slice(&read_mailbox_host_profile(path)?)
            .map_err(|_| CliError::usage("Invalid host DSH onboarding profile.".into()))?;
        if canonical_server(&profile.server)? != server
            || profile.tenant_id != tenant
            || profile.role != role
        {
            return Err(CliError::usage(
                "The host DSH onboarding profile identifies a different mailbox enrollment.".into(),
            ));
        }
        if profile.session.len() > 256 || !valid_session_name(&profile.session) {
            return Err(CliError::usage("Supply an exact DSH session ID.".into()));
        }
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
        if Setup::read(&path)?.is_some() {
            return Ok(false);
        }
        let root = mailbox_workspace_root()?;
        let directory = std::env::current_dir()
            .map_err(|_| CliError::state("Could not resolve the DSH work directory.".into()))?;
        let workspace = directory
            .strip_prefix(&root)
            .map_err(|_| CliError::usage("Run DSH from the authorized worktree.".into()))?
            .to_path_buf();
        validate_home(&root, &self.dsh_home)?;
        read_mailbox_host_profile(&self.patch)?;
        let setup = Setup {
            role: self.role,
            role_id: role.id.clone(),
            session: self.session,
            workspace,
            dsh_home: self.dsh_home,
            patch: self.patch,
            grant: self.grant,
        };
        let grant = setup.live_grant()?.ok_or_else(|| {
            CliError::usage("The DSH grant must match this enrollment and native session.".into())
        })?;
        if grant.reserves_binding(UtcTimestamp::now()) && competing(&path)? {
            return Err(CliError::usage(
                "Pause the other managed wake grant before configuring this role for DSH.".into(),
            ));
        }
        let bytes = serde_json::to_vec(&setup)
            .map_err(|_| CliError::state("Could not encode the managed DSH wake setup.".into()))?;
        MailboxRecord::open(&path.join(CONFIG))?.publish(&bytes)?;
        Ok(true)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    role: String,
    role_id: String,
    session: String,
    workspace: PathBuf,
    dsh_home: PathBuf,
    patch: PathBuf,
    grant: PathBuf,
}

impl Setup {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed DSH wake setup.".into()))
            })
            .transpose()
    }

    fn live_grant(&self) -> Result<Option<Grant>, CliError> {
        Ok(Grant::read(&self.grant)?
            .filter(|grant| grant.role == self.role && grant.session == self.session))
    }
}

fn validate_home(root: &Path, relative: &Path) -> Result<(), CliError> {
    let invalid = || CliError::usage("Use a private ignored DSH home in this Git worktree.".into());
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(name) if name != ".git"))
    {
        return Err(invalid());
    }
    let home = root.join(relative);
    if MailboxRecord::reader(&home)?.is_none() {
        return Err(invalid());
    }
    let metadata = home.symlink_metadata().map_err(|_| invalid())?;
    if metadata.mode() & 0o077 != 0
        || !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.dev() != root.metadata().map_err(|_| invalid())?.dev()
    {
        return Err(invalid());
    }
    if !git_at(root)
        .args(["check-ignore", "-q", "--"])
        .arg(relative)
        .status()
        .map_err(|_| invalid())?
        .success()
    {
        return Err(invalid());
    }
    Ok(())
}

fn git_at(directory: &Path) -> Command {
    let mut git = Command::new("git");
    git.current_dir(directory);
    for (name, _) in
        std::env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("GIT_"))
    {
        git.env_remove(name);
    }
    git
}

fn competing(path: &Path) -> Result<bool, CliError> {
    Ok(codex_wake::managed::reserves_binding(path)?
        || claude_wake::reserves_binding(path)?
        || kimi_managed_wake::reserves_binding(path)?
        || pi_managed_wake::reserves_binding(path)?)
}

pub(super) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(false);
    };
    Ok(setup
        .live_grant()?
        .is_some_and(|grant| grant.reserves_binding(UtcTimestamp::now())))
}

pub(super) fn matches_session(
    path: &Path,
    role_id: &str,
    session: &str,
) -> Result<Option<bool>, CliError> {
    Ok(Setup::read(path)?.map(|setup| setup.role_id == role_id && setup.session == session))
}

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(setup) = Setup::read(path)? else {
        return Ok(None);
    };
    let (state, hold_reason) = match setup.live_grant() {
        Ok(Some(grant)) => match grant.hold_reason(UtcTimestamp::now()) {
            Some(reason) => ("inactive", Some(reason)),
            None => match competing(path) {
                Ok(true) => ("inactive", Some(WakeGrantHold::CompetingGrant)),
                Ok(false) => ("configured", None),
                Err(_) => ("unavailable", Some(WakeGrantHold::BindingUnavailable)),
            },
        },
        Ok(None) => ("inactive", Some(WakeGrantHold::GrantUnavailable)),
        Err(_) => ("unavailable", Some(WakeGrantHold::GrantUnavailable)),
    };
    let mut observation = json!({"state":state});
    if let Some(reason) = hold_reason {
        observation["hold_reason"] = json!(reason);
    }
    if let Ok(Some(launch)) = wake_launcher_health::observe(path, HEALTH) {
        observation["launcher"] = json!(launch);
    }
    if let Some(interruption) = dsh_acp_owner::interruption_status(path, &setup.session) {
        observation["last_interruption"] = interruption;
    }
    if let Some(interruption) = dsh_acp_owner::native_events::status(path, &setup.session) {
        observation["last_native_interruption"] = interruption;
    }
    Ok(Some(observation))
}

/// List exact native refusals from the selected role's paired DSH owners.
pub fn list_dsh_refusals(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let alerts = dsh_acp_owner::native_events::refusals::list(
        &path,
        &role.id,
        frontend_events::latest(&path)?,
    )?;
    Ok(json!({"harness":"dsh","alerts":alerts}).to_string())
}

/// Run the enrolled DSH ACP connection for a trusted interactive controller.
pub async fn run_dsh_acp_owner(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    if io::stdin().is_terminal() {
        return Err(CliError::usage(
            "Start the DSH ACP owner from an ACP client.".into(),
        ));
    }
    let name = mailbox_role_name(state, selected_role)?;
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let setup = Setup::read(&path)?
        .filter(|setup| setup.role_id == role.id && setup.role == name)
        .ok_or_else(|| {
            CliError::usage("Use the saved DSH enrollment name for this ACP owner.".into())
        })?;
    let _lease = MailboxRecord::open(&path.join("dsh-acp-owner"))?;
    let native = ListenerNativeSession::new(HostWakeHarness::Dsh, setup.session.clone())?;
    let cwd = mailbox_workspace_root()?.join(&setup.workspace);
    let owner = dsh_acp_owner::Owner {
        cfg,
        state,
        role: name,
        role_id: &role.id,
        explicit_server,
        path: &path,
        cwd: &cwd,
        session: &setup.session,
        native,
    };
    let command = Supervisor::command(cfg, &api, &path, &setup, Connection::Frontend)?;
    owner.relay(command).await?;
    Ok(String::new())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Connection {
    Recovery,
    Frontend,
}

#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
enum RecoveryEvent {
    PairingReady { role_id: String, session: String },
}

async fn confirm_pairing(events: &UnixDatagram, role_id: &str, session: &str) -> io::Result<()> {
    let mut buffer = [0; native_events::FRAME_BYTES];
    loop {
        let count = events.recv(&mut buffer).await?;
        if count < buffer.len()
            && matches!(
                serde_json::from_slice(&buffer[..count]),
                Ok(RecoveryEvent::PairingReady { role_id: reported_role, session: reported_session })
                    if reported_role == role_id && reported_session == session
            )
        {
            return Ok(());
        }
    }
}

#[derive(Default)]
pub(super) struct Supervisor {
    recovery: Option<RecoveryProcess>,
    health: Option<Reporter>,
}

struct RecoveryProcess {
    child: Child,
    group: Pid,
}

impl Supervisor {
    pub(super) async fn watch(
        &mut self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
        path: &Path,
        mut inbox: watch::Receiver<bool>,
        running: impl Fn() -> Result<bool, CliError>,
    ) {
        let mut next_attempt = Instant::now();
        loop {
            tokio::select! {
                result = inbox.changed() => {
                    if result.is_err() { return; }
                }
                _ = tokio::time::sleep(RECHECK), if *inbox.borrow() || self.recovery.is_some() => (),
            }
            if let Some(recovery) = &mut self.recovery {
                match recovery.child.try_wait() {
                    Ok(None) => continue,
                    Ok(Some(exit)) => {
                        self.stop().await;
                        self.report(
                            path,
                            LaunchState::Exited {
                                successful: exit.success(),
                            },
                        );
                    }
                    Err(_) => {
                        self.stop().await;
                        self.report(
                            path,
                            LaunchState::Failed {
                                reason: LaunchFailure::ProcessObservation,
                            },
                        );
                    }
                }
                next_attempt = Instant::now() + RECHECK;
                continue;
            }
            if !*inbox.borrow() || Instant::now() < next_attempt || !running().unwrap_or(false) {
                continue;
            }
            next_attempt = Instant::now() + RECHECK;
            let Ok(Some(setup)) = Setup::read(path) else {
                continue;
            };
            if setup.role_id != role.id
                || !setup
                    .live_grant()
                    .is_ok_and(|grant| grant.is_some_and(|grant| grant.active(UtcTimestamp::now())))
                || competing(path).unwrap_or(true)
            {
                continue;
            }
            self.start(cfg, api, path, &setup).await;
            next_attempt = Instant::now() + RECHECK;
        }
    }

    async fn start(&mut self, cfg: &Config, api: &ApiClient, path: &Path, setup: &Setup) {
        let spawn = Self::command(cfg, api, path, setup, Connection::Recovery)
            .map_err(|_| LaunchFailure::InvalidInputs)
            .and_then(|mut command| {
                let events = native_events::channel(&mut command)
                    .map_err(|_| LaunchFailure::ReadinessChannel)?;
                let child = command
                    .spawn()
                    .map_err(|error| LaunchFailure::spawn(&error))?;
                let group = child
                    .id()
                    .and_then(|id| i32::try_from(id).ok())
                    .and_then(Pid::from_raw)
                    .ok_or(LaunchFailure::ProcessObservation)?;
                Ok((RecoveryProcess { child, group }, events))
            });
        let events = match spawn {
            Ok((recovery, events)) => {
                self.recovery = Some(recovery);
                events
            }
            Err(reason) => {
                self.report(path, LaunchState::Failed { reason });
                return;
            }
        };
        let request_written = match self
            .recovery
            .as_mut()
            .and_then(|recovery| recovery.child.stdin.as_mut())
        {
            Some(input) => tokio::time::timeout(RECHECK, input.write_all(INITIALIZE))
                .await
                .is_ok_and(|result| result.is_ok()),
            None => false,
        };
        if !request_written {
            self.stop().await;
            self.report(
                path,
                LaunchState::Failed {
                    reason: LaunchFailure::InitializationWrite,
                },
            );
            return;
        }
        self.report(path, LaunchState::ProcessStarted);

        let child = &mut self.recovery.as_mut().expect("started DSH child").child;
        let outcome = tokio::select! {
            ready = tokio::time::timeout(
                PAIRING_TIMEOUT, confirm_pairing(&events, &setup.role_id, &setup.session)
            ) => match ready {
                Ok(Ok(())) => LaunchState::PairingReady,
                Ok(Err(_)) => LaunchState::Failed { reason: LaunchFailure::ReadinessChannel },
                Err(_) => LaunchState::Failed { reason: LaunchFailure::PairingUnconfirmed },
            },
            // Child::wait would close the ACP input before readiness.
            exit = async {
                loop {
                    if let Some(status) = child.try_wait()? {
                        return Ok::<_, io::Error>(status);
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            } => match exit {
                Ok(status) => LaunchState::Exited { successful: status.success() },
                Err(_) => LaunchState::Failed { reason: LaunchFailure::ProcessObservation },
            },
        };
        if !matches!(&outcome, LaunchState::PairingReady) {
            self.stop().await;
        }
        self.report(path, outcome);
    }

    fn report(&mut self, path: &Path, state: LaunchState) {
        Reporter::record(&mut self.health, path, HEALTH, state);
    }

    pub(super) async fn stop(&mut self) {
        if let Some(recovery) = self.recovery.as_mut() {
            // ACP EOF lets the native plugin close its follower and flush its owner.
            drop(recovery.child.stdin.take());
            drain_owned_group(&mut recovery.child, recovery.group, SHUTDOWN).await;
        }
        self.recovery = None;
    }

    fn command(
        cfg: &Config,
        api: &ApiClient,
        path: &Path,
        setup: &Setup,
        connection: Connection,
    ) -> Result<AsyncCommand, CliError> {
        let root = mailbox_workspace_root()?;
        validate_home(&root, &setup.dsh_home)?;
        read_mailbox_host_profile(&setup.patch)?;
        // Joining an empty path adds a trailing slash. The native pairing
        // compares this binding with its resolved worktree path as a string.
        let cwd = if setup.workspace.as_os_str().is_empty() {
            root.clone()
        } else {
            root.join(&setup.workspace)
        };
        let root_device = root
            .metadata()
            .map_err(|error| {
                CliError::state(format!("Could not inspect the DSH worktree: {error}"))
            })?
            .dev();
        if !cwd.starts_with(&root)
            || !cwd.canonicalize().is_ok_and(|canonical| canonical == cwd)
            || !cwd
                .metadata()
                .is_ok_and(|metadata| metadata.is_dir() && metadata.dev() == root_device)
            || !git_at(&cwd)
                .args(["rev-parse", "--show-toplevel"])
                .output()
                .is_ok_and(|result| {
                    result.status.success()
                        && result.stdout.strip_suffix(b"\n") == Some(root.as_os_str().as_bytes())
                })
        {
            return Err(CliError::state(
                "The enrolled DSH work directory moved.".into(),
            ));
        }
        let executable = std::env::current_exe()
            .map_err(|error| CliError::state(format!("Could not locate rb: {error}")))?;
        let (Some(workspace), Some(rb)) = (cwd.to_str(), executable.to_str()) else {
            return Err(CliError::state(
                "DSH supervisor paths must use UTF-8.".into(),
            ));
        };
        let binding = json!({
            "role": setup.role,
            "roleId": setup.role_id,
            "session": setup.session,
            "cwd": workspace,
            "grant": setup.grant,
            "server": api.base,
            "rb": rb,
            "interactive": connection == Connection::Frontend,
        });
        let runtime = root.join(path).join("dsh-runtime");
        for directory in ["tmp", "cache", "config", "state", "data"] {
            MailboxRecord::open(&runtime.join(directory))?;
        }
        let temporary = runtime.join("tmp");
        let mut command = AsyncCommand::new("dsh");
        command
            .args(["--profile", "acp", "--patch"])
            .arg(root.join(&setup.patch))
            .current_dir(cwd)
            .env("DSH_HOME", root.join(&setup.dsh_home))
            .env("REASONBRAID_CLI_STATE", root.join(&cfg.state_dir))
            .env("REASONBRAID_DSH_SUPERVISOR_BINDING", binding.to_string())
            .env_remove("REASONBRAID_DSH_ACP_EVENTS_FD")
            .env("TMPDIR", &temporary)
            .env("TMP", &temporary)
            .env("TEMP", &temporary)
            .env("XDG_CACHE_HOME", runtime.join("cache"))
            .env("XDG_CONFIG_HOME", runtime.join("config"))
            .env("XDG_STATE_HOME", runtime.join("state"))
            .env("XDG_DATA_HOME", runtime.join("data"))
            .stdin(Stdio::piped())
            .kill_on_drop(true);
        match connection {
            Connection::Recovery => command
                .process_group(0)
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
            Connection::Frontend => command.stdout(Stdio::piped()).stderr(Stdio::inherit()),
        };
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pairing_readiness_requires_the_exact_role_session_and_frame() {
        let (worker, native) = UnixDatagram::pair().unwrap();
        let valid = br#"{"event":"pairing_ready","role_id":"role","session":"session"}"#;
        let mut oversized = valid.to_vec();
        oversized.resize(native_events::FRAME_BYTES + 1, b' ');
        for invalid in [
            br#"{"event":"pairing_ready","role_id":"other","session":"session"}"#.as_slice(),
            br#"{"event":"pairing_ready","role_id":"role","session":"other"}"#.as_slice(),
            br#"{"session":"session","turn":1,"outcome":"aborted"}"#.as_slice(),
            oversized.as_slice(),
        ] {
            native.send(invalid).await.unwrap();
        }
        assert!(tokio::time::timeout(
            Duration::from_millis(20),
            confirm_pairing(&worker, "role", "session"),
        )
        .await
        .is_err());
        native.send(valid).await.unwrap();
        tokio::time::timeout(
            Duration::from_secs(1),
            confirm_pairing(&worker, "role", "session"),
        )
        .await
        .unwrap()
        .unwrap();
    }
}
