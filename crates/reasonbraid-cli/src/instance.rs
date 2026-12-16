//! Manage retained instances owned by the local ReasonBraid checkout.

use crate::{state_store::mailbox_workspace_root, CliError};
use std::num::NonZeroU16;
use tokio::process::Command;

pub async fn run_instance_start() -> Result<String, CliError> {
    run_instance_start_with_ports(None, None).await
}

/// Start a fresh instance, selecting an unused port for each omitted argument.
pub async fn run_instance_start_with_ports(
    port: Option<NonZeroU16>,
    pg_port: Option<NonZeroU16>,
) -> Result<String, CliError> {
    let port = port.map(|port| port.to_string());
    let pg_port = pg_port.map(|port| port.to_string());
    let mut args = vec!["--new"];
    if let Some(port) = port.as_deref() {
        args.extend(["--port", port]);
    }
    if let Some(pg_port) = pg_port.as_deref() {
        args.extend(["--pg-port", pg_port]);
    }
    run_instance_helper("deploy/start_local_service.py", &args).await
}

pub async fn run_instance_list(json: bool) -> Result<String, CliError> {
    let args: &[&str] = if json { &["--json"] } else { &[] };
    run_instance_helper("deploy/list_local_instances.py", args).await
}

pub async fn run_instance_status(port: NonZeroU16, json: bool) -> Result<String, CliError> {
    let port = port.to_string();
    let mut args = vec!["--status", &port];
    if json {
        args.push("--json");
    }
    run_instance_helper("deploy/list_local_instances.py", &args).await
}

pub async fn run_instance_stop(port: NonZeroU16) -> Result<String, CliError> {
    run_instance_helper(
        "deploy/request_local_reload.py",
        &["--stop", &port.to_string()],
    )
    .await
}

async fn run_instance_helper(helper: &str, args: &[&str]) -> Result<String, CliError> {
    let checkout_required =
        || CliError::usage("Run this instance command from the ReasonBraid checkout.".into());
    let root = mailbox_workspace_root().map_err(|_| checkout_required())?;
    if !root.join("crates/reasonbraid-cli/Cargo.toml").is_file() || !root.join(helper).is_file() {
        return Err(checkout_required());
    }

    let output = Command::new("python3")
        .args(["-B", helper])
        .args(args)
        .current_dir(root)
        .output()
        .await
        .map_err(|error| {
            CliError::state(format!("Could not run the local instance command: {error}"))
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.trim().is_empty() {
        return Err(CliError::state(format!(
            "The local instance command exited with {}.",
            output.status
        )));
    }
    Err(CliError::state(stderr.trim_end().to_owned()))
}
