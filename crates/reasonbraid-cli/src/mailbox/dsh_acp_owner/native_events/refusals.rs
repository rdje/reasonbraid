//! Preserve exact DSH refusals independently of the latest interruption.

use super::{decode, MailboxRecord, Outcome, Retained, RECORD};
use crate::CliError;
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

const HISTORY: &str = "dsh-refusals";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Refusal {
    session_id: String,
    turn: u64,
    observed_at: UtcTimestamp,
}

impl Refusal {
    fn observed(report: &Retained) -> Option<Self> {
        matches!(report.event.outcome, Outcome::ContentRefused).then(|| Self {
            session_id: report.event.session.clone(),
            turn: report.event.turn,
            observed_at: report.observed_at,
        })
    }

    fn alert_id(&self, role: &str) -> String {
        let identity = json!(["dsh", role, self.session_id, self.turn]);
        format!("{:x}", Sha256::digest(identity.to_string()))
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    #[serde(deserialize_with = "crate::state_store::unique_map")]
    entries: BTreeMap<String, Refusal>,
}

impl Journal {
    fn read(bytes: Option<Vec<u8>>, role: &str) -> Result<Self, CliError> {
        let Some(bytes) = bytes else {
            return Ok(Self::default());
        };
        let invalid = || CliError::state("Invalid retained DSH refusals.".into());
        let journal: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if journal
            .entries
            .iter()
            .any(|(id, event)| event.turn == 0 || event.alert_id(role) != *id)
        {
            return Err(invalid());
        }
        Ok(journal)
    }

    fn record(&mut self, role: &str, observed: Refusal) -> UtcTimestamp {
        self.entries
            .entry(observed.alert_id(role))
            .or_insert(observed)
            .observed_at
    }

    fn ordered(self) -> Vec<(String, Refusal)> {
        let mut entries: Vec<_> = self.entries.into_iter().collect();
        entries.sort_by(|(left_id, left), (right_id, right)| {
            (left.observed_at, left_id).cmp(&(right.observed_at, right_id))
        });
        entries
    }
}

pub(in crate::mailbox) fn retain(
    path: &Path,
    role: &str,
    previous: Option<&Retained>,
    report: &mut Retained,
) -> Result<(), CliError> {
    let previous = previous.and_then(Refusal::observed);
    let current = Refusal::observed(report);
    if previous.is_none() && current.is_none() {
        return Ok(());
    }
    let record = MailboxRecord::open_with_observers(&path.join(HISTORY))?;
    let mut journal = Journal::read(record.load()?, role)?;
    let original_count = journal.entries.len();
    if let Some(previous) = previous {
        journal.record(role, previous);
    }
    if let Some(current) = current {
        report.observed_at = journal.record(role, current);
    }
    if journal.entries.len() != original_count {
        let bytes = serde_json::to_vec(&journal)
            .map_err(|_| CliError::state("Could not encode retained DSH refusals.".into()))?;
        record.publish(&bytes)?;
    }
    Ok(())
}

fn read(path: &Path, role: &str, frontend: Option<Retained>) -> Result<Journal, CliError> {
    // Read both latest records before history. Writers retain each refusal
    // in history before replacing its latest record.
    let acp = MailboxRecord::read_current(&path.join(RECORD))?
        .map(|bytes| decode(&bytes))
        .transpose()?;
    let mut journal = Journal::read(MailboxRecord::read_current(&path.join(HISTORY))?, role)?;
    for previous in acp
        .iter()
        .chain(frontend.iter())
        .filter_map(Refusal::observed)
    {
        journal.record(role, previous);
    }
    Ok(journal)
}

pub(in crate::mailbox) fn contains(
    path: &Path,
    role: &str,
    frontend: Option<Retained>,
    alert_id: &str,
) -> Result<bool, CliError> {
    Ok(read(path, role, frontend)?.entries.contains_key(alert_id))
}

pub(in crate::mailbox) fn list(
    path: &Path,
    role: &str,
    frontend: Option<Retained>,
) -> Result<Vec<Value>, CliError> {
    Ok(read(path, role, frontend)?
        .ordered()
        .into_iter()
        .map(|(id, event)| {
            json!({
                "alert_id": id, "session_id": event.session_id, "turn": event.turn,
                "observed_at": event.observed_at, "code": "CONTENT_REFUSED", "source": "turn/end",
            })
        })
        .collect())
}

pub(in crate::mailbox) fn next_pending(
    path: &Path,
    role: &str,
    frontend: Option<Retained>,
    has_receipt: impl Fn(&str) -> Result<bool, CliError>,
) -> Result<Option<String>, CliError> {
    for (id, _) in read(path, role, frontend)?.ordered() {
        if !has_receipt(&id)? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}
