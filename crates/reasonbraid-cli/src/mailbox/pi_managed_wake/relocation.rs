//! Prepare and adopt an exact native Pi copy in a relocated worktree.

use super::{
    recovery::{owned_close, session_header},
    retained_owner, Setup, CONFIG,
};
use crate::{
    mailbox::{listener_path, role_mailbox, terminal_process::ChildIdentity},
    state_store::{mailbox_workspace_root, open_mailbox_worktree_input, MailboxRecord},
    CliError, Config, StateFile,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    time,
};
use uuid::Uuid;

const STARTUP: Duration = Duration::from_secs(30);
const MAX_RPC_BYTES: u64 = 128 * 1024;
const STATE_REQUEST: &[u8] = b"{\"id\":\"reasonbraid-relocation\",\"type\":\"get_state\"}\n";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Preparation {
    session: String,
    source_file: PathBuf,
    prepared_file: PathBuf,
    source_sha256: String,
    closed_entry: String,
}

/// Prepare and retain a verified relocated copy without changing the saved binding.
pub async fn prepare(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (_, setup, _configuration) = enrolled(cfg, state, selected_role, explicit_server)?;
    let recovery = setup.recovery.as_ref().ok_or_else(invalid_binding)?;
    let root = mailbox_workspace_root()?;
    let cwd = root.join(&setup.workspace);
    let source_file = recovery.session_file();
    let owner_path = recovery.owner_path(source_file, &setup.session)?;
    let (_launcher, _owner) = unowned(&owner_path)?;
    let (mut source, header, header_bytes) = recovery.open_bound_file(&root, &setup.session)?;
    if header.cwd == cwd {
        return Err(CliError::usage(
            "The saved Pi session already uses this work directory.".into(),
        ));
    }
    let closed_entry = owned_close(&mut source, &setup.session)?.ok_or_else(|| {
        CliError::state("The saved Pi session has no retained owned ordinary close.".into())
    })?;
    let source_sha256 = fingerprint(&mut source, 0)?;
    let history_sha256 = fingerprint(&mut source, header_bytes)?;
    let publication = owner_path.join("relocation");
    let record = MailboxRecord::open(&publication)?;
    let work = publication.join(Uuid::now_v7().to_string());
    for folder in [
        "agent", "sessions", "tmp", "bun", "cache", "config", "state", "data",
    ] {
        MailboxRecord::open(&work.join(folder))?;
    }
    let candidate = fork_session(&root.join(source_file), &setup.session, &cwd, &work).await?;
    if candidate.parent() != Some(work.join("sessions").as_path())
        || attempt_publication(&candidate) != Some(publication.as_path())
    {
        return Err(CliError::state(
            "Pi selected a session outside the private relocation directory.".into(),
        ));
    }
    let relative = candidate
        .strip_prefix(&root)
        .map_err(|_| invalid_binding())?;
    verify_copy(
        relative,
        &cwd,
        &setup.session,
        &history_sha256,
        &closed_entry,
    )?;
    let (mut current, _, _) = recovery.open_bound_file(&root, &setup.session)?;
    if fingerprint(&mut current, 0)? != source_sha256 {
        return Err(source_changed());
    }
    let prepared = Preparation {
        session: setup.session,
        source_file: source_file.to_owned(),
        prepared_file: relative.to_owned(),
        source_sha256,
        closed_entry,
    };
    let bytes = serde_json::to_vec(&prepared)
        .map_err(|_| CliError::state("Could not encode the verified Pi relocation.".into()))?;
    record.publish(&bytes)?;
    Ok(result("prepared", &prepared.prepared_file))
}

/// Adopt a verified copy under the same native lease and mailbox identity.
pub fn adopt(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (listener, mut setup, _configuration) =
        enrolled(cfg, state, selected_role, explicit_server)?;
    let recovery = setup.recovery.as_ref().ok_or_else(invalid_binding)?;
    let root = mailbox_workspace_root()?;
    let cwd = root.join(&setup.workspace);
    let source_file = recovery.session_file();
    let owner_path = recovery.owner_path(source_file, &setup.session)?;
    let (mut source, header, header_bytes) = recovery.open_bound_file(&root, &setup.session)?;
    if header.cwd == cwd {
        return Ok(result("already_current", source_file));
    }
    require_absent(&header.cwd)?;
    let (_launcher, _owner) = unowned(&owner_path)?;
    let publication = owner_path.join("relocation");
    let bytes = MailboxRecord::read_current(&publication)?.ok_or_else(|| {
        CliError::usage("Prepare a verified Pi relocation before adopting it.".into())
    })?;
    let prepared: Preparation =
        serde_json::from_slice(&bytes).map_err(|_| invalid_preparation())?;
    let relative_publication = publication
        .strip_prefix(&root)
        .map_err(|_| invalid_preparation())?;
    if prepared.session != setup.session
        || prepared.source_file.as_path() != source_file
        || attempt_publication(&prepared.prepared_file) != Some(relative_publication)
    {
        return Err(invalid_preparation());
    }
    if fingerprint(&mut source, 0)? != prepared.source_sha256
        || owned_close(&mut source, &setup.session)?.as_deref()
            != Some(prepared.closed_entry.as_str())
    {
        return Err(source_changed());
    }
    let history = fingerprint(&mut source, header_bytes)?;
    verify_copy(
        &prepared.prepared_file,
        &cwd,
        &setup.session,
        &history,
        &prepared.closed_entry,
    )?;
    let (mut current, _, _) = recovery.open_bound_file(&root, &setup.session)?;
    if fingerprint(&mut current, 0)? != prepared.source_sha256 {
        return Err(source_changed());
    }
    let next = recovery.with_session_file(prepared.prepared_file.clone());
    next.verify(&setup.workspace, &setup.session)?;
    if next.owner_path(&prepared.prepared_file, &setup.session)? != owner_path {
        return Err(invalid_preparation());
    }
    setup.recovery = Some(next);
    let bytes = serde_json::to_vec(&setup)
        .map_err(|_| CliError::state("Could not encode the relocated Pi wake setup.".into()))?;
    require_absent(&header.cwd)?;
    MailboxRecord::open(&listener.join(CONFIG))?.publish(&bytes)?;
    Ok(result("adopted", &prepared.prepared_file))
}

fn enrolled(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<(PathBuf, Setup, MailboxRecord), CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let listener = listener_path(cfg, &api, &role);
    let configuration = MailboxRecord::open(&listener.join("managed-wake-config"))?;
    let setup = Setup::read(&listener)?.ok_or_else(invalid_binding)?;
    if !setup.matches_session(&api, &role, &setup.session)? {
        return Err(invalid_binding());
    }
    Ok((listener, setup, configuration))
}

fn unowned(owner_path: &Path) -> Result<(MailboxRecord, MailboxRecord), CliError> {
    let launcher = MailboxRecord::open(&owner_path.join("launcher"))?;
    let owner = MailboxRecord::open(owner_path)?;
    if let Some(previous) = retained_owner(owner.load()?)? {
        let current = ChildIdentity::capture(std::process::id());
        if !current.is_some_and(|identity| previous.relinquished_to(&identity)) {
            return Err(CliError::state(
                "The retained Pi session still has a native owner.".into(),
            ));
        }
    }
    Ok((launcher, owner))
}

fn require_absent(path: &Path) -> Result<(), CliError> {
    match path.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(read_error(error)),
        Ok(_) => Err(CliError::state(
            "The former Pi work directory still exists. Keep the current binding until the move is complete.".into(),
        )),
    }
}

fn attempt_publication(file: &Path) -> Option<&Path> {
    let sessions = file.parent()?;
    let attempt = sessions.parent()?;
    let publication = attempt.parent()?;
    let id = Uuid::parse_str(attempt.file_name()?.to_str()?).ok()?;
    (file.extension()? == "jsonl"
        && sessions.file_name()? == "sessions"
        && publication.file_name()? == "relocation"
        && id.get_version_num() == 7)
        .then_some(publication)
}

/// A relocated native file shares the original lease across roles and state stores.
pub(super) fn lease_anchor<'a>(file: &'a Path, identity: &str) -> Option<&'a Path> {
    let anchor = attempt_publication(file)?.parent()?;
    (anchor.file_name()? == OsStr::new(identity)
        && anchor.parent()?.file_name()? == ".reasonbraid-pi-owner")
        .then_some(anchor)
}

fn verify_copy(
    relative: &Path,
    cwd: &Path,
    session: &str,
    history: &str,
    closed_entry: &str,
) -> Result<(), CliError> {
    let mut copy = open_mailbox_worktree_input(relative)?.ok_or_else(invalid_preparation)?;
    let (candidate_header, candidate_header_bytes) = session_header(&mut copy)?;
    if candidate_header.id != session
        || candidate_header.cwd != cwd
        || fingerprint(&mut copy, candidate_header_bytes)? != history
        || owned_close(&mut copy, session)?.as_deref() != Some(closed_entry)
    {
        return Err(CliError::state(
            "The prepared Pi session did not preserve the exact history and close.".into(),
        ));
    }
    copy.sync_all().map_err(read_error)?;
    // Synchronize the directory entry before publishing a record that refers to it.
    let directory = relative.parent().ok_or_else(invalid_preparation)?;
    MailboxRecord::open(directory)?;
    Ok(())
}

fn result(state: &str, session_file: &Path) -> String {
    format!("{}\n", json!({"state":state, "session_file":session_file}))
}

fn invalid_binding() -> CliError {
    CliError::usage("Use this role's enrolled Pi recovery worktree.".into())
}

fn invalid_preparation() -> CliError {
    CliError::state("The saved Pi relocation does not match the enrolled session.".into())
}

fn source_changed() -> CliError {
    CliError::state("The enrolled Pi session changed during relocation.".into())
}

fn fingerprint(file: &mut File, start: u64) -> Result<String, CliError> {
    file.seek(SeekFrom::Start(start)).map_err(read_error)?;
    let mut sha = Sha256::new();
    let mut bytes = [0; 64 * 1024];
    loop {
        let count = file.read(&mut bytes).map_err(read_error)?;
        if count == 0 {
            return Ok(format!("{:x}", sha.finalize()));
        }
        sha.update(&bytes[..count]);
    }
}

async fn fork_session(
    source: &Path,
    session: &str,
    cwd: &Path,
    work: &Path,
) -> Result<PathBuf, CliError> {
    let temporary = work.join("tmp");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut child = Command::new("pi")
        .args([
            "--mode",
            "rpc",
            "--offline",
            "--no-approve",
            "--no-extensions",
            "--no-mcp",
            "--no-tools",
            "--no-context-files",
            "--agent-dir",
        ])
        .arg(work.join("agent"))
        .arg("--session-dir")
        .arg(work.join("sessions"))
        .arg("--fork")
        .arg(source)
        .args(["--session-id", session])
        .current_dir(cwd)
        .env_clear()
        .env("PATH", path)
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .env("BUN_INSTALL_CACHE_DIR", work.join("bun"))
        .env("XDG_CACHE_HOME", work.join("cache"))
        .env("XDG_CONFIG_HOME", work.join("config"))
        .env("XDG_STATE_HOME", work.join("state"))
        .env("XDG_DATA_HOME", work.join("data"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| CliError::state(format!("Could not start Pi for relocation: {error}")))?;
    let result = time::timeout(STARTUP, fork_output(&mut child, session))
        .await
        .map_err(|_| CliError::state("Pi relocation preparation timed out.".into()))
        .and_then(|result| result);
    if result.is_err() {
        let _ = child.kill().await;
    }
    result
}

async fn fork_output(child: &mut Child, session: &str) -> Result<PathBuf, CliError> {
    let invalid = || CliError::state("Pi did not confirm the exact relocated session.".into());
    let mut input = child.stdin.take().ok_or_else(invalid)?;
    let mut output = BufReader::new(child.stdout.take().ok_or_else(invalid)?).take(MAX_RPC_BYTES);
    input.write_all(STATE_REQUEST).await.map_err(read_error)?;
    let file = loop {
        let mut line = Vec::new();
        output
            .read_until(b'\n', &mut line)
            .await
            .map_err(read_error)?;
        if !line.ends_with(b"\n") {
            return Err(invalid());
        }
        let reply: Value = serde_json::from_slice(&line).map_err(|_| invalid())?;
        if reply["type"] == "response" && reply["id"] == "reasonbraid-relocation" {
            if reply["success"] != true || reply["data"]["sessionId"] != session {
                return Err(invalid());
            }
            break PathBuf::from(reply["data"]["sessionFile"].as_str().ok_or_else(invalid)?);
        }
    };
    drop(input);
    if !child.wait().await.map_err(read_error)?.success() {
        return Err(invalid());
    }
    Ok(file)
}

fn read_error(error: io::Error) -> CliError {
    CliError::state(format!("Could not verify the Pi relocation: {error}"))
}
