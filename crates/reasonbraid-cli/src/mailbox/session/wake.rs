//! Request a fixed mailbox turn on a verified Codex session.

use super::{
    connect_codex, connect_codex_with, read_thread, request, CodexStatus, Pairing, Socket,
    TurnFailure, TurnMetadata, TurnPage, Unavailable, PROBE_TIMEOUT,
};
use reasonbraid_core::UtcTimestamp;
use serde::{de::IgnoredAny, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, future::Future};

const INBOX_CHECK: &str = "Check the ReasonBraid mailbox for newly arrived coordination messages and summarize what needs attention.";

pub(in crate::mailbox) struct PreparedWake {
    socket: Socket,
    previous_turn: Option<RetryProof>,
}

pub(in crate::mailbox) enum Submission {
    Held,
    Submitted,
    Unconfirmed,
}

pub(in crate::mailbox) enum ReceiptOutcome {
    Unfinished,
    Terminal(TerminalTurn),
    QuotaHeld,
    QuotaObserved(Option<QuotaDenial>),
    Retry(RetryProof),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(in crate::mailbox) struct TerminalTurn {
    pub id: String,
    pub status: TerminalStatus,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::mailbox) enum TerminalStatus {
    Completed,
    Failed,
    Interrupted,
}

#[derive(Clone)]
pub(in crate::mailbox) enum RetryProof {
    Completion(String),
    Quota {
        turn_id: String,
        account_digest: String,
    },
}

impl RetryProof {
    fn matches(&self, turn: &TurnMetadata) -> bool {
        match self {
            Self::Completion(id) => &turn.id == id && completed(turn),
            Self::Quota { turn_id, .. } => {
                &turn.id == turn_id && turn.status == "failed" && usage_limit(turn.error.as_ref())
            }
        }
    }
}

#[derive(Deserialize)]
struct QueuePage {
    data: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Enqueued {
    queued_submission: QueueReceipt,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueueReceipt {
    client_user_message_id: String,
}

#[derive(Deserialize)]
struct WakeHistory {
    data: Vec<WakeTurn>,
}

#[derive(Deserialize)]
struct WakeTurn {
    id: String,
    status: String,
    error: Option<TurnFailure>,
    items: Vec<WakeItem>,
}

#[derive(Deserialize)]
struct WakeItem {
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "clientId")]
    client_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedItems {
    data: Vec<SavedItem>,
    next_cursor: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedItem {
    turn_id: String,
    item: WakeItem,
}

#[derive(Deserialize, Serialize)]
pub(in crate::mailbox) struct QuotaDenial {
    account_digest: String,
    window_reset_at: Option<i64>,
}

impl QuotaDenial {
    pub(in crate::mailbox) fn same_account(&self, other: &Self) -> bool {
        self.account_digest == other.account_digest
    }

    pub(in crate::mailbox) fn window_reset(&self) -> Option<UtcTimestamp> {
        self.window_reset_at
            .and_then(|seconds| UtcTimestamp::from_unix_parts(seconds, 0))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccountRateLimits {
    account_id: Option<String>,
    ordinary_usage_allowed: Option<bool>,
    rate_limits: LimitBucket,
    rate_limits_by_limit_id: Option<BTreeMap<String, LimitBucket>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LimitBucket {
    limit_id: Option<String>,
    rate_limit_reached_type: Option<String>,
    primary: Option<LimitWindow>,
    secondary: Option<LimitWindow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LimitWindow {
    used_percent: i32,
    resets_at: Option<i64>,
}

impl AccountRateLimits {
    fn denial(&self) -> Option<QuotaDenial> {
        let account_digest = self.account_digest()?;
        (self.ordinary_usage_allowed == Some(false)).then(|| QuotaDenial {
            account_digest,
            window_reset_at: self.window_reset_at(),
        })
    }

    fn allows(&self, expected: &str) -> bool {
        self.ordinary_usage_allowed == Some(true)
            && self.account_digest().as_deref() == Some(expected)
    }

    fn account_digest(&self) -> Option<String> {
        let account_id = self.account_id.as_deref().filter(|id| !id.is_empty())?;
        Some(format!("{:x}", Sha256::digest(account_id.as_bytes())))
    }

    fn window_reset_at(&self) -> Option<i64> {
        let key = self.rate_limits.limit_id.as_deref()?;
        let buckets = self.rate_limits_by_limit_id.as_ref()?;
        let bucket = buckets.get(key)?;
        if buckets.len() != 1
            || bucket.limit_id.as_deref() != Some(key)
            || bucket.rate_limit_reached_type.as_deref() != Some("rate_limit_reached")
        {
            return None;
        }
        let mut reset = None;
        for window in [bucket.primary.as_ref(), bucket.secondary.as_ref()]
            .into_iter()
            .flatten()
            .filter(|window| window.used_percent >= 100)
        {
            let next = window.resets_at.filter(|at| *at > 0)?;
            reset = Some(reset.map_or(next, |previous: i64| previous.max(next)));
        }
        reset
    }
}

async fn bounded<T>(
    operation: impl Future<Output = Result<T, Unavailable>>,
) -> Result<T, Unavailable> {
    tokio::time::timeout(PROBE_TIMEOUT, operation)
        .await
        .unwrap_or(Err(Unavailable::Timeout))
}

async fn turns(
    socket: &mut Socket,
    pairing: &Pairing,
    id: u32,
    limit: u8,
) -> Result<Vec<TurnMetadata>, Unavailable> {
    let page: TurnPage = request(
        socket,
        id,
        "thread/turns/list",
        json!({"threadId": pairing.thread_id, "itemsView": "notLoaded", "limit": limit}),
    )
    .await?;
    if page.data.len() > usize::from(limit)
        || page
            .data
            .iter()
            .any(|turn| turn.id.is_empty() || !turn.items.is_empty())
    {
        return Err(Unavailable::Protocol);
    }
    Ok(page.data)
}

fn completed(turn: &TurnMetadata) -> bool {
    turn.status == "completed" && turn.error.is_none()
}

fn usage_limit(error: Option<&TurnFailure>) -> bool {
    error
        .and_then(|error| error.codex_error_info.as_ref())
        .and_then(Value::as_str)
        == Some("usageLimitExceeded")
}

fn can_enqueue(status: &CodexStatus, proof: Option<&RetryProof>) -> bool {
    matches!(status, CodexStatus::Idle)
        || matches!(
            (status, proof),
            (CodexStatus::SystemError, Some(RetryProof::Quota { .. }))
        )
}

async fn queue_is_empty(
    socket: &mut Socket,
    pairing: &Pairing,
    id: u32,
) -> Result<bool, Unavailable> {
    let page: QueuePage = request(
        socket,
        id,
        "thread/queue/list",
        json!({"threadId": pairing.thread_id, "limit": 1}),
    )
    .await?;
    Ok(page.data.is_empty())
}

pub(in crate::mailbox) async fn prepare(
    pairing: &Pairing,
    retry: Option<&RetryProof>,
) -> Result<Option<PreparedWake>, Unavailable> {
    bounded(async {
        let mut socket = connect_codex_with(pairing, true).await?;
        let state = read_thread(&mut socket, pairing, 2).await?.status()?;
        let is_saved = matches!(state, CodexStatus::NotLoaded);
        if !is_saved && !can_enqueue(&state, retry) {
            return Ok(None);
        }
        let latest = turns(&mut socket, pairing, 3, 1).await?;
        let previous_turn = match (latest.into_iter().next(), retry) {
            (Some(turn), Some(proof)) if proof.matches(&turn) => Some(proof.clone()),
            (Some(turn), None) if completed(&turn) => Some(RetryProof::Completion(turn.id)),
            (None, None) if !is_saved => None,
            _ => return Ok(None),
        };
        if !queue_is_empty(&mut socket, pairing, 4).await? {
            return Ok(None);
        }
        Ok(Some(PreparedWake {
            socket,
            previous_turn,
        }))
    })
    .await
}

impl PreparedWake {
    /// Once the enqueue request may have reached Codex, preserve uncertainty.
    pub(in crate::mailbox) async fn enqueue(
        mut self,
        pairing: &Pairing,
        expires_at: UtcTimestamp,
        client_id: &str,
    ) -> Result<Submission, Unavailable> {
        if !bounded(self.recheck(pairing, expires_at)).await? || UtcTimestamp::now() >= expires_at {
            return Ok(Submission::Held);
        }
        // A direct turn/start can steer an active turn if idleness changes here.
        let enqueued = bounded(request::<Enqueued>(
            &mut self.socket,
            11,
            "thread/queue/add",
            json!({
                "threadId": pairing.thread_id,
                "input": [{"type": "text", "text": format!(
                    "{INBOX_CHECK}\nWake receipt {client_id}. Read the inbox for this arrival."
                )}],
                "clientUserMessageId": client_id,
            }),
        ))
        .await;
        match enqueued {
            Ok(reply) if reply.queued_submission.client_user_message_id == client_id => {
                Ok(Submission::Submitted)
            }
            _ => Ok(Submission::Unconfirmed),
        }
    }

    async fn recheck(
        &mut self,
        pairing: &Pairing,
        expires_at: UtcTimestamp,
    ) -> Result<bool, Unavailable> {
        match read_thread(&mut self.socket, pairing, 5).await?.status()? {
            CodexStatus::NotLoaded if self.previous_turn.is_some() => {
                let latest = turns(&mut self.socket, pairing, 6, 1).await?;
                if !self.matches_previous(&latest) || UtcTimestamp::now() >= expires_at {
                    return Ok(false);
                }
                let _: Value = request(
                    &mut self.socket,
                    7,
                    "thread/resume",
                    json!({"threadId": pairing.thread_id, "excludeTurns": true}),
                )
                .await?;
            }
            status if can_enqueue(&status, self.previous_turn.as_ref()) => (),
            _ => return Ok(false),
        }
        let status = read_thread(&mut self.socket, pairing, 8).await?.status()?;
        if !can_enqueue(&status, self.previous_turn.as_ref()) {
            return Ok(false);
        }
        let latest = turns(&mut self.socket, pairing, 9, 1).await?;
        if !self.matches_previous(&latest) {
            return Ok(false);
        }
        if let Some(RetryProof::Quota { account_digest, .. }) = &self.previous_turn {
            if !read_account_limits(&mut self.socket, 12)
                .await?
                .is_some_and(|limits| limits.allows(account_digest))
            {
                return Ok(false);
            }
        }
        queue_is_empty(&mut self.socket, pairing, 10).await
    }

    fn matches_previous(&self, latest: &[TurnMetadata]) -> bool {
        match (self.previous_turn.as_ref(), latest.first()) {
            (None, None) => true,
            (Some(proof), Some(turn)) => proof.matches(turn),
            _ => false,
        }
    }
}

pub(in crate::mailbox) async fn receipt_outcome(
    pairing: &Pairing,
    client_id: &str,
    allow_retry: bool,
    observe_quota: bool,
    previous_denial: Option<&QuotaDenial>,
) -> Result<ReceiptOutcome, Unavailable> {
    bounded(async {
        let mut socket = connect_codex(pairing).await?;
        read_thread(&mut socket, pairing, 2).await?;
        const LIMIT: usize = 20;
        let latest: WakeHistory = request(
            &mut socket,
            3,
            "thread/turns/list",
            json!({"threadId": pairing.thread_id, "itemsView": "summary",
                   "sortDirection": "desc", "limit": LIMIT}),
        )
        .await?;
        if latest.data.len() > LIMIT {
            return Err(Unavailable::Protocol);
        }
        let mut matching = latest.data.iter().flat_map(|turn| {
            turn.items
                .iter()
                .filter(|item| {
                    item.kind == "userMessage" && item.client_id.as_deref() == Some(client_id)
                })
                .map(move |_| turn)
        });
        let Some(turn) = matching.next() else {
            return Ok(ReceiptOutcome::Unfinished);
        };
        if matching.next().is_some() {
            return Err(Unavailable::Protocol);
        }
        let status = match turn.status.as_str() {
            "failed" if usage_limit(turn.error.as_ref()) && turn.items.len() == 1 => {
                let later = latest.data.first().filter(|later| {
                    later.id != turn.id
                        && !later.id.is_empty()
                        && later.status == "completed"
                        && later.error.is_none()
                        && later.items.iter().any(|item| item.kind == "agentMessage")
                });
                if let Some(later) = later.filter(|_| allow_retry && !turn.id.is_empty()) {
                    if only_saved_input(&mut socket, pairing, &turn.id, client_id).await? {
                        return Ok(ReceiptOutcome::Retry(RetryProof::Completion(
                            later.id.clone(),
                        )));
                    }
                } else if observe_quota {
                    let limits = read_account_limits(&mut socket, 4).await?;
                    if let Some((denial, limits)) = previous_denial.zip(limits.as_ref()) {
                        if !turn.id.is_empty()
                            && latest
                                .data
                                .first()
                                .is_some_and(|newest| std::ptr::eq(newest, turn))
                            && limits.allows(&denial.account_digest)
                            && only_saved_input(&mut socket, pairing, &turn.id, client_id).await?
                        {
                            return Ok(ReceiptOutcome::Retry(RetryProof::Quota {
                                turn_id: turn.id.clone(),
                                account_digest: denial.account_digest.clone(),
                            }));
                        }
                    }
                    return Ok(ReceiptOutcome::QuotaObserved(
                        limits.and_then(|sample| sample.denial()),
                    ));
                }
                return Ok(ReceiptOutcome::QuotaHeld);
            }
            "completed" if turn.error.is_none() => TerminalStatus::Completed,
            "failed" => TerminalStatus::Failed,
            "interrupted" => TerminalStatus::Interrupted,
            _ => return Ok(ReceiptOutcome::Unfinished),
        };
        if turn.id.is_empty() {
            return Err(Unavailable::Protocol);
        }
        Ok(ReceiptOutcome::Terminal(TerminalTurn {
            id: turn.id.clone(),
            status,
        }))
    })
    .await
}

async fn read_account_limits(
    socket: &mut Socket,
    id: u32,
) -> Result<Option<AccountRateLimits>, Unavailable> {
    match request(socket, id, "account/rateLimits/read", Value::Null).await {
        Ok(limits) => Ok(Some(limits)),
        Err(Unavailable::Protocol) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn only_saved_input(
    socket: &mut Socket,
    pairing: &Pairing,
    turn_id: &str,
    client_id: &str,
) -> Result<bool, Unavailable> {
    let items = request::<SavedItems>(
        socket,
        5,
        "thread/items/list",
        json!({"threadId": pairing.thread_id, "turnId": turn_id, "limit": 2}),
    )
    .await;
    match items {
        Ok(page) => Ok(page.next_cursor.is_null()
            && matches!(page.data.as_slice(), [entry] if entry.turn_id == turn_id
                && entry.item.kind == "userMessage" && entry.item.client_id.as_deref() == Some(client_id))),
        Err(Unavailable::Protocol) => Ok(false),
        Err(error) => Err(error),
    }
}
