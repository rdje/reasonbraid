//! Expose retained reports and exact operator receipts without contacting Codex.

use super::{policy_source, valid_stop_id, Ledger, MailboxRecord, Observer};
use crate::{CliError, Config, StateFile};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Deserialize, Serialize)]
#[serde(transparent)]
struct Receipts(
    #[serde(deserialize_with = "crate::state_store::unique_map")] BTreeMap<String, i64>,
);

impl Receipts {
    fn read(bytes: Option<Vec<u8>>) -> Result<Self, CliError> {
        let Some(bytes) = bytes else {
            return Ok(Self::default());
        };
        let invalid = || CliError::state("Invalid policy alert receipts.".into());
        let receipts: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if receipts.0.keys().any(|id| !valid_stop_id(id)) {
            return Err(invalid());
        }
        Ok(receipts)
    }

    fn acknowledge(path: &Path, id: &str) -> Result<i64, CliError> {
        let writer = MailboxRecord::open_with_observers(path)?;
        let mut receipts = Self::read(writer.load()?)?;
        if let Some(at) = receipts.0.get(id) {
            return Ok(*at);
        }
        let at = UtcTimestamp::now().unix_millis();
        receipts.0.insert(id.to_owned(), at);
        let bytes = serde_json::to_vec(&receipts)
            .map_err(|_| CliError::state("Could not encode policy alert receipts.".into()))?;
        writer.publish(&bytes)?;
        Ok(at)
    }
}

/// Read the operator inbox for an authorized pairing or acknowledge one retained alert.
pub async fn run_session_policy_alerts(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    explicit_server: bool,
    acknowledge: Option<&str>,
    json_out: bool,
) -> Result<String, CliError> {
    if acknowledge.is_some_and(|id| !valid_stop_id(id)) {
        return Err(CliError::usage("Use an exact retained stop ID.".into()));
    }
    let (api, observer, pairing) =
        policy_source(cfg, state, selected_role, peer, explicit_server).await?;
    let observer = Observer::for_pairing(cfg, &api, &observer.id, &pairing);
    let receipts_path = observer.path.join("operator-receipts");
    if let Some(id) = acknowledge {
        let ledger = Ledger::read(MailboxRecord::read_current(&observer.path)?)?;
        if !ledger.stops.contains_key(id) {
            return Err(CliError::usage(
                "That stop is absent from the authorized pairing's record.".into(),
            ));
        }
        let at = Receipts::acknowledge(&receipts_path, id)?;
        return crate::or_json(
            &json!({"harness":"codex","stop_id":id,"acknowledged_at_ms":at}),
            json_out,
        );
    }

    let receipts = Receipts::read(MailboxRecord::read_current(&receipts_path)?)?;
    let ledger = Ledger::read(MailboxRecord::read_current(&observer.path)?)?;
    if receipts.0.keys().any(|id| !ledger.stops.contains_key(id)) {
        return Err(CliError::state(
            "A policy alert receipt has no retained stop.".into(),
        ));
    }
    let mut pending: Vec<_> = ledger
        .stops
        .iter()
        .filter_map(|(id, stop)| (!receipts.0.contains_key(id)).then_some(stop))
        .collect();
    pending.sort_by_key(|notice| notice.first_observed_at_ms);
    crate::or_json(
        &json!({
            "harness": "codex",
            "retained": ledger.stops.len(),
            "acknowledged": receipts.0.len(),
            "pending": pending,
        }),
        json_out,
    )
}
