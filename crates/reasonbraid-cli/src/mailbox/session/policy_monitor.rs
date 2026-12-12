//! Retain typed Codex interruptions from an independently running observer.

use super::{policy_source, read_policy_stops, verify_pairing, PolicyStop, PROBE_TIMEOUT};
use crate::{state_store::MailboxRecord, CliError, Config, StateFile};
use reasonbraid_core::UtcTimestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{btree_map::Entry, BTreeMap},
    io::{self, Write},
    path::Path,
    time::Duration,
};
use tokio::time::{self, MissedTickBehavior};

const POLL_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RetainedStop {
    stop: PolicyStop,
    first_observed_at_ms: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    version: u8,
    #[serde(deserialize_with = "crate::state_store::unique_map")]
    stops: BTreeMap<String, RetainedStop>,
}

impl Ledger {
    fn read(bytes: Option<Vec<u8>>) -> Result<Self, CliError> {
        let Some(bytes) = bytes else {
            return Ok(Self {
                version: 1,
                stops: BTreeMap::new(),
            });
        };
        let invalid = || CliError::state("Invalid retained policy-stop observations.".into());
        let ledger: Self = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if ledger.version != 1
            || ledger.stops.iter().any(|(id, entry)| {
                id != &entry.stop.stop_id
                    || id.len() != 64
                    || !id
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            })
        {
            return Err(invalid());
        }
        Ok(ledger)
    }

    fn retained_count(path: &Path) -> Result<usize, CliError> {
        Ok(Self::read(MailboxRecord::read_current(path)?)?.stops.len())
    }
}

fn retain(
    path: &Path,
    stops: Vec<PolicyStop>,
    observed_at: i64,
) -> Result<(usize, Vec<RetainedStop>), CliError> {
    if stops.is_empty() {
        return Ok((Ledger::retained_count(path)?, Vec::new()));
    }
    let record = MailboxRecord::open_with_observers(path)?;
    let mut ledger = Ledger::read(record.load()?)?;
    let mut new = Vec::new();
    for stop in stops {
        if let Entry::Vacant(slot) = ledger.stops.entry(stop.stop_id.clone()) {
            let observation = RetainedStop {
                stop,
                first_observed_at_ms: observed_at,
            };
            slot.insert(observation.clone());
            new.push(observation);
        }
    }
    if !new.is_empty() {
        let bytes = serde_json::to_vec(&ledger)
            .map_err(|_| CliError::state("Could not encode retained policy stops.".into()))?;
        record.publish(&bytes)?;
    }
    Ok((ledger.stops.len(), new))
}

fn write_status(value: &Value) -> Result<(), CliError> {
    let mut output = io::stdout().lock();
    writeln!(output, "{value}")
        .and_then(|_| output.flush())
        .map_err(|_| CliError::state("Could not write policy observer status.".into()))
}

/// Poll and retain typed stops without starting or resuming a Codex turn.
pub async fn run_session_policy_monitor(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, observer, pairing) =
        policy_source(cfg, state, selected_role, peer, explicit_server).await?;
    let identity = json!([api.base, observer.id, pairing.role_id, pairing.thread_id]);
    let scope = format!("{:x}", Sha256::digest(identity.to_string()));
    let path = cfg.state_dir.join("policy-stop-observations").join(scope);
    let mut interval = time::interval(POLL_INTERVAL);
    interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut previous_state = None;
    loop {
        interval.tick().await;
        let authorized = time::timeout(
            PROBE_TIMEOUT,
            verify_pairing(&api, &observer, peer, &pairing),
        )
        .await;
        let page = if matches!(authorized, Ok(Ok(()))) {
            read_policy_stops(&api, &pairing).await.ok()
        } else {
            None
        };
        let observed_at = UtcTimestamp::now().unix_millis();
        let (state, retained, new) = match page {
            Some((_, stops)) => {
                let (retained, new) = retain(&path, stops, observed_at)?;
                ("observed", retained, new)
            }
            None => ("unavailable", Ledger::retained_count(&path)?, Vec::new()),
        };
        if previous_state != Some(state) || !new.is_empty() {
            write_status(&json!({
                "harness": "codex",
                "state": state,
                "observed_at_ms": observed_at,
                "retained": retained,
                "new": new,
            }))?;
        }
        previous_state = Some(state);
    }
}
