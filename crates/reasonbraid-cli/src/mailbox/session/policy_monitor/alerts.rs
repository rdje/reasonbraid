//! Expose retained reports and exact operator receipts without contacting Codex.

use super::{policy_source, valid_stop_id, Ledger, MailboxRecord, Observer, RetainedStop};
use crate::{
    mailbox::{
        message_body,
        policy_review::{review_links, ReviewCaseLink},
        post_message, OutgoingMessage,
    },
    ApiClient, CliError, Config, PrincipalRef, StateFile,
};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};

pub enum PolicyAlertAction<'a> {
    List {
        project: Option<&'a str>,
    },
    Acknowledge(&'a str),
    Deliver {
        stop: &'a str,
        operator: AgentRoleId,
        project: Option<&'a str>,
    },
}

#[derive(Serialize)]
struct PendingAlert<'a> {
    #[serde(flatten)]
    notice: &'a RetainedStop,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_case: Option<&'a ReviewCaseLink>,
}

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

async fn deliver(
    observer: &Observer,
    api: &ApiClient,
    role: &PrincipalRef,
    affected: AgentRoleId,
    operator: AgentRoleId,
    stop_id: &str,
) -> Result<MailboxMessageRef, CliError> {
    let operator_id = operator.to_string();
    if operator == affected || operator_id == role.id {
        return Err(CliError::usage(
            "Choose a separate operator mailbox for the alert.".into(),
        ));
    }
    let digest = delivery_digest(role, operator, stop_id);
    let path = observer.path.join("operator-deliveries").join(&digest);
    if let Some(bytes) = MailboxRecord::read_current(&path)? {
        return serde_json::from_slice(&bytes)
            .map_err(|_| CliError::state("Invalid policy alert delivery receipt.".into()));
    }

    let key = format!("policy-stop-v1-{digest}");
    let body = message_body(Some(&format!(
        "ReasonBraid observed a Codex policy interruption for role {affected}. \
         Retained stop {stop_id}. Review the retained alert before taking further action."
    )))?;
    let (receipt, _) = post_message(
        api,
        role,
        &OutgoingMessage {
            recipient_role: &operator_id,
            kind: "other",
            body: &body,
            reply_to: None,
            idempotency_key: &key,
        },
    )
    .await?;
    let message_id = receipt["message_id"]
        .as_str()
        .and_then(|id| MailboxMessageRef::new(id).ok())
        .ok_or_else(|| CliError::Malformed("Invalid policy alert delivery receipt.".into()))?;
    let record = MailboxRecord::open_with_observers(&path)?;
    let bytes = serde_json::to_vec(&message_id).map_err(|_| {
        CliError::state("Could not encode the policy alert delivery receipt.".into())
    })?;
    if let Some(previous) = record.load()? {
        if previous != bytes {
            return Err(CliError::state(
                "The policy alert delivery receipt changed.".into(),
            ));
        }
    } else {
        record.publish(&bytes)?;
    }
    Ok(message_id)
}

fn delivery_digest(role: &PrincipalRef, operator: AgentRoleId, stop_id: &str) -> String {
    let source = json!([role.id, operator, stop_id]);
    format!("{:x}", Sha256::digest(source.to_string()))
}

impl Observer {
    pub(in crate::mailbox) async fn deliver_pending(
        &self,
        api: &ApiClient,
        role: &PrincipalRef,
        affected: AgentRoleId,
        operator: AgentRoleId,
        admitted: impl FnOnce() -> Result<bool, CliError>,
    ) -> Result<bool, CliError> {
        let receipts = Receipts::read(MailboxRecord::read_current(
            &self.path.join("operator-receipts"),
        )?)?;
        let ledger = Ledger::read(MailboxRecord::read_current(&self.path)?)?;
        let mut oldest: Option<&RetainedStop> = None;
        let deliveries = self.path.join("operator-deliveries");
        for (id, stop) in &ledger.stops {
            if receipts.0.contains_key(id)
                || oldest
                    .is_some_and(|prior| prior.first_observed_at_ms <= stop.first_observed_at_ms)
            {
                continue;
            }
            let path = deliveries.join(delivery_digest(role, operator, id));
            if let Some(bytes) = MailboxRecord::read_current(&path)? {
                serde_json::from_slice::<MailboxMessageRef>(&bytes).map_err(|_| {
                    CliError::state("Invalid policy alert delivery receipt.".into())
                })?;
            } else {
                oldest = Some(stop);
            }
        }
        let Some(notice) = oldest else {
            return Ok(false);
        };
        if !admitted()? {
            return Err(CliError::state(
                "The authorized policy alert route changed.".into(),
            ));
        }
        deliver(self, api, role, affected, operator, &notice.stop.stop_id).await?;
        Ok(true)
    }
}

/// Read, acknowledge or deliver a retained alert from the authorized pairing.
pub async fn run_session_policy_alerts(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    peer: &str,
    explicit_server: bool,
    action: PolicyAlertAction<'_>,
    json_out: bool,
) -> Result<String, CliError> {
    let (stop, project) = match action {
        PolicyAlertAction::List { project } => (None, project),
        PolicyAlertAction::Acknowledge(id) => (Some(id), None),
        PolicyAlertAction::Deliver { stop, project, .. } => (Some(stop), project),
    };
    if stop.is_some_and(|id| !valid_stop_id(id)) {
        return Err(CliError::usage("Use an exact retained stop ID.".into()));
    }
    let (api, role, pairing) =
        policy_source(cfg, state, selected_role, peer, explicit_server).await?;
    let observer = Observer::for_pairing(cfg, &api, &role.id, &pairing);
    let cases = project
        .map(|project| review_links(cfg, &api, &role, &pairing, project))
        .transpose()?
        .unwrap_or_default();
    let receipts_path = observer.path.join("operator-receipts");
    if let Some(id) = stop {
        let ledger = Ledger::read(MailboxRecord::read_current(&observer.path)?)?;
        if !ledger.stops.contains_key(id) {
            return Err(CliError::usage(
                "That stop is absent from the authorized pairing's record.".into(),
            ));
        }
        if let PolicyAlertAction::Deliver { operator, .. } = action {
            let message_id = deliver(&observer, &api, &role, pairing.role_id, operator, id).await?;
            let mut receipt = json!({"harness":"codex","stop_id":id,"message_id":message_id});
            if let Some(case) = cases.get(id) {
                receipt["review_case"] = json!(case);
            }
            return crate::or_json(&receipt, json_out);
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
        .filter(|(id, _)| !receipts.0.contains_key(*id))
        .map(|(id, notice)| PendingAlert {
            notice,
            review_case: cases.get(id),
        })
        .collect();
    pending.sort_by_key(|alert| alert.notice.first_observed_at_ms);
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
