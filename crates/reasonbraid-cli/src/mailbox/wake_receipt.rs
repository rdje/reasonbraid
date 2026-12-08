//! Durable reservations for an opted-in mailbox wake.

use super::{listener_path, role_mailbox};
use crate::{state_store::MailboxRecord, CliError, Config, StateFile};
use reasonbraid_core::MailboxMessageRef;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub enum WakeReceiptAction {
    Reserve(MailboxMessageRef),
    Status,
    Settle(Uuid),
    Release(Uuid),
}

pub enum WakeReceiptSession<'a> {
    Pi(&'a str),
    Claude(&'a str),
    Dsh(&'a str),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    version: u8,
    pending: Option<Receipt>,
    settled: Vec<Receipt>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    id: String,
    message_id: MailboxMessageRef,
}

fn read(raw: Option<Vec<u8>>) -> Result<Ledger, CliError> {
    let Some(raw) = raw else {
        return Ok(Ledger {
            version: 1,
            pending: None,
            settled: Vec::new(),
        });
    };
    let invalid = || CliError::state("Invalid mailbox wake receipt ledger.".into());
    let ledger: Ledger = serde_json::from_slice(&raw).map_err(|_| invalid())?;
    if ledger.version != 1 {
        return Err(invalid());
    }
    Ok(ledger)
}

fn save(writer: &MailboxRecord, ledger: &Ledger) -> Result<(), CliError> {
    let bytes = serde_json::to_vec(ledger)
        .map_err(|_| CliError::state("Could not encode the wake receipt ledger.".into()))?;
    writer.publish(&bytes)
}

fn receipt_path(listener: &Path, binding: [&str; 2]) -> PathBuf {
    let scope = format!("{:x}", Sha256::digest(json!(binding).to_string()));
    listener.join("wake-receipts").join(scope)
}

/// Settled messages for this Claude session, or no eligibility while a receipt is pending.
pub(super) fn claude_settled(
    listener: &Path,
    session: &str,
) -> Result<Option<HashSet<MailboxMessageRef>>, CliError> {
    let path = receipt_path(listener, ["claude", session]);
    let ledger = read(MailboxRecord::read_current(&path)?)?;
    Ok(ledger.pending.is_none().then(|| {
        ledger
            .settled
            .into_iter()
            .map(|receipt| receipt.message_id)
            .collect()
    }))
}

fn reserve(path: &Path, message_id: MailboxMessageRef) -> Result<Value, CliError> {
    let writer = MailboxRecord::open_with_observers(path)?;
    let mut ledger = read(writer.load()?)?;
    if let Some(receipt) = ledger
        .settled
        .iter()
        .find(|receipt| receipt.message_id == message_id)
    {
        return Ok(json!({"status": "settled", "receipt": receipt}));
    }
    if let Some(receipt) = &ledger.pending {
        let status = if receipt.message_id == message_id {
            "pending"
        } else {
            "busy"
        };
        return Ok(json!({"status": status, "receipt": receipt}));
    }
    ledger.pending = Some(Receipt {
        id: Uuid::now_v7().to_string(),
        message_id,
    });
    save(&writer, &ledger)?;
    Ok(json!({"status": "reserved", "receipt": ledger.pending}))
}

fn settle(path: &Path, id: Uuid) -> Result<Value, CliError> {
    let id = id.to_string();
    let writer = MailboxRecord::open_with_observers(path)?;
    let mut ledger = read(writer.load()?)?;
    if let Some(receipt) = ledger.settled.iter().find(|receipt| receipt.id == id) {
        return Ok(json!({"status": "settled", "receipt": receipt}));
    }
    let receipt = ledger
        .pending
        .take()
        .filter(|receipt| receipt.id == id)
        .ok_or_else(|| CliError::usage("No matching wake receipt in this session.".into()))?;
    let response = json!({"status": "settled", "receipt": receipt});
    ledger.settled.push(receipt);
    save(&writer, &ledger)?;
    Ok(response)
}

fn release(path: &Path, id: Uuid) -> Result<Value, CliError> {
    let writer = MailboxRecord::open_with_observers(path)?;
    let mut ledger = read(writer.load()?)?;
    if let Some(receipt) = &ledger.pending {
        if receipt.id != id.to_string() {
            return Err(CliError::usage(
                "No matching wake receipt in this session.".into(),
            ));
        }
        ledger.pending = None;
        save(&writer, &ledger)?;
    }
    Ok(json!({"status": "idle", "receipt": null}))
}

/// Reserve, inspect or settle a Pi wake receipt without invoking the harness.
pub fn run_wake_receipt(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    session: &str,
    action: WakeReceiptAction,
    explicit_server: bool,
) -> Result<String, CliError> {
    run_scoped_wake_receipt(
        cfg,
        state,
        selected_role,
        WakeReceiptSession::Pi(session),
        action,
        explicit_server,
    )
}

/// Keep independent durable receipts for exact local harness sessions.
pub fn run_scoped_wake_receipt(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    session: WakeReceiptSession<'_>,
    action: WakeReceiptAction,
    explicit_server: bool,
) -> Result<String, CliError> {
    fn valid_session_name(id: &str) -> bool {
        id.starts_with(|c: char| c.is_ascii_alphanumeric())
            && id.ends_with(|c: char| c.is_ascii_alphanumeric())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    }

    let binding = match session {
        WakeReceiptSession::Pi(id) => {
            if !valid_session_name(id) {
                return Err(CliError::usage("Supply an exact Pi session ID.".into()));
            }
            ["pi", id]
        }
        WakeReceiptSession::Claude(id) => {
            if !Uuid::parse_str(id).is_ok_and(|session| session.to_string() == id) {
                return Err(CliError::usage(
                    "Supply an exact Claude Code session UUID.".into(),
                ));
            }
            ["claude", id]
        }
        WakeReceiptSession::Dsh(id) => {
            if id.len() > 256 || !valid_session_name(id) {
                return Err(CliError::usage("Supply an exact DSH session ID.".into()));
            }
            ["dsh", id]
        }
    };
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let path = receipt_path(&listener_path(cfg, &api, &role), binding);
    let response = match action {
        WakeReceiptAction::Reserve(message_id) => reserve(&path, message_id)?,
        WakeReceiptAction::Settle(id) => settle(&path, id)?,
        WakeReceiptAction::Release(id) => release(&path, id)?,
        WakeReceiptAction::Status => {
            let ledger = read(MailboxRecord::read_current(&path)?)?;
            let status = if ledger.pending.is_some() {
                "pending"
            } else {
                "idle"
            };
            json!({"status": status, "receipt": ledger.pending})
        }
    };
    Ok(response.to_string())
}
