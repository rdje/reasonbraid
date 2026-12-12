//! Retain exact Claude Code terminal refusals across launches of the paired role.

use super::{CliError, MailboxRecord, RefusalObservation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    latest: Option<String>,
    #[serde(deserialize_with = "crate::state_store::unique_map")]
    entries: BTreeMap<String, RefusalObservation>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StoredRefusals {
    Journal(Journal),
    Single(RefusalObservation),
}

impl Journal {
    fn read(bytes: Option<Vec<u8>>, role: &str) -> Result<Self, CliError> {
        let Some(bytes) = bytes else {
            return Ok(Self::default());
        };
        let invalid = || CliError::state("Invalid retained Claude Code refusals.".into());
        let journal = match serde_json::from_slice(&bytes).map_err(|_| invalid())? {
            StoredRefusals::Journal(journal) => journal,
            StoredRefusals::Single(previous) => {
                let id = alert_id(role, &previous);
                Self {
                    latest: Some(id.clone()),
                    entries: BTreeMap::from([(id, previous)]),
                }
            }
        };
        if journal
            .latest
            .as_ref()
            .is_some_and(|id| !journal.entries.contains_key(id))
            || journal.latest.is_none() != journal.entries.is_empty()
            || journal
                .entries
                .iter()
                .any(|(id, event)| *id != alert_id(role, event))
        {
            return Err(invalid());
        }
        Ok(journal)
    }

    fn ordered(self) -> Vec<(String, RefusalObservation)> {
        let mut observations: Vec<_> = self.entries.into_iter().collect();
        observations.sort_by(|(left_id, left), (right_id, right)| {
            (left.observed_at, left_id).cmp(&(right.observed_at, right_id))
        });
        observations
    }
}

fn alert_id(role: &str, observation: &RefusalObservation) -> String {
    let identity = json!([
        "claude_code",
        role,
        observation.session_id,
        observation.turn_id
    ]);
    format!("{:x}", Sha256::digest(identity.to_string()))
}

pub(super) fn retain(
    path: &Path,
    role: &str,
    observation: RefusalObservation,
) -> Result<(), CliError> {
    let record = MailboxRecord::open_with_observers(path)?;
    let mut journal = Journal::read(record.load()?, role)?;
    let id = alert_id(role, &observation);
    if journal.entries.contains_key(&id) {
        return Ok(());
    }
    journal.latest = Some(id.clone());
    journal.entries.insert(id, observation);
    let bytes = serde_json::to_vec(&journal)
        .map_err(|_| CliError::state("Could not encode retained Claude Code refusals.".into()))?;
    record.publish(&bytes)
}

pub(super) fn latest(path: &Path, role: &str) -> Result<Option<RefusalObservation>, CliError> {
    let mut journal = Journal::read(MailboxRecord::read_current(path)?, role)?;
    Ok(journal.latest.and_then(|id| journal.entries.remove(&id)))
}

pub(super) fn contains(path: &Path, role: &str, id: &str) -> Result<bool, CliError> {
    let journal = Journal::read(MailboxRecord::read_current(path)?, role)?;
    Ok(journal.entries.contains_key(id))
}

pub(super) fn next_pending(
    path: &Path,
    role: &str,
    has_receipt: impl Fn(&str) -> Result<bool, CliError>,
) -> Result<Option<String>, CliError> {
    let journal = Journal::read(MailboxRecord::read_current(path)?, role)?;
    for (id, _) in journal.ordered() {
        if !has_receipt(&id)? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

pub(super) fn list(path: &Path, role: &str) -> Result<Vec<Value>, CliError> {
    let journal = Journal::read(MailboxRecord::read_current(path)?, role)?;
    Ok(journal
        .ordered()
        .into_iter()
        .map(|(id, event)| {
            json!({
                "alert_id": id,
                "session_id": event.session_id,
                "turn_id": event.turn_id,
                "observed_at": event.observed_at,
            })
        })
        .collect())
}
