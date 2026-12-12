//! Retain a typed interruption reported by the directly paired DSH frontend.

use super::{listener_path, role_mailbox, validate_home, Grant, MailboxRecord, Setup};
use crate::{
    mailbox::{dsh_acp_owner::native_events, terminal_process::ChildIdentity},
    state_store::mailbox_workspace_root,
    CliError, Config, StateFile,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

const RECORD: &str = "dsh-frontend-interruption";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Report {
    role: String,
    grant: PathBuf,
    owner: ChildIdentity,
    interruption: native_events::Retained,
}

fn decode(bytes: &[u8]) -> Result<Report, CliError> {
    serde_json::from_slice(bytes)
        .map_err(|_| CliError::state("Invalid DSH frontend interruption record.".into()))
}

/// Accept one bounded native event for an exact private DSH frontend pairing.
pub fn report(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
    grant_path: &Path,
    parent_pid: u32,
) -> Result<String, CliError> {
    let owner = ChildIdentity::capture_parent(parent_pid).ok_or_else(|| {
        CliError::state("The reporting process must be a direct child of the DSH frontend.".into())
    })?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let name = selected_role
        .filter(|name| {
            state
                .principals
                .get(*name)
                .is_some_and(|saved| saved.id == role.id)
        })
        .ok_or_else(|| CliError::usage("Choose the saved DSH role name with --as.".into()))?;
    let root = mailbox_workspace_root()?;
    let home = std::env::var_os("DSH_HOME")
        .and_then(|path| PathBuf::from(path).canonicalize().ok())
        .ok_or_else(|| {
            CliError::usage("Use the DSH frontend's private worktree profile.".into())
        })?;
    let relative_home = home
        .strip_prefix(&root)
        .map_err(|_| CliError::usage("Use the DSH frontend's private worktree profile.".into()))?;
    validate_home(&root, relative_home)?;
    let mut frame = Vec::new();
    io::stdin()
        .lock()
        .take(native_events::FRAME_BYTES as u64)
        .read_to_end(&mut frame)
        .map_err(|error| {
            CliError::state(format!("Could not read the DSH frontend report: {error}"))
        })?;
    let Some(event) = native_events::parse(&frame) else {
        return Err(CliError::usage(
            "Invalid DSH frontend interruption event.".into(),
        ));
    };
    if !grant_matches(grant_path, name, &event.session)? {
        return Err(CliError::usage(
            "The DSH frontend event does not match the paired grant.".into(),
        ));
    }
    let path = listener_path(cfg, &api, &role);
    if let Some(setup) = Setup::read(&path)? {
        let cwd = std::env::current_dir().map_err(|error| {
            CliError::state(format!(
                "Could not find the DSH frontend workspace: {error}"
            ))
        })?;
        if setup.role_id != role.id
            || setup.session != event.session
            || setup.grant != grant_path
            || root.join(setup.workspace) != cwd
            || setup.dsh_home != relative_home
        {
            return Err(CliError::usage(
                "The DSH frontend event does not match the enrolled profile.".into(),
            ));
        }
    }
    let record = MailboxRecord::open_with_observers(&path.join(RECORD))?;
    if let Some(bytes) = record.load()? {
        let previous = decode(&bytes)?;
        if !previous.owner.relinquished_to(&owner)
            || (previous.interruption.event.session == event.session
                && previous.interruption.event.turn >= event.turn)
        {
            return Ok(String::new());
        }
    }
    if ChildIdentity::capture_parent(parent_pid).as_ref() != Some(&owner) {
        return Err(CliError::state("The DSH reporting parent changed.".into()));
    }
    let report = Report {
        role: name.into(),
        grant: grant_path.to_owned(),
        owner,
        interruption: native_events::Retained::new(event),
    };
    let bytes = serde_json::to_vec(&report)
        .map_err(|_| CliError::state("Could not encode the DSH frontend interruption.".into()))?;
    record.publish(&bytes)?;
    Ok(String::new())
}

fn grant_matches(path: &Path, role: &str, session: &str) -> Result<bool, CliError> {
    Ok(Grant::read(path)?.is_some_and(|grant| grant.role == role && grant.session == session))
}

pub(in crate::mailbox) fn status(path: &Path) -> Result<Option<Value>, CliError> {
    let Some(bytes) = MailboxRecord::read_current(&path.join(RECORD))? else {
        return Ok(None);
    };
    let report = decode(&bytes)?;
    if !grant_matches(
        &report.grant,
        &report.role,
        &report.interruption.event.session,
    )? {
        return Ok(None);
    }
    Ok(Some(
        json!({"last_native_interruption":report.interruption.projection()}),
    ))
}
