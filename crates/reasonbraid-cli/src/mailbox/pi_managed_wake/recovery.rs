//! Read the enrolled native Pi session without replaying its conversation.

use crate::{
    state_store::{mailbox_workspace_root, open_mailbox_worktree_input, MailboxRecord},
    CliError,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Command,
};

const MAX_ENTRY_BYTES: u64 = 16 * 1024;
const PHASE_ENTRY: &str = "reasonbraid-mailbox-session-phase";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recovery {
    agent_directory: PathBuf,
    session_file: PathBuf,
}

pub(super) struct LaunchTarget {
    pub(super) cwd: PathBuf,
    pub(super) agent_directory: PathBuf,
    pub(super) session_file: PathBuf,
    pub(super) owner_path: PathBuf,
    pub(super) closed_entry: String,
}

#[derive(Deserialize)]
pub(super) struct SessionHeader {
    #[serde(rename = "type")]
    kind: String,
    pub(super) id: String,
    pub(super) cwd: PathBuf,
}

impl Recovery {
    pub(super) fn verify(&self, workspace: &Path, session: &str) -> Result<(), CliError> {
        self.open(workspace, session).map(drop)
    }

    pub(super) fn launch_target(
        &self,
        workspace: &Path,
        session: &str,
    ) -> Result<Option<LaunchTarget>, CliError> {
        let Some(closed_entry) = self.owned_close_entry(workspace, session)? else {
            return Ok(None);
        };
        let root = mailbox_workspace_root()?;
        let moved = || CliError::state("The enrolled Pi work directory moved.".into());
        if !workspace
            .components()
            .all(|part| matches!(part, Component::Normal(name) if name != ".git"))
        {
            return Err(moved());
        }
        let enrolled_cwd = root.join(workspace);
        // Pi compares the workspace as a string, including at the repository root.
        let cwd = enrolled_cwd
            .canonicalize()
            .ok()
            .filter(|canonical| canonical == &enrolled_cwd)
            .ok_or_else(moved)?;
        let device = root.metadata().map_err(read_error)?.dev();
        let valid = cwd
            .metadata()
            .is_ok_and(|metadata| metadata.is_dir() && metadata.dev() == device)
            && git_at(&cwd)
                .args(["rev-parse", "--show-toplevel"])
                .output()
                .is_ok_and(|result| {
                    use std::os::unix::ffi::OsStrExt;
                    result.status.success()
                        && result.stdout.strip_suffix(b"\n") == Some(root.as_os_str().as_bytes())
                });
        if !valid {
            return Err(moved());
        }
        Ok(Some(LaunchTarget {
            cwd,
            agent_directory: root.join(&self.agent_directory),
            session_file: root.join(&self.session_file),
            owner_path: self.owner_path(&self.session_file, session)?,
            closed_entry,
        }))
    }

    pub(super) fn owner_path(
        &self,
        selected_file: &Path,
        session: &str,
    ) -> Result<PathBuf, CliError> {
        let root = mailbox_workspace_root()?;
        let relative = selected_file.strip_prefix(&root).unwrap_or(selected_file);
        if relative != self.session_file.as_path() {
            return Err(CliError::usage(
                "The displayed Pi session file does not match the enrolled recovery file.".into(),
            ));
        }
        let parent = self.session_file.parent().ok_or_else(|| {
            CliError::state("The enrolled Pi session file has no parent directory.".into())
        })?;
        // All roles and state stores referring to this file use the same local lease.
        let identity = format!("{:x}", Sha256::digest(session.as_bytes()));
        if let Some(anchor) = super::relocation::lease_anchor(relative, &identity) {
            return Ok(root.join(anchor));
        }
        Ok(root
            .join(parent)
            .join(".reasonbraid-pi-owner")
            .join(identity))
    }

    pub(super) fn retained_phase(
        &self,
        workspace: &Path,
        session: &str,
    ) -> Result<&'static str, CliError> {
        Ok(if self.read_closure(workspace, session)?.is_some() {
            "closed_idle"
        } else {
            "held"
        })
    }

    pub(super) fn owned_close_entry(
        &self,
        workspace: &Path,
        session: &str,
    ) -> Result<Option<String>, CliError> {
        owned_close(&mut self.open(workspace, session)?, session)
    }

    fn read_closure(&self, workspace: &Path, session: &str) -> Result<Option<Value>, CliError> {
        read_closure(&mut self.open(workspace, session)?, session)
    }

    fn open(&self, workspace: &Path, session: &str) -> Result<File, CliError> {
        let root = mailbox_workspace_root()?;
        let (file, header, _) = self.open_bound_file(&root, session)?;
        if header.cwd != root.join(workspace) {
            return Err(invalid_session());
        }
        Ok(file)
    }

    pub(super) fn session_file(&self) -> &Path {
        &self.session_file
    }

    pub(super) fn with_session_file(&self, session_file: PathBuf) -> Self {
        Self {
            agent_directory: self.agent_directory.clone(),
            session_file,
        }
    }

    pub(super) fn open_bound_file(
        &self,
        root: &Path,
        session: &str,
    ) -> Result<(File, SessionHeader, u64), CliError> {
        if self.agent_directory.as_os_str().is_empty()
            || !self.session_file.starts_with(&self.agent_directory)
            || ![&self.agent_directory, &self.session_file]
                .into_iter()
                .all(|path| {
                    path.components()
                        .all(|part| matches!(part, Component::Normal(name) if name != ".git"))
                })
        {
            return Err(invalid_session());
        }
        if self.session_file.parent() == Some(self.agent_directory.as_path()) {
            return Err(CliError::usage(
                "Use a session subdirectory. Pi moves sessions placed at its agent directory root during startup.".into(),
            ));
        }
        let home = root.join(&self.agent_directory);
        if MailboxRecord::reader(&home)?.is_none()
            || home.symlink_metadata().map_err(read_error)?.mode() & 0o077 != 0
            || !self.is_ignored(root)?
        {
            return Err(invalid_session());
        }
        let mut file =
            open_mailbox_worktree_input(&self.session_file)?.ok_or_else(invalid_session)?;
        let (header, bytes) = session_header(&mut file)?;
        if header.id != session {
            return Err(invalid_session());
        }
        Ok((file, header, bytes))
    }

    fn is_ignored(&self, root: &Path) -> Result<bool, CliError> {
        for path in [&self.agent_directory, &self.session_file] {
            if !git_at(root)
                .args(["check-ignore", "-q", "--"])
                .arg(path)
                .output()
                .map_err(read_error)?
                .status
                .success()
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

pub(super) fn session_header(file: &mut File) -> Result<(SessionHeader, u64), CliError> {
    file.rewind().map_err(read_error)?;
    let mut bytes = Vec::new();
    BufReader::new(file.take(MAX_ENTRY_BYTES))
        .read_until(b'\n', &mut bytes)
        .map_err(read_error)?;
    let header: SessionHeader =
        serde_json::from_slice(bytes.strip_suffix(b"\n").ok_or_else(invalid_session)?)
            .map_err(|_| invalid_session())?;
    if header.kind != "session" || !header.cwd.is_absolute() {
        return Err(invalid_session());
    }
    Ok((header, bytes.len() as u64))
}

pub(super) fn owned_close(file: &mut File, session: &str) -> Result<Option<String>, CliError> {
    Ok(read_closure(file, session)?
        .filter(|entry| entry["data"]["ownerLease"] == true)
        .and_then(|entry| {
            entry["id"]
                .as_str()
                .filter(|id| !id.is_empty() && id.len() <= 128)
                .map(str::to_owned)
        }))
}

fn read_closure(file: &mut File, session: &str) -> Result<Option<Value>, CliError> {
    let bytes = file.seek(SeekFrom::End(0)).map_err(read_error)?;
    let window = bytes.min(MAX_ENTRY_BYTES);
    file.seek(SeekFrom::Start(bytes - window))
        .map_err(read_error)?;
    let mut tail = Vec::new();
    file.take(window)
        .read_to_end(&mut tail)
        .map_err(read_error)?;
    let Some(line) = tail.strip_suffix(b"\n") else {
        return Ok(None);
    };
    let last = match line.iter().rposition(|byte| *byte == b'\n') {
        Some(start) => &line[start + 1..],
        None if bytes <= window => line,
        None => return Ok(None),
    };
    Ok(serde_json::from_slice::<Value>(last).ok().filter(|entry| {
        entry["type"] == "custom"
            && entry["customType"] == PHASE_ENTRY
            && entry["data"]["version"] == 1
            && entry["data"]["session"] == session
            && entry["data"]["phase"] == "closed_idle"
    }))
}

fn invalid_session() -> CliError {
    CliError::usage(
        "Supply the exact saved Pi session in a private ignored agent directory.".into(),
    )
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

fn read_error(error: std::io::Error) -> CliError {
    CliError::state(format!(
        "Could not inspect the enrolled Pi session: {error}"
    ))
}
