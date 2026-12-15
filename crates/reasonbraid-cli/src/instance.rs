//! Start the retained checkout service through its existing supervisor.

use crate::{state_store::mailbox_workspace_root, CliError};
use tokio::process::Command;

const START_SERVICE: &str = "deploy/start_local_service.py";

pub async fn run_instance_start() -> Result<String, CliError> {
    let checkout_required =
        || CliError::usage("Run rb instance start from the prepared ReasonBraid checkout.".into());
    let root = mailbox_workspace_root().map_err(|_| checkout_required())?;
    if !root.join("crates/reasonbraid-cli/Cargo.toml").is_file()
        || !root.join(START_SERVICE).is_file()
    {
        return Err(checkout_required());
    }

    let output = Command::new("python3")
        .args(["-B", START_SERVICE, "--new"])
        .current_dir(root)
        .output()
        .await
        .map_err(|error| {
            CliError::state(format!(
                "Could not run the local instance launcher: {error}"
            ))
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.trim().is_empty() {
        return Err(CliError::state(format!(
            "The local instance launcher exited with {}.",
            output.status
        )));
    }
    Err(CliError::state(stderr.trim_end().to_owned()))
}
