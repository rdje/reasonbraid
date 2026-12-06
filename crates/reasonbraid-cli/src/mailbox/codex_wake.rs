//! Admit one mailbox-triggered Codex turn and retain its dispatch outcome.

use super::{
    listener_path, role_mailbox,
    session::{read_input, wake, Pairing},
    wake::candidate_page,
};
use crate::{state_store::MailboxRecord, ApiClient, CliError, Config, StateFile};
use reasonbraid_core::{AgentRoleId, MailboxMessageRef, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    pairing: Pairing,
    senders: Vec<AgentRoleId>,
    kinds: Vec<String>,
    since: UtcTimestamp,
    expires_at: UtcTimestamp,
    #[serde(default)]
    paused: bool,
}

impl Grant {
    fn read() -> Result<Self, CliError> {
        let invalid = || {
            CliError::usage(
                "Supply an authorized Codex mailbox wake grant as JSON on standard input.".into(),
            )
        };
        let grant: Self = read_input(invalid)?;
        if !grant.pairing.is_valid()
            || grant.senders.is_empty()
            || grant.kinds.is_empty()
            || grant.since >= grant.expires_at
            || grant.kinds.iter().any(|kind| {
                !matches!(
                    kind.as_str(),
                    "question" | "bug_report" | "feature_request" | "reply" | "other"
                )
            })
        {
            return Err(invalid());
        }
        Ok(grant)
    }

    fn active(&self) -> bool {
        let now = UtcTimestamp::now();
        !self.paused && self.since <= now && now < self.expires_at
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    pending: Option<Wake>,
    settled: Vec<MailboxMessageRef>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Wake {
    message_id: MailboxMessageRef,
    client_id: String,
    submitted: bool,
}

impl Ledger {
    fn load(record: &MailboxRecord) -> Result<Self, CliError> {
        record
            .load()?
            .map(|bytes| {
                serde_json::from_slice(&bytes)
                    .map_err(|_| CliError::state("Invalid Codex wake receipt ledger.".into()))
            })
            .transpose()
            .map(Option::unwrap_or_default)
    }

    fn save(&self, record: &MailboxRecord) -> Result<(), CliError> {
        let bytes = serde_json::to_vec(self).map_err(|_| {
            CliError::state("Could not encode the Codex wake receipt ledger.".into())
        })?;
        record.publish(&bytes)
    }
}

async fn candidate(
    api: &ApiClient,
    role: &str,
    grant: &Grant,
    ledger: &Ledger,
) -> Result<Option<MailboxMessageRef>, CliError> {
    let senders = grant.senders.iter().map(ToString::to_string).collect();
    let mut after = None;
    let mut seen = HashSet::new();
    while grant.active() {
        let page = candidate_page(
            api,
            role,
            &senders,
            &grant.kinds,
            grant.since,
            200,
            after.as_deref(),
        )
        .await?;
        if let Some(message) = page
            .message_ids
            .into_iter()
            .find(|id| !ledger.settled.contains(id))
        {
            return Ok(Some(message));
        }
        let Some(next) = page.next else { break };
        if !seen.insert(next.clone()) {
            return Err(CliError::Malformed("Repeated mailbox wake cursor.".into()));
        }
        after = Some(next);
    }
    Ok(None)
}

fn status(label: &str) -> String {
    json!({"status": label}).to_string()
}

pub async fn run_codex_wake(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let grant = Grant::read()?;
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    if role.id != grant.pairing.role_id.to_string() {
        return Err(CliError::usage(
            "The saved mailbox role differs from the authorized Codex pairing.".into(),
        ));
    }
    if !grant.active() {
        return Ok(status("inactive_grant"));
    }
    let scope = format!(
        "{:x}",
        Sha256::digest(json!(["codex", grant.pairing.thread_id]).to_string())
    );
    let path = listener_path(cfg, &api, &role)
        .join("wake-receipts")
        .join(scope);
    let record = MailboxRecord::open(&path)?;
    let mut ledger = Ledger::load(&record)?;
    if let Some(pending) = ledger.pending.take() {
        if !wake::confirmed(&grant.pairing, &pending.client_id).await? {
            return Ok(status(if pending.submitted {
                "pending"
            } else {
                "unconfirmed"
            }));
        }
        ledger.settled.push(pending.message_id);
        ledger.save(&record)?;
    }

    let message_id = candidate(&api, &role.id, &grant, &ledger).await?;
    if !grant.active() {
        return Ok(status("inactive_grant"));
    }
    let Some(message_id) = message_id else {
        return Ok(status("waiting_for_mail"));
    };
    let Some(prepared) = wake::prepare(&grant.pairing).await? else {
        return Ok(status("thread_held"));
    };
    if !grant.active() {
        return Ok(status("inactive_grant"));
    }

    // Keep the correlation ID on disk before asking Codex to enqueue the input.
    let client_id = Uuid::now_v7().to_string();
    ledger.pending = Some(Wake {
        message_id,
        client_id: client_id.clone(),
        submitted: false,
    });
    ledger.save(&record)?;
    match prepared
        .enqueue(&grant.pairing, grant.expires_at, &client_id)
        .await
    {
        Ok(wake::Submission::Submitted) => {
            ledger.pending.as_mut().expect("the saved wake").submitted = true;
            ledger.save(&record)?;
            Ok(status("submitted"))
        }
        Ok(wake::Submission::Held) => {
            ledger.pending = None;
            ledger.save(&record)?;
            Ok(status("thread_held"))
        }
        Ok(wake::Submission::Unconfirmed) => Ok(status("unconfirmed")),
        Err(error) => {
            ledger.pending = None;
            ledger.save(&record)?;
            Err(error)
        }
    }
}
