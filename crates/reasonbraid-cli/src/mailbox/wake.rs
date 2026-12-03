//! Candidate discovery for opted-in mailbox wake.

use super::{read_mailbox_page, resolve_mailbox_recipient, role_mailbox};
use crate::{CliError, Config, StateFile};
use chrono::{DateTime, Utc};
use reasonbraid_core::MailboxMessageRef;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;

pub struct WakeCandidateQuery<'a> {
    pub senders: &'a [String],
    pub kinds: &'a [String],
    pub since: DateTime<Utc>,
    pub limit: u16,
    pub after: Option<&'a str>,
}

#[derive(Deserialize)]
struct PendingPage {
    messages: Vec<PendingMessage>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct PendingMessage {
    message_id: MailboxMessageRef,
    sender_id: String,
    kind: String,
    created_at: DateTime<Utc>,
}

/// Project the queued message IDs matching one explicit candidate filter.
pub async fn run_wake_candidates(
    cfg: &Config,
    state: &StateFile,
    selected_role: Option<&str>,
    query: WakeCandidateQuery<'_>,
    explicit_server: bool,
) -> Result<String, CliError> {
    let (api, role) = role_mailbox(cfg, state, selected_role, explicit_server)?;
    let mut senders = HashSet::with_capacity(query.senders.len());
    for sender in query.senders {
        let sender = resolve_mailbox_recipient(&api, &role, sender).await?;
        senders.insert(sender.to_string());
    }

    let page = read_mailbox_page(&api, "/v1/messages", &role.id, query.limit, query.after).await?;
    let page: PendingPage = serde_json::from_value(page)
        .map_err(|_| CliError::Malformed("invalid mailbox candidate page".into()))?;
    let message_ids: Vec<_> = page
        .messages
        .into_iter()
        .filter(|message| {
            message.created_at > query.since
                && senders.contains(&message.sender_id)
                && query.kinds.contains(&message.kind)
        })
        .map(|message| message.message_id)
        .collect();
    Ok(json!({"message_ids": message_ids, "next": page.next}).to_string())
}
