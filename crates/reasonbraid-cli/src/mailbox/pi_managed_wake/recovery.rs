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

#[derive(Deserialize)]
struct SessionHeader {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    cwd: PathBuf,
}

impl Recovery {
    pub(super) fn verify(&self, workspace: &Path, session: &str) -> Result<(), CliError> {
        self.open(workspace, session).map(drop)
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
        Ok(self
            .read_closure(workspace, session)?
            .filter(|entry| entry["data"]["ownerLease"] == true)
            .and_then(|entry| {
                entry["id"]
                    .as_str()
                    .filter(|id| !id.is_empty() && id.len() <= 128)
                    .map(str::to_owned)
            }))
    }

    fn read_closure(&self, workspace: &Path, session: &str) -> Result<Option<Value>, CliError> {
        let mut file = self.open(workspace, session)?;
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

    fn open(&self, workspace: &Path, session: &str) -> Result<File, CliError> {
        let invalid = || {
            CliError::usage(
                "Supply the exact saved Pi session in a private ignored agent directory.".into(),
            )
        };
        if self.agent_directory.as_os_str().is_empty()
            || !self.session_file.starts_with(&self.agent_directory)
            || ![&self.agent_directory, &self.session_file]
                .into_iter()
                .all(|path| {
                    path.components()
                        .all(|part| matches!(part, Component::Normal(name) if name != ".git"))
                })
        {
            return Err(invalid());
        }
        let root = mailbox_workspace_root()?;
        let home = root.join(&self.agent_directory);
        if MailboxRecord::reader(&home)?.is_none()
            || home.symlink_metadata().map_err(read_error)?.mode() & 0o077 != 0
            || !self.is_ignored(&root)?
        {
            return Err(invalid());
        }
        let mut file = open_mailbox_worktree_input(&self.session_file)?.ok_or_else(invalid)?;
        let mut header = Vec::new();
        BufReader::new((&mut file).take(MAX_ENTRY_BYTES))
            .read_until(b'\n', &mut header)
            .map_err(read_error)?;
        let header: SessionHeader =
            serde_json::from_slice(header.strip_suffix(b"\n").ok_or_else(invalid)?)
                .map_err(|_| invalid())?;
        if header.kind != "session" || header.id != session || header.cwd != root.join(workspace) {
            return Err(invalid());
        }
        Ok(file)
    }

    fn is_ignored(&self, root: &Path) -> Result<bool, CliError> {
        for path in [&self.agent_directory, &self.session_file] {
            let mut git = Command::new("git");
            git.current_dir(root)
                .args(["check-ignore", "-q", "--"])
                .arg(path);
            for (name, _) in
                std::env::vars_os().filter(|(name, _)| name.to_string_lossy().starts_with("GIT_"))
            {
                git.env_remove(name);
            }
            if !git.output().map_err(read_error)?.status.success() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn read_error(error: std::io::Error) -> CliError {
    CliError::state(format!(
        "Could not inspect the enrolled Pi session: {error}"
    ))
}
