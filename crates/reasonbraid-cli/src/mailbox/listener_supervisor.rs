//! Own and recover one mailbox worker in an independent terminal.

use super::{
    listener_path, listener_should_run, mailbox_role_name, role_mailbox, ActivityVerbosity,
};
use crate::{state_store::MailboxRecord, CliError, Config, StateFile};
use clap::ValueEnum;
use rustix::process::Signal;
use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use uuid::Uuid;

/// Keep one worker for the selected saved role and display its activity.
pub async fn run_listener_supervisor(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    activity: ActivityVerbosity,
) -> Result<String, CliError> {
    let name = mailbox_role_name(state, selected_role)?;
    if !state.principals.contains_key(name) {
        return Err(CliError::usage(
            "Choose a saved role name with --as ROLE_NAME to supervise its mailbox.".into(),
        ));
    }
    let (api, role) = role_mailbox(cfg, state, Some(name), explicit_server)?;
    let path = listener_path(cfg, &api, &role);
    let generation = Uuid::now_v7().to_string();
    let (_lease, control) = {
        let control = MailboxRecord::open(&path.join("managed/control"))?;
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
        control.publish(b"running")?;
        lease.publish(generation.as_bytes())?;
        (lease, control.into_reader())
    };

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

    while listener_should_run(control.read()?)? {
        let exit = worker.status().await.map_err(|error| {
            CliError::state(format!("Could not run a managed mailbox worker: {error}"))
        })?;
        if exit.success() || !listener_should_run(control.read()?)? {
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
