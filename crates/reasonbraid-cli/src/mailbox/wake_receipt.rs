//! Durable reservations for an opted-in mailbox wake.

use super::{listener_path, role_mailbox};
use crate::{
    state_store::{MailboxRecord, MailboxRecordReader, MailboxRecordScope},
    CliError, Config, StateFile,
};
use reasonbraid_core::MailboxMessageRef;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub(super) mod index;

pub enum WakeReceiptAction {
    Reserve(MailboxMessageRef),
    Status,
    StartDispatch(Uuid),
    Settle(Uuid),
    Release(Uuid),
    ReleaseUnused(Uuid),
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

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    id: String,
    message_id: MailboxMessageRef,
    // Older DSH receipts may already have reached the runtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dispatch_started: Option<bool>,
}

fn read(raw: Option<Vec<u8>>) -> Result<Ledger, CliError> {
    let Some(raw) = raw else {
        return Ok(Ledger {
            version: 2,
            pending: None,
            settled: Vec::new(),
        });
    };
    let invalid = || CliError::state("Invalid mailbox wake receipt ledger.".into());
    let ledger: Ledger = serde_json::from_slice(&raw).map_err(|_| invalid())?;
    if ledger.version != 1 && (ledger.version != 2 || !ledger.settled.is_empty()) {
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

fn messages(scope: MailboxRecordScope<'_>) -> index::Index<'_> {
    index::Index::new(scope, "settled-v2/messages")
}

fn receipt_ids(scope: MailboxRecordScope<'_>) -> index::Index<'_> {
    index::Index::new(scope, "settled-v2/receipts")
}

fn pending_settlement(
    scope: MailboxRecordScope<'_>,
    ledger: &Ledger,
) -> Result<Option<Receipt>, CliError> {
    let Some(pending) = ledger.pending.as_ref().filter(|_| ledger.version == 2) else {
        return Ok(None);
    };
    let recorded = receipt_ids(scope).get::<Receipt>(&pending.id)?;
    if recorded.as_ref().is_some_and(|receipt| receipt != pending) {
        return Err(CliError::state(
            "Conflicting pending wake settlement.".into(),
        ));
    }
    Ok(recorded)
}

fn open_writer(path: &Path) -> Result<(MailboxRecord, Ledger), CliError> {
    let writer = MailboxRecord::open_with_observers(path)?;
    let mut ledger = read(writer.load()?)?;
    if ledger.version == 1 {
        let mut by_message = BTreeMap::new();
        let mut by_receipt = BTreeMap::new();
        for receipt in std::mem::take(&mut ledger.settled) {
            by_message
                .entry(receipt.message_id.as_str().to_owned())
                .or_insert_with(|| receipt.clone());
            by_receipt.entry(receipt.id.clone()).or_insert(receipt);
        }
        messages(writer.scope()).import(by_message)?;
        receipt_ids(writer.scope()).import(by_receipt)?;
        ledger.version = 2;
        save(&writer, &ledger)?;
    }
    if let Some(intent) = pending_settlement(writer.scope(), &ledger)? {
        // A durable receipt ID is the settlement intent. Publish the message
        // key before releasing the pending slot.
        messages(writer.scope()).insert(intent.message_id.as_str(), intent.clone())?;
        ledger.pending = None;
        save(&writer, &ledger)?;
    }
    Ok((writer, ledger))
}

fn read_current(path: &Path) -> Result<(Ledger, Option<MailboxRecordReader>), CliError> {
    let Some(reader) = MailboxRecord::reader(path)? else {
        return Ok((read(None)?, None));
    };
    let ledger = read(reader.read_current()?)?;
    if pending_settlement(reader.scope(), &ledger)?.is_some() {
        let (writer, ledger) = open_writer(path)?;
        return Ok((ledger, Some(writer.into_reader())));
    }
    Ok((ledger, Some(reader)))
}

pub(super) enum SettledReceipts {
    Inline(HashSet<MailboxMessageRef>),
    Indexed(Option<MailboxRecordReader>),
}

impl SettledReceipts {
    pub(super) fn contains(&self, message: &MailboxMessageRef) -> Result<bool, CliError> {
        match self {
            Self::Inline(legacy) => Ok(legacy.contains(message)),
            Self::Indexed(Some(reader)) => Ok(messages(reader.scope())
                .get::<Receipt>(message.as_str())?
                .is_some()),
            Self::Indexed(None) => Ok(false),
        }
    }
}

/// Read the exact session's settled receipts when no dispatch remains pending.
pub(super) fn settled_receipts(
    listener: &Path,
    binding: [&str; 2],
) -> Result<Option<SettledReceipts>, CliError> {
    let path = receipt_path(listener, binding);
    let (ledger, reader) = read_current(&path)?;
    Ok(ledger.pending.is_none().then(|| match ledger.version {
        1 => SettledReceipts::Inline(
            ledger
                .settled
                .into_iter()
                .map(|receipt| receipt.message_id)
                .collect(),
        ),
        _ => SettledReceipts::Indexed(reader),
    }))
}

fn reserve(path: &Path, message_id: MailboxMessageRef, dsh: bool) -> Result<Value, CliError> {
    let (writer, mut ledger) = open_writer(path)?;
    if let Some(receipt) = messages(writer.scope()).get::<Receipt>(message_id.as_str())? {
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
        dispatch_started: dsh.then_some(false),
    });
    save(&writer, &ledger)?;
    Ok(json!({"status": "reserved", "receipt": ledger.pending}))
}

fn start_dispatch(path: &Path, id: Uuid) -> Result<Value, CliError> {
    let id = id.to_string();
    let (writer, mut ledger) = open_writer(path)?;
    let receipt = ledger
        .pending
        .as_mut()
        .filter(|receipt| receipt.id == id)
        .ok_or_else(|| CliError::usage("No matching wake receipt in this session.".into()))?;
    if receipt.dispatch_started != Some(false) {
        return Err(CliError::usage(
            "The DSH wake receipt has no unused reservation.".into(),
        ));
    }
    receipt.dispatch_started = Some(true);
    let response = json!({"status": "started", "receipt": receipt});
    save(&writer, &ledger)?;
    Ok(response)
}

fn settle(path: &Path, id: Uuid) -> Result<Value, CliError> {
    let id = id.to_string();
    let (writer, mut ledger) = open_writer(path)?;
    if let Some(receipt) = receipt_ids(writer.scope()).get::<Receipt>(&id)? {
        return Ok(json!({"status": "settled", "receipt": receipt}));
    }
    let receipt = ledger
        .pending
        .take()
        .filter(|receipt| receipt.id == id)
        .ok_or_else(|| CliError::usage("No matching wake receipt in this session.".into()))?;
    if receipt.dispatch_started == Some(false) {
        return Err(CliError::usage(
            "The DSH wake receipt has no recorded dispatch.".into(),
        ));
    }
    let response = json!({"status": "settled", "receipt": receipt});
    receipt_ids(writer.scope()).insert(&id, receipt.clone())?;
    messages(writer.scope()).insert(receipt.message_id.as_str(), receipt.clone())?;
    save(&writer, &ledger)?;
    Ok(response)
}

fn release(path: &Path, id: Uuid, only_unused: bool) -> Result<Value, CliError> {
    let (writer, mut ledger) = open_writer(path)?;
    if let Some(receipt) = &ledger.pending {
        if receipt.id != id.to_string() {
            return Err(CliError::usage(
                "No matching wake receipt in this session.".into(),
            ));
        }
        if only_unused && receipt.dispatch_started != Some(false) {
            return Ok(json!({"status": "pending", "receipt": receipt}));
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

/// Validate a native session name used by the Pi and DSH ledgers.
pub(super) fn valid_session_name(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.ends_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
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
    let dsh = matches!(&session, WakeReceiptSession::Dsh(_));
    if !dsh
        && matches!(
            &action,
            WakeReceiptAction::StartDispatch(_) | WakeReceiptAction::ReleaseUnused(_)
        )
    {
        return Err(CliError::usage(
            "This wake receipt action requires DSH.".into(),
        ));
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
        WakeReceiptAction::Reserve(message_id) => reserve(&path, message_id, dsh)?,
        WakeReceiptAction::StartDispatch(id) => start_dispatch(&path, id)?,
        WakeReceiptAction::Settle(id) => settle(&path, id)?,
        WakeReceiptAction::Release(id) => release(&path, id, false)?,
        WakeReceiptAction::ReleaseUnused(id) => release(&path, id, true)?,
        WakeReceiptAction::Status => {
            let (ledger, _) = read_current(&path)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);

    impl Drop for Fixture {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                std::fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    #[test]
    fn wake_receipts_import_a_full_legacy_ledger_and_finish_partial_settlement() {
        let root = crate::state_store::mailbox_workspace_root().unwrap();
        let fixture = Fixture(
            root.join("target/cli-wake-receipt-tests")
                .join(Uuid::now_v7().to_string()),
        );
        let mut path = fixture.0.clone();
        for _ in path.strip_prefix(root).unwrap().components().count()..64 {
            path.push("d");
        }
        let path = path.as_path();
        let legacy_receipt = |sequence: usize| Receipt {
            id: Uuid::from_u128(0x00000000000070008000000000000000 | sequence as u128).to_string(),
            message_id: MailboxMessageRef::new(format!("msg_{sequence:08x}{}", "x".repeat(1012)))
                .unwrap(),
            dispatch_started: None,
        };
        let expected = legacy_receipt(0);
        let mut legacy = Ledger {
            version: 1,
            pending: None,
            settled: Vec::new(),
        };
        let max_record_bytes = 8 * 1024 * 1024;
        let header_bytes = serde_json::to_vec(&legacy).unwrap().len();
        let entry_bytes = serde_json::to_vec(&expected).unwrap().len() + 1;
        let count = (max_record_bytes - header_bytes) / entry_bytes;
        legacy.settled.extend((0..count).map(legacy_receipt));
        let writer = MailboxRecord::open(path).unwrap();
        assert!(writer.scope().open_child(Path::new("../outside")).is_err());
        assert!(writer.scope().open_child(Path::new(".git")).is_err());
        let bytes = serde_json::to_vec(&legacy).unwrap();
        assert!(bytes.len() <= max_record_bytes && bytes.len() + entry_bytes > max_record_bytes);
        writer.publish(&bytes).unwrap();
        drop(writer);

        let restored = json!({"status":"settled", "receipt":expected});
        assert_eq!(
            reserve(path, expected.message_id.clone(), false).unwrap(),
            restored
        );
        assert_eq!(
            settle(path, Uuid::parse_str(&expected.id).unwrap()).unwrap(),
            restored
        );

        let message = MailboxMessageRef::new("msg_after_migration").unwrap();
        let new = reserve(path, message.clone(), true).unwrap();
        assert_eq!(new["status"], "reserved");
        let id = Uuid::parse_str(new["receipt"]["id"].as_str().unwrap()).unwrap();
        start_dispatch(path, id).unwrap();
        let (writer, ledger) = open_writer(path).unwrap();
        let pending = ledger.pending.unwrap();
        receipt_ids(writer.scope())
            .insert(&pending.id, pending.clone())
            .unwrap();
        drop(writer);

        let (resumed, reader) = read_current(path).unwrap();
        assert_eq!(resumed.version, 2);
        assert!(resumed.pending.is_none() && resumed.settled.is_empty());
        assert!(reader
            .unwrap()
            .scope()
            .open_child(Path::new("readonly"))
            .is_err());
        assert!(MailboxRecord::read_current(path).unwrap().unwrap().len() < 1024);
        let settled = json!({"status":"settled", "receipt":pending});
        assert_eq!(reserve(path, message, true).unwrap(), settled);
        assert_eq!(settle(path, id).unwrap(), settled);
        assert_eq!(
            settle(path, Uuid::parse_str(&expected.id).unwrap()).unwrap(),
            restored
        );
    }
}
