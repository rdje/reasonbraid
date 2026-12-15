//! Reopen the exact enrolled Pi session over RPC when authorized mail is waiting.

use super::{competing, recovery::LaunchTarget, retained_owner, Grant, Setup, HEALTH, LAST_OWNER};
use crate::{
    mailbox::{
        terminal_process::{drain_owned_group, ChildIdentity},
        wake::first_unsettled_candidate,
        wake_launcher_health::{LaunchFailure, LaunchState, Reporter},
        wake_receipt::settled_receipts,
    },
    state_store::{mailbox_workspace_root, MailboxRecord},
    ApiClient, CliError, Config, PrincipalRef,
};
use reasonbraid_core::{MailboxMessageRef, UtcTimestamp};
use rustix::process::Pid;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    sync::watch,
    time::{self, Instant},
};

const RECHECK: Duration = Duration::from_secs(5);
const STARTUP: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_secs(60);
const SHUTDOWN: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(in crate::mailbox) struct Supervisor {
    process: Option<RecoveryProcess>,
    health: Option<Reporter>,
}

impl Supervisor {
    pub(in crate::mailbox) async fn watch(
        &mut self,
        cfg: &Config,
        api: &ApiClient,
        role: &PrincipalRef,
        path: &Path,
        mut inbox: watch::Receiver<bool>,
        running: impl Fn() -> Result<bool, CliError>,
    ) {
        let mut next_check = Instant::now();
        let mut last_attempt = None;
        loop {
            tokio::select! {
                result = inbox.changed() => {
                    if result.is_err() { return; }
                }
                _ = time::sleep_until(next_check), if *inbox.borrow() || self.process.is_some() => (),
            }
            if Instant::now() < next_check {
                continue;
            }
            next_check = Instant::now() + RECHECK;
            self.observe_process(path).await;
            if self.process.is_some() || !*inbox.borrow() || !running().unwrap_or(false) {
                continue;
            }
            let Ok(Some(setup)) = Setup::read(path) else {
                continue;
            };
            if !setup.matches_binding(api, role) || competing(path).unwrap_or(true) {
                continue;
            }
            let Ok(Some(grant)) = setup.grant() else {
                continue;
            };
            if !grant.active(UtcTimestamp::now()) {
                continue;
            }
            let Ok(Some(target)) = setup.launch_target() else {
                continue;
            };
            let Ok(Some(message)) = candidate(api, role, path, &grant).await else {
                continue;
            };
            if last_attempt
                .as_ref()
                .is_some_and(|(previous, retry)| previous == &message && Instant::now() < *retry)
                || !*inbox.borrow()
                || !running().unwrap_or(false)
                || !grant.active(UtcTimestamp::now())
                || !setup
                    .grant()
                    .is_ok_and(|current| current.as_ref() == Some(&grant))
                || competing(path).unwrap_or(true)
            {
                continue;
            }
            let launch = PreparedRecovery::prepare(cfg, api, path, &setup, target, &message)
                .map_err(|_| LaunchFailure::InvalidInputs)
                .and_then(|prepared| prepared.map(PreparedRecovery::start).transpose());
            match launch {
                Ok(None) => continue,
                Ok(Some(process)) => {
                    self.process = Some(process);
                    self.report(path, LaunchState::ProcessStarted);
                }
                Err(reason) => self.report(path, LaunchState::Failed { reason }),
            }
            last_attempt = Some((message, Instant::now() + RETRY));
        }
    }

    async fn observe_process(&mut self, path: &Path) {
        let Some(process) = &mut self.process else {
            return;
        };
        match process.child.try_wait() {
            Ok(Some(exit)) => {
                let state = if process.startup_deadline.is_none() || process.has_owner_witness() {
                    LaunchState::Exited {
                        successful: exit.success(),
                    }
                } else {
                    LaunchState::Failed {
                        reason: LaunchFailure::NativeOwnerUnconfirmed,
                    }
                };
                self.stop().await;
                self.report(path, state);
            }
            Ok(None) => match process.check_startup() {
                Some(StartupChange::OwnerConfirmed) => {
                    self.report(path, LaunchState::NativeOwnerConfirmed);
                }
                Some(StartupChange::DeadlineExpired) => {
                    self.report(
                        path,
                        LaunchState::Failed {
                            reason: LaunchFailure::NativeOwnerUnconfirmed,
                        },
                    );
                    self.stop().await;
                }
                None => (),
            },
            Err(_) => {
                self.report(
                    path,
                    LaunchState::Failed {
                        reason: LaunchFailure::ProcessObservation,
                    },
                );
                self.stop().await;
            }
        }
    }

    fn report(&mut self, path: &Path, state: LaunchState) {
        Reporter::record(&mut self.health, path, HEALTH, state);
    }

    pub(in crate::mailbox) async fn stop(&mut self) {
        if let Some(process) = self.process.as_mut() {
            // RPC EOF requests ordinary shutdown and gives the follower time to release its lease.
            drop(process.child.stdin.take());
            drain_owned_group(&mut process.child, process.group, SHUTDOWN).await;
        }
        self.process = None;
    }
}

impl Setup {
    fn launch_target(&self) -> Result<Option<LaunchTarget>, CliError> {
        let Some(recovery) = &self.recovery else {
            return Ok(None);
        };
        recovery.launch_target(&self.workspace, &self.session)
    }
}

async fn candidate(
    api: &ApiClient,
    role: &PrincipalRef,
    listener: &Path,
    grant: &Grant,
) -> Result<Option<MailboxMessageRef>, CliError> {
    let Some(settled) = settled_receipts(listener, ["pi", &grant.session])? else {
        return Ok(None);
    };
    let senders = grant.senders.iter().map(ToString::to_string).collect();
    first_unsettled_candidate(api, &role.id, &senders, &grant.kinds, grant.since, &settled).await
}

struct PreparedRecovery {
    command: Command,
    owner_path: PathBuf,
    launcher: MailboxRecord,
}

impl PreparedRecovery {
    fn prepare(
        cfg: &Config,
        api: &ApiClient,
        listener: &Path,
        setup: &Setup,
        target: LaunchTarget,
        message: &MailboxMessageRef,
    ) -> Result<Option<Self>, CliError> {
        let launch_path = target.owner_path.join("launcher");
        let launcher = match MailboxRecord::open(&launch_path) {
            Ok(launcher) => launcher,
            Err(_) if MailboxRecord::is_owned(&launch_path)? => return Ok(None),
            Err(error) => return Err(error),
        };
        if MailboxRecord::is_owned(&target.owner_path)? {
            return Ok(None);
        }
        if let Some(previous) = retained_owner(MailboxRecord::read_current(&target.owner_path)?)? {
            let here = ChildIdentity::capture(std::process::id());
            if !here.is_some_and(|identity| previous.relinquished_to(&identity)) {
                return Ok(None);
            }
        }
        let root = mailbox_workspace_root()?;
        let rb = std::env::current_exe()
            .map_err(|error| CliError::state(format!("Could not locate rb: {error}")))?;
        let [Some(workspace), Some(session_file), Some(rb)] = [
            target.cwd.to_str(),
            target.session_file.to_str(),
            rb.to_str(),
        ] else {
            return Err(CliError::state(
                "Pi supervisor paths must use UTF-8.".into(),
            ));
        };
        let binding = json!({
            "role": setup.role,
            "roleId": setup.role_id,
            "session": setup.session,
            "sessionFile": session_file,
            "workspace": workspace,
            "closedEntry": target.closed_entry,
            "messageId": message,
            "server": api.base,
            "rb": rb,
        });
        let session_directory = target.session_file.parent().ok_or_else(|| {
            CliError::state("The enrolled Pi session file has no parent directory.".into())
        })?;
        let runtime = root.join(listener).join("pi-runtime");
        for directory in ["tmp", "bun", "cache", "config", "state", "data"] {
            MailboxRecord::open(&runtime.join(directory))?;
        }
        let temporary = runtime.join("tmp");
        // The native follower still checks trust, the live grant and the exact close under its lease.
        let mut command = Command::new("pi");
        command
            .args(["--mode", "rpc", "--offline", "--agent-dir"])
            .arg(&target.agent_directory)
            .arg("--session-dir")
            .arg(session_directory)
            .arg("--session")
            .arg(&target.session_file)
            .current_dir(&target.cwd)
            .env("REASONBRAID_CLI_STATE", root.join(&cfg.state_dir))
            .env("REASONBRAID_SERVER", &api.base)
            .env("REASONBRAID_PI_SUPERVISOR_BINDING", binding.to_string())
            .env("TMPDIR", &temporary)
            .env("TMP", &temporary)
            .env("TEMP", &temporary)
            .env("BUN_INSTALL_CACHE_DIR", runtime.join("bun"))
            .env("XDG_CACHE_HOME", runtime.join("cache"))
            .env("XDG_CONFIG_HOME", runtime.join("config"))
            .env("XDG_STATE_HOME", runtime.join("state"))
            .env("XDG_DATA_HOME", runtime.join("data"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .kill_on_drop(true);
        Ok(Some(Self {
            command,
            owner_path: target.owner_path,
            launcher,
        }))
    }

    fn start(mut self) -> Result<RecoveryProcess, LaunchFailure> {
        let child = self
            .command
            .spawn()
            .map_err(|error| LaunchFailure::spawn(&error))?;
        let child_identity = child.id().and_then(ChildIdentity::capture);
        let group = child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .and_then(Pid::from_raw)
            .ok_or(LaunchFailure::ProcessObservation)?;
        Ok(RecoveryProcess {
            child,
            group,
            child_identity,
            owner_path: self.owner_path,
            startup_deadline: Some(Instant::now() + STARTUP),
            _launcher: self.launcher,
        })
    }
}

struct RecoveryProcess {
    child: Child,
    group: Pid,
    child_identity: Option<ChildIdentity>,
    owner_path: PathBuf,
    startup_deadline: Option<Instant>,
    _launcher: MailboxRecord,
}

enum StartupChange {
    OwnerConfirmed,
    DeadlineExpired,
}

impl RecoveryProcess {
    fn has_owner_witness(&self) -> bool {
        let Some(identity) = &self.child_identity else {
            return false;
        };
        MailboxRecord::read_current(&self.owner_path.join(LAST_OWNER))
            .and_then(retained_owner)
            .is_ok_and(|owner| owner.as_ref() == Some(identity))
    }

    fn check_startup(&mut self) -> Option<StartupChange> {
        let deadline = self.startup_deadline?;
        let owner = MailboxRecord::read_current(&self.owner_path)
            .and_then(retained_owner)
            .ok()
            .flatten();
        if owner.is_some()
            && owner == self.child.id().and_then(ChildIdentity::capture)
            && MailboxRecord::is_owned(&self.owner_path).unwrap_or(false)
        {
            self.startup_deadline = None;
            return Some(StartupChange::OwnerConfirmed);
        }
        (Instant::now() >= deadline).then_some(StartupChange::DeadlineExpired)
    }
}
