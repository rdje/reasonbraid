//! Exclusive ownership for Claude Code sessions started by this host.

use super::{listener_path, role_mailbox, terminal_process::ChildIdentity};
use crate::{state_store, state_store::MailboxRecord, CliError, Config, StateFile};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Stdio,
};
use tokio::process::Command;
use uuid::Uuid;

const OWNER: &str = "claude-terminal-owner";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    role_id: String,
    workspace: PathBuf,
    config_dir: PathBuf,
    session_id: String,
    process: Process,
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

fn profile(root: &Path, relative: &Path) -> Result<PathBuf, CliError> {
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

/// Start or resume the exact session registered by this launcher for the saved role.
pub async fn run(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    config_dir: &Path,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let root = state_store::mailbox_workspace_root()?;
    let workdir = std::env::current_dir().map_err(|error| {
        CliError::state(format!(
            "Could not resolve the Claude Code work directory: {error}"
        ))
    })?;
    let workspace = workdir.strip_prefix(&root).map_err(|_| {
        CliError::usage("Run the Claude Code terminal from the authorized worktree.".into())
    })?;
    let config = profile(&root, config_dir)?;
    let path = listener_path(cfg, &api, &role);
    let owner = MailboxRecord::open_with_observers(&path.join(OWNER))?;
    let previous = owner.load()?;
    let (mut binding, session_flag) = match decode(previous.as_deref())? {
        Some(binding) => {
            if binding.role_id != role.id
                || binding.workspace != workspace
                || binding.config_dir != config_dir
            {
                return Err(CliError::usage(
                    "Use the saved Claude Code role, work directory and configuration directory."
                        .into(),
                ));
            }
            match &binding.process {
                Process::Exited { .. } => (),
                Process::Running { child } if child.departed() => (),
                _ => {
                    return Err(CliError::state(
                        "The previous Claude Code owner is still live or could not be verified."
                            .into(),
                    ));
                }
            }
            (binding, "--resume")
        }
        None => (
            Binding {
                role_id: role.id,
                workspace: workspace.into(),
                config_dir: config_dir.into(),
                session_id: Uuid::now_v7().to_string(),
                process: Process::Launching,
            },
            "--session-id",
        ),
    };
    let temporary = root.join(&path).join("claude-terminal-temp");
    drop(MailboxRecord::open(&temporary)?);

    binding.process = Process::Launching;
    save(&owner, &binding)?;
    let child = Command::new("claude")
        .arg(session_flag)
        .arg(&binding.session_id)
        .current_dir(workdir)
        .env("CLAUDE_CONFIG_DIR", config)
        .env("CLAUDE_CODE_DISABLE_AGENT_VIEW", "1")
        .env("DISABLE_AUTOUPDATER", "1")
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .env("REASONBRAID_CLI_STATE", root.join(&cfg.state_dir))
        .env("REASONBRAID_SERVER", &api.base)
        .stdin(Stdio::inherit())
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
    let exit = child.wait().await.map_err(|error| {
        CliError::state(format!(
            "Could not observe the Claude Code process exit: {error}"
        ))
    })?;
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

pub(super) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(record) = MailboxRecord::reader(&path.join(OWNER))? else {
        return Ok(None);
    };
    let Some(binding) = decode(record.read_current()?.as_deref())? else {
        return Ok(None);
    };
    let owned = record.is_owned()?;
    let phase = match binding.process {
        Process::Launching if owned => "launching",
        Process::Running { .. } if owned => "running",
        Process::Running { child } if child.departed() => "departed",
        Process::Exited { successful: true } => "exited",
        Process::Exited { successful: false } => "failed",
        _ => "owner_unverified",
    };
    Ok(Some(
        json!({"session_id": binding.session_id, "state": phase}),
    ))
}
