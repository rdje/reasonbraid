//! Own and recover one mailbox worker in an independent terminal.

use super::{
    claude_terminal, dsh_managed_wake, instance_lifetime, listener_origin_required, listener_path,
    listener_should_run, listener_status, listener_worker, mailbox_role_name, role_mailbox,
    validate_connect_name, ActivityVerbosity, ListenerSessionExit, ListenerStreamState,
};
use crate::{
    resolve_principal, state_store::MailboxRecord, ApiClient, CliError, Config, PrincipalRef,
    StateFile,
};
use clap::ValueEnum;
use reasonbraid_core::AgentRoleId;
use rustix::process::Signal;
use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use uuid::Uuid;

const STARTUP_WAIT: Duration = Duration::from_secs(5);
const NO_MATCHING_EXIT: &str = "No matching exited mailbox listener to resume.\n";

/// Conditions under which a host may start the saved role's listener.
#[derive(Clone)]
pub enum ListenerStartCondition {
    Manual,
    PreserveStop,
    PreserveStopFor(String),
    AfterSessionExit(ListenerSessionExit),
}

impl ListenerStartCondition {
    fn allows(&self, managed: &Path, control: Option<&[u8]>) -> Result<bool, CliError> {
        match self {
            Self::Manual => Ok(true),
            Self::PreserveStop | Self::PreserveStopFor(_) => Ok(control != Some(b"stop")),
            Self::AfterSessionExit(exit) => Ok(control == Some(b"stop")
                && ListenerSessionExit::read(managed)?.as_ref() == Some(exit)),
        }
    }

    fn preserves_stop(&self) -> bool {
        matches!(self, Self::PreserveStop | Self::PreserveStopFor(_))
    }

    fn check_binding(&self, path: &Path) -> Result<(), CliError> {
        if let Self::PreserveStopFor(expected) = self {
            if path.file_name().and_then(std::ffi::OsStr::to_str) != Some(expected.as_str()) {
                return Err(CliError::usage(
                    "The saved mailbox no longer matches the expected binding.".into(),
                ));
            }
        }
        Ok(())
    }
}

impl From<bool> for ListenerStartCondition {
    fn from(preserve_stop: bool) -> Self {
        if preserve_stop {
            Self::PreserveStop
        } else {
            Self::Manual
        }
    }
}

fn resolve_listener_role<'a>(
    cfg: &Config,
    state: &'a StateFile,
    selector: &'a str,
    explicit_server: bool,
    condition: &ListenerStartCondition,
    saved_name_error: &'static str,
) -> Result<(ApiClient, PrincipalRef, &'a str), CliError> {
    let is_saved_name = state.principals.contains_key(selector);
    let native_return = matches!(condition, ListenerStartCondition::AfterSessionExit(exit) if exit.native.is_some());
    if !is_saved_name && (!native_return || selector.parse::<AgentRoleId>().is_err()) {
        return Err(CliError::usage(saved_name_error.into()));
    }
    if condition.preserves_stop() {
        validate_connect_name(selector)?;
        if state
            .principals
            .get(selector)
            .is_some_and(|binding| binding.kind == "role" && binding.server.is_none())
        {
            return Err(listener_origin_required());
        }
    }
    let (api, role) = role_mailbox(cfg, state, Some(selector), explicit_server)?;
    if is_saved_name {
        return Ok((api, role, selector));
    }

    let name = state
        .principals
        .iter()
        .find_map(|(name, saved)| {
            if saved.kind != "role"
                || saved.id != role.id
                || saved.server.as_deref() != Some(api.base.as_str())
            {
                return None;
            }
            // A saved name that itself parses as an ID must resolve to this same role.
            resolve_principal(state, name)
                .is_ok_and(|candidate| candidate.kind == "role" && candidate.id == role.id)
                .then_some(name.as_str())
        })
        .ok_or_else(|| {
            CliError::usage("Save this role on its server before resuming the listener.".into())
        })?;
    Ok((api, role, name))
}

/// Start one independent supervisor and report its observed subscription state.
pub async fn run_listener_start(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    preserve_stop: bool,
) -> Result<String, CliError> {
    run_listener_start_when(
        cfg,
        state,
        selected_role,
        explicit_server,
        preserve_stop.into(),
    )
    .await
}

/// Start a detached supervisor if the selected condition still holds.
pub async fn run_listener_start_when(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    condition: ListenerStartCondition,
) -> Result<String, CliError> {
    start_listener(cfg, state, selected_role, explicit_server, condition, false).await
}

/// Recover a bound listener in this process under an external lifecycle owner.
pub async fn run_listener_start_foreground(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    binding: String,
) -> Result<String, CliError> {
    start_listener(
        cfg,
        state,
        selected_role,
        explicit_server,
        ListenerStartCondition::PreserveStopFor(binding),
        true,
    )
    .await
}

async fn start_listener(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    condition: ListenerStartCondition,
    foreground: bool,
) -> Result<String, CliError> {
    let selector = mailbox_role_name(state, selected_role)?;
    let (api, role, name) = resolve_listener_role(
        cfg,
        state,
        selector,
        explicit_server,
        &condition,
        "Choose a saved role name to start its listener.",
    )?;
    let path = listener_path(cfg, &api, &role);
    condition.check_binding(&path)?;
    let preserve_stop = condition.preserves_stop();
    if preserve_stop {
        if let Some(saved) = state.principals.get(name) {
            tokio::join!(
                claude_terminal::dispatch_refusals(&path, &api, &role, saved),
                dsh_managed_wake::refusal_delivery::dispatch(&path, &api, &role, saved),
            );
        }
    }
    if matches!(condition, ListenerStartCondition::AfterSessionExit(_))
        && !wait_for_listener_exit(&path, &condition).await?
    {
        return Ok(NO_MATCHING_EXIT.into());
    }
    if let Some(message) = startup_status(&path, preserve_stop)? {
        return Ok(message.into());
    }
    if MailboxRecord::is_owned(&path.join("supervisor"))? {
        return Ok("Mailbox listener is connecting.\n".into());
    }
    if foreground {
        return run_listener_supervisor_when(
            cfg,
            state,
            selected_role,
            explicit_server,
            ActivityVerbosity::Normal,
            false,
            condition,
        )
        .await;
    }

    let executable = std::env::current_exe()
        .map_err(|error| CliError::state(format!("Could not locate rb: {error}")))?;
    let mut launch = Command::new(executable);
    launch
        .args(["mailbox", "listener", "supervise", "--detached"])
        .arg(format!("--as={selector}"))
        .args(["--server", &api.base])
        .env("REASONBRAID_CLI_STATE", &cfg.state_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    match &condition {
        ListenerStartCondition::Manual => (),
        ListenerStartCondition::PreserveStop => {
            launch.arg("--preserve-stop");
        }
        ListenerStartCondition::PreserveStopFor(binding) => {
            launch.args(["--preserve-stop", "--if-binding", binding]);
        }
        ListenerStartCondition::AfterSessionExit(exit) => {
            launch
                .arg("--if-exit-registration")
                .arg(exit.registration.to_string());
            if let Some(native) = &exit.native {
                launch.arg("--native-session").arg(native.to_string());
            }
        }
    }
    let mut child = launch.spawn().map_err(|error| {
        CliError::state(format!("Could not launch the mailbox supervisor: {error}"))
    })?;
    let end = tokio::time::Instant::now() + STARTUP_WAIT;
    loop {
        if let Some(message) = startup_status(&path, preserve_stop)? {
            return Ok(message.into());
        }
        if let Some(exit) = child.try_wait().map_err(|error| {
            CliError::state(format!("Could not inspect the mailbox supervisor: {error}"))
        })? {
            if MailboxRecord::is_owned(&path.join("supervisor"))? {
                return Ok("Mailbox listener is connecting.\n".into());
            }
            if matches!(condition, ListenerStartCondition::AfterSessionExit(_)) && exit.success() {
                return Ok(NO_MATCHING_EXIT.into());
            }
            return Err(CliError::state(format!(
                "The mailbox supervisor exited before connecting ({exit})."
            )));
        }
        if tokio::time::Instant::now() >= end {
            return Ok(
                "Mailbox listener is connecting. Check rb mailbox listener status --stream.\n"
                    .into(),
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn wait_for_listener_exit(
    path: &Path,
    condition: &ListenerStartCondition,
) -> Result<bool, CliError> {
    let managed = path.join("managed");
    let control = managed.join("control");
    let supervisor = path.join("supervisor");
    let deadline = tokio::time::Instant::now() + STARTUP_WAIT;
    loop {
        if !condition.allows(&managed, MailboxRecord::read_current(&control)?.as_deref())? {
            return Ok(false);
        }
        if !MailboxRecord::is_owned(path)? && !MailboxRecord::is_owned(&supervisor)? {
            return Ok(true);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(CliError::state(
                "The exited mailbox listener did not release its ownership in time.".into(),
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn startup_status(path: &Path, preserve_stop: bool) -> Result<Option<&'static str>, CliError> {
    let stopped =
        MailboxRecord::read_current(&path.join("managed/control"))?.as_deref() == Some(b"stop");
    if stopped && preserve_stop {
        return Ok(Some(
            "Mailbox listener is stopped. Use rb mailbox listener start to resume it.\n",
        ));
    }
    let status = listener_status(path)?;
    if stopped && status.owned {
        return Ok(Some(
            "Mailbox listener is stopping. Start it again after it exits.\n",
        ));
    }
    if status.stream == Some(ListenerStreamState::Ready) {
        return Ok(Some("Mailbox listener ready.\n"));
    }
    if status.owned && !status.managed && !MailboxRecord::is_owned(&path.join("supervisor"))? {
        return Ok(Some("An existing listener owns this mailbox.\n"));
    }
    Ok(None)
}

/// Keep one worker for the selected saved role and display its activity.
pub async fn run_listener_supervisor(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    activity: ActivityVerbosity,
    detached: bool,
    preserve_stop: bool,
) -> Result<String, CliError> {
    run_listener_supervisor_when(
        cfg,
        state,
        selected_role,
        explicit_server,
        activity,
        detached,
        preserve_stop.into(),
    )
    .await
}

/// Claim the saved binding and check the start condition under the control lock.
pub async fn run_listener_supervisor_when(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    activity: ActivityVerbosity,
    detached: bool,
    condition: ListenerStartCondition,
) -> Result<String, CliError> {
    if detached {
        rustix::process::setsid().map_err(|error| {
            CliError::state(format!("Could not detach the mailbox supervisor: {error}"))
        })?;
    }
    let selector = mailbox_role_name(state, selected_role)?;
    let (api, role, name) = resolve_listener_role(
        cfg,
        state,
        selector,
        explicit_server,
        &condition,
        "Choose a saved role name with --as ROLE_NAME to supervise its mailbox.",
    )?;
    let path = listener_path(cfg, &api, &role);
    condition.check_binding(&path)?;
    let managed = path.join("managed");
    let mut instance = instance_lifetime::InstanceObservation::Unconfirmed;
    let generation = Uuid::now_v7().to_string();
    let (lease, control) = {
        let control_path = managed.join("control");
        let control = if matches!(condition, ListenerStartCondition::AfterSessionExit(_)) {
            MailboxRecord::open_with_observers(&control_path)?
        } else {
            MailboxRecord::open(&control_path)?
        };
        if !condition.allows(&managed, control.load()?.as_deref())? {
            return Ok(String::new());
        }
        let lease = MailboxRecord::open(&path.join("supervisor")).map_err(|error| {
            CliError::state(format!(
                "Could not acquire mailbox supervisor ownership: {error}"
            ))
        })?;
        if MailboxRecord::is_owned(&path)? {
            return Err(CliError::state(
                "A mailbox listener already owns this binding.".into(),
            ));
        }
        lease.publish(generation.as_bytes())?;
        control.publish(b"running")?;
        (lease, control.into_reader())
    };
    let _identity = listener_worker::publish_supervisor(&path, &generation)
        .ok()
        .flatten();

    let executable = std::env::current_exe()
        .map_err(|error| CliError::state(format!("Could not locate rb: {error}")))?;
    let level = activity
        .to_possible_value()
        .expect("each activity verbosity is a CLI value");
    let mut worker = Command::new(executable);
    worker
        .args(["mailbox", "listener", "run"])
        .arg(format!("--as={name}"))
        .args(["--server", &api.base, "--activity", level.get_name()])
        .args(["--supervised-by", &generation])
        .env("REASONBRAID_CLI_STATE", &cfg.state_dir)
        .stdin(Stdio::null())
        .kill_on_drop(true);

    while listener_should_run(control.read_current()?)? {
        let mut child = worker.spawn().map_err(|error| {
            CliError::state(format!("Could not run a managed mailbox worker: {error}"))
        })?;
        let exit = tokio::select! {
            biased;
            stopped = async {
                let attached = instance.confirm(&api, &role).await?;
                instance_lifetime::wait_for_shutdown(attached).await
            } => {
                // Closing the supervisor's lease tells the worker to drain and exit.
                drop(lease);
                child.wait().await.map_err(|error| {
                    CliError::state(format!("Could not reap the managed mailbox worker: {error}"))
                })?;
                return stopped.map(|()| String::new());
            }
            exit = child.wait() => exit.map_err(|error| {
                CliError::state(format!("Could not wait for a managed mailbox worker: {error}"))
            })?,
        };
        if exit.success() || !listener_should_run(control.read_current()?)? {
            break;
        }
        let Some(signal) = exit.signal() else {
            return Err(CliError::state(format!(
                "Mailbox worker exited with {exit}."
            )));
        };
        if [Signal::INT, Signal::TERM, Signal::PIPE]
            .iter()
            .any(|expected| signal == expected.as_raw())
        {
            break;
        }
        {
            let mut output = io::stdout().lock();
            writeln!(
                output,
                "ReasonBraid mailbox worker exited unexpectedly. Restarting."
            )
            .and_then(|_| output.flush())
            .map_err(|error| {
                CliError::state(format!("Could not write mailbox notices: {error}"))
            })?;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(String::new())
}
