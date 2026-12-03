//! Durable check-in deadlines for an explicitly paired peer awaiting a window.

use super::{resolve_mailbox_peer_name, role_mailbox, session::Pairing};
use crate::{state_store::MailboxRecord, CliError, Config, StateFile};
use chrono::{DateTime, Utc};
use reasonbraid_core::AgentRoleId;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

mod watch;

pub enum CheckInAction<'a> {
    Arm {
        at: &'a str,
        expires_at: &'a str,
        replace: Option<&'a str>,
    },
    Status,
    Cancel {
        revision: &'a str,
    },
    Watch {
        revision: &'a str,
    },
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Deadline {
    at: i64,
    expires_at: i64,
    pairing: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Reminder {
    version: u8,
    revision: String,
    replaces: Option<String>,
    deadline: Deadline,
    cancelled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dispatch: Option<watch::Dispatch>,
}

fn canonical_revision(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|parsed| parsed.to_string() == value)
}

fn parse_revision(value: &str) -> Result<&str, CliError> {
    if !canonical_revision(value) {
        return Err(CliError::usage(
            "Supply the check-in revision as a UUID.".into(),
        ));
    }
    Ok(value)
}

fn digest(value: Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string()))
}

fn checked_pairing(role: AgentRoleId) -> Result<(Pairing, String), CliError> {
    let pairing = Pairing::read()?;
    if pairing.role_id != role {
        return Err(CliError::usage(
            "The resolved peer differs from the authorized pairing.".into(),
        ));
    }
    let fingerprint = digest(json!([
        pairing.role_id,
        pairing.thread_id,
        pairing.workspace,
        pairing.socket
    ]));
    Ok((pairing, fingerprint))
}

fn timestamp(value: &str) -> Result<i64, CliError> {
    DateTime::parse_from_rfc3339(value)
        .map(|instant| instant.timestamp_millis())
        .map_err(|_| {
            CliError::usage("Supply each check-in time in RFC 3339 format with an offset.".into())
        })
}

fn read(raw: Option<Vec<u8>>) -> Result<Option<Reminder>, CliError> {
    let Some(raw) = raw else { return Ok(None) };
    let invalid = || {
        CliError::state("The stored check-in record is invalid. Preserve it for inspection.".into())
    };
    let record: Reminder = serde_json::from_slice(&raw).map_err(|_| invalid())?;
    let deadline = &record.deadline;
    if record.version != 1
        || !canonical_revision(&record.revision)
        || record
            .replaces
            .as_deref()
            .is_some_and(|id| id == record.revision || !canonical_revision(id))
        || deadline.at >= deadline.expires_at
        || DateTime::from_timestamp_millis(deadline.at).is_none()
        || DateTime::from_timestamp_millis(deadline.expires_at).is_none()
        || deadline.pairing.len() != 64
        || !deadline
            .pairing
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid());
    }
    Ok(Some(record))
}

fn save(writer: &MailboxRecord, record: &Reminder) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(record)
        .map_err(|_| CliError::state("Could not encode the check-in record.".into()))?;
    writer.publish(&bytes)
}

fn stale_revision() -> CliError {
    CliError::usage(
        "The check-in revision changed. Run check-in status before trying again.".into(),
    )
}

fn arm(path: &Path, deadline: Deadline, replace: Option<&str>) -> Result<Reminder, CliError> {
    let writer = MailboxRecord::open(path)?;
    let current = read(writer.load()?)?;
    if let Some(record) = current {
        if record.deadline == deadline && record.replaces.as_deref() == replace {
            return Ok(record);
        }
        if Some(record.revision.as_str()) != replace {
            return Err(stale_revision());
        }
    } else if replace.is_some() {
        return Err(stale_revision());
    }
    if deadline.expires_at <= Utc::now().timestamp_millis() {
        return Err(CliError::usage(
            "The check-in must have a future expiration time.".into(),
        ));
    }
    let record = Reminder {
        version: 1,
        revision: Uuid::now_v7().to_string(),
        replaces: replace.map(str::to_owned),
        deadline,
        cancelled: false,
        dispatch: None,
    };
    save(&writer, &record)?;
    Ok(record)
}

fn cancel(path: &Path, revision: &str) -> Result<Reminder, CliError> {
    let writer = MailboxRecord::open(path)?;
    let mut record = read(writer.load()?)?.ok_or_else(stale_revision)?;
    if record.revision != revision {
        return Err(stale_revision());
    }
    if !record.cancelled {
        record.cancelled = true;
        save(&writer, &record)?;
    }
    Ok(record)
}

fn formatted_timestamp(value: i64) -> String {
    DateTime::from_timestamp_millis(value)
        .expect("validated timestamp")
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn format_status(record: Option<Reminder>, json_out: bool) -> Result<String, CliError> {
    let Some(record) = record else {
        return if json_out {
            crate::or_json(&json!({"state": "none"}), true)
        } else {
            Ok("No check-in deadline is recorded.\n".into())
        };
    };
    let now = Utc::now().timestamp_millis();
    let state = if record.cancelled {
        "cancelled"
    } else if now >= record.deadline.expires_at {
        "expired"
    } else if now >= record.deadline.at {
        "due"
    } else {
        "armed"
    };
    let at = formatted_timestamp(record.deadline.at);
    let expires_at = formatted_timestamp(record.deadline.expires_at);
    let dispatch = record.dispatch.map(watch::Dispatch::label);
    if json_out {
        let mut outcome = json!({"state": state, "revision": record.revision, "at": at, "expires_at": expires_at});
        if let Some(dispatch) = dispatch {
            outcome["dispatch"] = json!(dispatch);
        }
        return crate::or_json(&outcome, true);
    }
    let dispatch = dispatch.map_or_else(String::new, |result| format!(", dispatch {result}"));
    Ok(format!(
        "Check-in {state} for {at}, expires {expires_at}, revision {}{dispatch}.\n",
        record.revision
    ))
}

/// Manage a deadline owned by the observing role and verified peer address.
pub async fn run_check_in(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    action: CheckInAction<'_>,
    json_out: bool,
    explicit_server: bool,
) -> Result<String, CliError> {
    if selected_role.is_some_and(|name| !state.principals.contains_key(name)) {
        return Err(CliError::usage(
            "Choose a saved coordinator role name with --as.".into(),
        ));
    }
    let (api, observer) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let role = resolve_mailbox_peer_name(&api, &observer, peer).await?;
    let scope = digest(json!([api.base, observer.id, role]));
    let path = cfg.state_dir.join("check-ins").join(scope);
    let record = match action {
        CheckInAction::Arm {
            at,
            expires_at,
            replace,
        } => {
            let at = timestamp(at)?;
            let expires_at = timestamp(expires_at)?;
            if at >= expires_at {
                return Err(CliError::usage(
                    "The check-in expiration must follow its deadline.".into(),
                ));
            }
            let replace = replace.map(parse_revision).transpose()?;
            let (_, pairing) = checked_pairing(role)?;
            Some(arm(
                &path,
                Deadline {
                    at,
                    expires_at,
                    pairing,
                },
                replace,
            )?)
        }
        CheckInAction::Status => read(MailboxRecord::read(&path)?)?,
        CheckInAction::Cancel { revision } => Some(cancel(&path, parse_revision(revision)?)?),
        CheckInAction::Watch { revision } => {
            let revision = parse_revision(revision)?;
            let (pairing, fingerprint) = checked_pairing(role)?;
            let current = watch::wait(&path, revision, &fingerprint).await?;
            if watch::eligible(&current) {
                if resolve_mailbox_peer_name(&api, &observer, peer).await? != role {
                    return Err(CliError::usage(
                        "The peer address changed while waiting for check-in.".into(),
                    ));
                }
                Some(watch::dispatch(&path, revision, &fingerprint, &pairing).await?)
            } else {
                Some(current)
            }
        }
    };
    format_status(record, json_out)
}
