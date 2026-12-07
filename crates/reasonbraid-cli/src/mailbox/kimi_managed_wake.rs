//! Dispatch saved Kimi wakes from the managed mailbox subscription.

use super::{
    events::can_reconnect,
    kimi_acp::{self, DispatchError, Grant, KimiReceiptAction, Status},
    kimi_cli, listener_path, role_mailbox,
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, StateFile};
use reasonbraid_core::UtcTimestamp;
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
const OBSERVE_INTERVAL: Duration = Duration::from_secs(2);
const MAX_WAKE_RETRIES: u8 = 3;

#[derive(Deserialize, Serialize)]
struct ManagedGrant {
    generation: String,
    launch_id: String,
    workspace: PathBuf,
    grant: Grant,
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

    fn closed_at(&self, path: &Path) -> Result<Option<UtcTimestamp>, CliError> {
        let closed = kimi_cli::closed_at(path, &self.grant.session_id, &self.launch_id)?;
        if closed.is_some() && MailboxRecord::is_owned(&path.join(TERMINAL_OWNER))? {
            return Ok(None);
        }
        Ok(closed)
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
    if kimi_cli::paired_launch(&path, &grant.session_id)?.as_deref() != Some(launch_id.as_str()) {
        return Err(invalid_launch());
    }
    grant.home()?;
    let root = crate::state_store::mailbox_workspace_root()?;
    let workspace = kimi_acp::current_workspace()?;
    let workspace = workspace
        .strip_prefix(root)
        .map_err(|_| CliError::state("The Kimi work directory left its Git worktree.".into()))?
        .to_path_buf();
    let managed = ManagedGrant {
        generation: Uuid::now_v7().to_string(),
        launch_id,
        workspace,
        grant,
    };
    let bytes = serde_json::to_vec(&managed)
        .map_err(|_| CliError::state("Could not encode the managed Kimi wake grant.".into()))?;
    MailboxRecord::open(&path.join(GRANT))?.publish(&bytes)?;
    Ok(json!({"status":"configured"}).to_string())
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
            || managed.closed_at(&path)?.is_none()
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
    let managed = ManagedGrant::read(&path)?.ok_or_else(|| {
        CliError::usage("Configure the host's saved Kimi wake grant before launching.".into())
    })?;
    managed.grant.validate_role(&role.id)?;
    let session = &managed.grant.session_id;
    let launch = &managed.launch_id;
    let owner = MailboxRecord::open(&path.join(TERMINAL_OWNER))?;
    let previous = owner.load()?;
    if previous.as_deref() == Some(launch.as_bytes())
        || !kimi_cli::awaiting_first_signal(&path, session, launch)?
    {
        return Err(CliError::usage(
            "Pair and configure a fresh host launch UUID for this terminal.".into(),
        ));
    }

    let home = managed.grant.home()?;
    let workspace = managed.workspace()?;
    owner.publish(launch.as_bytes())?;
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
    let exit = child.wait().await.map_err(|error| {
        CliError::state(format!("Could not observe the Kimi Code CLI exit: {error}"))
    })?;
    kimi_cli::record_process_exit(&path, session, launch)?;
    if exit.success() {
        Ok(String::new())
    } else {
        Err(CliError::state(format!(
            "Kimi Code CLI exited with {exit}."
        )))
    }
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
    let state = if managed.grant.remaining().is_zero() {
        "inactive"
    } else if managed.closed_at(path)?.is_some() {
        "session_closed"
    } else {
        "awaiting_close"
    };
    Ok(Some(json!({"state": state, "last_attempt": last})))
}

pub(super) async fn watch(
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
        let Ok(Some(closed_at)) = managed.closed_at(path) else {
            previous = None;
            candidate_retry_at = None;
            continue;
        };
        if managed.grant.validate_role(role_id).is_err() || managed.grant.remaining().is_zero() {
            previous = None;
            candidate_retry_at = None;
            continue;
        }
        let next = (&managed.generation, closed_at);
        if (changed && candidate_retry_at.is_none())
            || previous
                .as_ref()
                .map(|(generation, close)| (generation, *close))
                != Some(next)
        {
            retries = MAX_WAKE_RETRIES + 1;
            previous = Some((managed.generation.clone(), closed_at));
            candidate_retry_at = None;
        }
        if retries == 0 || candidate_retry_at.is_some_and(|deadline| Instant::now() < deadline) {
            continue;
        }
        let admitted = || {
            Ok(*inbox.borrow()
                && running()?
                && ManagedGrant::read(path)?
                    .is_some_and(|grant| grant.generation == managed.generation)
                && managed.closed_at(path)? == Some(closed_at))
        };
        let attempt = match managed.workspace() {
            Ok(workspace) => {
                kimi_acp::dispatch(cfg, api, path, &workspace, &managed.grant, admitted).await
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
