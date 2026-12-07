//! Run authorized Codex wake checks on the managed mailbox stream.

use super::{attempt, receipt_path, Grant, Status, WAKE_RECHECK};
use crate::{
    mailbox::{kimi_managed_wake, listener_path, role_mailbox},
    state_store::{mailbox_workspace_root, MailboxRecord},
    ApiClient, CliError, Config, StateFile,
};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::{Component, Path, PathBuf},
};
use tokio::{sync::watch, time};
use uuid::Uuid;

const CONFIG: &str = "codex-managed-wake";
const OUTCOME: &str = "managed/codex-wake";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ManagedGrant {
    revision: String,
    grant: Grant,
}

impl ManagedGrant {
    fn read(path: &Path) -> Result<Option<Self>, CliError> {
        MailboxRecord::read_current(&path.join(CONFIG))?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid managed Codex wake grant.".into()))
            })
            .transpose()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Outcome {
    revision: String,
    at: UtcTimestamp,
    status: Status,
}

fn invalid_paths() -> CliError {
    CliError::usage("The managed Codex workspace and socket must be in this Git worktree.".into())
}

fn relative(root: &Path, path: &Path) -> Result<PathBuf, CliError> {
    path.strip_prefix(root)
        .map(Path::to_path_buf)
        .map_err(|_| invalid_paths())
}

fn directory(root: &Path, path: &Path) -> Result<PathBuf, CliError> {
    if path
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(invalid_paths());
    }
    let path = root.join(path);
    let metadata = path.metadata().map_err(|_| invalid_paths())?;
    if !metadata.is_dir()
        || metadata.dev() != root.metadata().map_err(|_| invalid_paths())?.dev()
        || path.canonicalize().map_err(|_| invalid_paths())? != path
        || path
            .ancestors()
            .take_while(|ancestor| *ancestor != root)
            .any(|ancestor| ancestor.join(".git").symlink_metadata().is_ok())
    {
        return Err(invalid_paths());
    }
    Ok(path)
}

fn socket(root: &Path, path: &Path) -> Result<PathBuf, CliError> {
    let parent = directory(root, path.parent().ok_or_else(invalid_paths)?)?;
    let device = parent.metadata().map_err(|_| invalid_paths())?.dev();
    let path = parent.join(path.file_name().ok_or_else(invalid_paths)?);
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_socket() && metadata.dev() == device => Ok(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
        _ => Err(invalid_paths()),
    }
}

pub(in crate::mailbox) fn reserves_binding(path: &Path) -> Result<bool, CliError> {
    Ok(ManagedGrant::read(path)?
        .is_some_and(|managed| managed.grant.reserves_binding(UtcTimestamp::now())))
}

/// Save or pause one host-authorized Codex wake grant for a saved role.
pub fn configure(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let mut grant = Grant::read()?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    grant.validate_role(&role.id)?;
    let root = mailbox_workspace_root()?;
    grant.pairing.workspace = relative(&root, &grant.pairing.workspace)?;
    grant.pairing.socket = relative(&root, &grant.pairing.socket)?;
    directory(&root, &grant.pairing.workspace)?;
    socket(&root, &grant.pairing.socket)?;

    let binding = listener_path(cfg, &api, &role);
    let _configuration = MailboxRecord::open(&binding.join("managed-wake-config"))?;
    if grant.reserves_binding(UtcTimestamp::now()) && kimi_managed_wake::reserves_binding(&binding)?
    {
        return Err(CliError::usage(
            "Pause the existing managed Kimi wake grant for this role before enabling Codex wake."
                .into(),
        ));
    }
    let managed = ManagedGrant {
        revision: Uuid::now_v7().to_string(),
        grant,
    };
    let bytes = serde_json::to_vec(&managed)
        .map_err(|_| CliError::state("Could not encode the managed Codex wake grant.".into()))?;
    MailboxRecord::open(&binding.join(CONFIG))?.publish(&bytes)?;
    Ok(json!({"status":"configured"}).to_string())
}

pub(in crate::mailbox) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(managed) = ManagedGrant::read(path)? else {
        return Ok(None);
    };
    let mut last_attempt = None;
    let mut watching = false;
    if let Some(record) = MailboxRecord::reader(&path.join(OUTCOME))? {
        if MailboxRecord::is_owned(&path.join("managed"))? && record.is_owned()? {
            watching = true;
            last_attempt = record
                .read_current()?
                .map(|bytes| serde_json::from_slice::<Option<Outcome>>(&bytes))
                .transpose()
                .map_err(|_| CliError::state("Invalid managed Codex wake status.".into()))?
                .flatten()
                .filter(|outcome| outcome.revision == managed.revision)
                .map(|outcome| json!({"status": outcome.status, "at": outcome.at}));
        }
    }
    let state = if !managed.grant.active() {
        "inactive"
    } else if watching {
        "watching"
    } else {
        "configured"
    };
    Ok(Some(json!({"state": state, "last_attempt": last_attempt})))
}

pub(in crate::mailbox) fn open_outcome(path: &Path) -> Result<MailboxRecord, CliError> {
    let record = MailboxRecord::open(&path.join(OUTCOME))?;
    record.publish(b"null")?;
    Ok(record)
}

pub(in crate::mailbox) async fn watch(
    api: &ApiClient,
    role: &str,
    path: &Path,
    report: &MailboxRecord,
    mut inbox: watch::Receiver<bool>,
    running: impl Fn() -> Result<bool, CliError>,
) {
    let Ok(root) = mailbox_workspace_root() else {
        return;
    };
    let mut previous: Option<(String, Status)> = None;
    loop {
        let changed = tokio::select! {
            changed = inbox.changed() => {
                if changed.is_err() { return; }
                true
            }
            _ = time::sleep(WAKE_RECHECK), if *inbox.borrow() => false,
        };
        if !*inbox.borrow() {
            previous = None;
            continue;
        }
        let Ok(Some(mut managed)) = ManagedGrant::read(path) else {
            continue;
        };
        let revision = managed.revision.clone();
        if !changed
            && previous.as_ref().is_some_and(|(prior, status)| {
                prior == &revision && *status == Status::WaitingForMail
            })
        {
            continue;
        }
        let result = check(api, role, path, &root, &mut managed, || {
            Ok(*inbox.borrow()
                && running()?
                && !kimi_managed_wake::reserves_binding(path)?
                && ManagedGrant::read(path)?.is_some_and(|saved| saved.revision == revision))
        })
        .await;
        if result != Status::Submitted
            && previous
                .as_ref()
                .is_some_and(|(prior, status)| prior == &revision && *status == result)
        {
            continue;
        }
        let outcome = Outcome {
            revision,
            at: UtcTimestamp::now(),
            status: result,
        };
        if let Ok(bytes) = serde_json::to_vec(&outcome) {
            if report.publish(&bytes).is_ok() {
                previous = Some((outcome.revision, result));
            }
        }
    }
}

async fn check(
    api: &ApiClient,
    role: &str,
    path: &Path,
    root: &Path,
    managed: &mut ManagedGrant,
    admitted: impl Fn() -> Result<bool, CliError>,
) -> Status {
    let grant = &mut managed.grant;
    if !grant.active() {
        return Status::InactiveGrant;
    }
    let result = async {
        grant.validate_role(role)?;
        grant.pairing.workspace = directory(root, &grant.pairing.workspace)?;
        grant.pairing.socket = socket(root, &grant.pairing.socket)?;
        let record = MailboxRecord::open(&receipt_path(path, grant))?;
        attempt(api, role, grant, &record, admitted).await
    }
    .await;
    match result {
        Ok(status) => status,
        Err(error) => error.retry_status().unwrap_or(Status::DispatchUnavailable),
    }
}
