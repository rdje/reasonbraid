//! Candidate discovery for opted-in mailbox wake.

use super::{mailbox_read_error, resolve_mailbox_recipient, role_mailbox};
use crate::{ApiClient, CliError, Config, StateFile};
use reasonbraid_core::{MailboxMessageRef, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum WakeGrantHold {
    Paused,
    Expired,
    NotYetActive,
    GrantUnavailable,
    CompetingGrant,
    BindingUnavailable,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl WakeGrantHold {
    pub(super) fn for_window(
        paused: bool,
        since: UtcTimestamp,
        expires_at: UtcTimestamp,
        now: UtcTimestamp,
    ) -> Option<Self> {
        if paused {
            Some(Self::Paused)
        } else if now >= expires_at {
            Some(Self::Expired)
        } else if now < since {
            Some(Self::NotYetActive)
        } else {
            None
        }
    }
}

pub struct WakeCandidateQuery<'a> {
    pub senders: &'a [String],
    pub kinds: &'a [String],
    pub since: UtcTimestamp,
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
    created_at: UtcTimestamp,
}

#[derive(Serialize)]
pub(super) struct CandidatePage {
    pub message_ids: Vec<MailboxMessageRef>,
    pub next: Option<String>,
}

pub(super) async fn candidate_page(
    api: &ApiClient,
    role: &str,
    senders: &HashSet<String>,
    kinds: &[String],
    since: UtcTimestamp,
    limit: u16,
    after: Option<&str>,
) -> Result<CandidatePage, CliError> {
    let page = api.mailbox_page("/v1/messages", role, limit, after).await?;
    let page: PendingPage = serde_json::from_value(page)
        .map_err(|_| CliError::Malformed("invalid mailbox candidate page".into()))?;
    let message_ids = page
        .messages
        .into_iter()
        .filter(|message| {
            message.created_at > since
                && senders.contains(&message.sender_id)
                && kinds.contains(&message.kind)
        })
        .map(|message| message.message_id)
        .collect();
    Ok(CandidatePage {
        message_ids,
        next: page.next,
    })
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) async fn first_unsettled_candidate(
    api: &ApiClient,
    role: &str,
    senders: &HashSet<String>,
    kinds: &[String],
    since: UtcTimestamp,
    settled: &super::wake_receipt::SettledReceipts,
) -> Result<Option<MailboxMessageRef>, CliError> {
    let mut seen = HashSet::new();
    let mut after = None;
    loop {
        let page = candidate_page(api, role, senders, kinds, since, 200, after.as_deref()).await?;
        for message in page.message_ids {
            if !settled.contains(&message)? {
                return Ok(Some(message));
            }
        }
        let Some(next) = page.next else {
            return Ok(None);
        };
        if !seen.insert(next.clone()) {
            return Err(CliError::Malformed(
                "Repeated mailbox wake candidate cursor.".into(),
            ));
        }
        after = Some(next);
    }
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

    let page = candidate_page(
        &api,
        &role.id,
        &senders,
        query.kinds,
        query.since,
        query.limit,
        query.after,
    )
    .await
    .map_err(|error| mailbox_read_error(&api, error))?;
    Ok(json!(page).to_string())
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn wake_grant_hold_matches_the_inclusive_start_and_exclusive_expiry() {
        let before = UtcTimestamp::now();
        let since = before.checked_add_millis(1).unwrap();
        let expires_at = since.checked_add_millis(2).unwrap();
        let reason = |paused, now| WakeGrantHold::for_window(paused, since, expires_at, now);
        assert_eq!(reason(false, before), Some(WakeGrantHold::NotYetActive));
        assert_eq!(reason(false, since), None);
        assert_eq!(reason(false, since.checked_add_millis(1).unwrap()), None);
        assert_eq!(reason(false, expires_at), Some(WakeGrantHold::Expired));
        assert_eq!(reason(true, expires_at), Some(WakeGrantHold::Paused));
    }
}
