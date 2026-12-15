//! The per-ROLE mailbox (`PARTICIPATION.2.2`, REASONBRAID-DOC-0255,
//! `docs/decisions/2026-10-02_addressed-delivery-is-a-role-mailbox.md`): a
//! principal leaves a question, a bug report or any demand for a named role of
//! its own tenant, written whether or not that role is online, kept until the
//! role acknowledges it or it expires.
//!
//! This module holds validation, storage and shared in-transaction send/ACK
//! primitives. `POST /v1/messages` (`api.rs`) authenticates the presented caller,
//! retains its tenant guard and owns commit, refusal and conflict rollback.
//! A future completion caller can compose the same primitives on its retained
//! transaction; their provisional results supply no original completion proof.
//!
//! ⛔ Security class 1 (REASONBRAID-DOC-0162): a send writes into another
//! principal's pending items. A recipient is a role of the SENDER's tenant,
//! checked here and held by the table's key into `agent_roles (role_id,
//! tenant_id)`; a role of another tenant is refused with the answer a role that
//! does not exist gets, so a refusal reveals no other tenant's roles.

use std::borrow::Cow;

use reasonbraid_core::UtcTimestamp;
use serde::Serialize;
use sqlx::{postgres::PgRow, FromRow, PgConnection, Postgres, Row, Transaction};

pub(crate) mod send;
pub(crate) use send::{SendError, SendOutcome, SendRefusal};

/// Every kind a message can carry (`migrations/0122`'s CHECK).
pub const KINDS: [&str; 6] = [
    "question",
    "bug_report",
    "feature_request",
    "reply",
    "invitation",
    "other",
];

/// The kind the SERVER writes when a role is invited (`PARTICIPATION.2.5`); a
/// principal may not send one, so an invitation notice is always a real one.
pub const SERVER_KIND: &str = "invitation";

/// The largest body, in bytes: 64 KiB (the design's bound, and the table's).
pub const MAX_BODY_BYTES: usize = 64 * 1024;

/// The expiry a send that names none gets: 30 days.
pub const DEFAULT_TTL_SECONDS: i64 = 30 * 24 * 60 * 60;

/// The longest expiry: the invitation's bound, a year.
pub const MAX_TTL_SECONDS: i64 = crate::threads::INVITATION_TTL_MAX_SECONDS;

/// The longest idempotency key, in bytes. The key is part of a unique index,
/// whose entries PostgreSQL bounds near 2.7 KB, so an unbounded key would be a
/// storage failure instead of the caller's refusal.
pub const MAX_KEY_BYTES: usize = 255;

/// What a sender asks for, before anything is stored.
#[derive(Debug, Clone, Copy)]
pub struct Draft<'a> {
    pub recipient_role: &'a str,
    pub kind: &'a str,
    pub body: &'a str,
    pub reply_to: Option<&'a str>,
    pub idempotency_key: &'a str,
    pub expires_in_seconds: Option<i64>,
}

/// Why a draft is refused before any row is read. Each is the caller's input.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    UnknownKind(String),
    ServerKind,
    EmptyBody,
    BodyTooLarge(usize),
    Key,
    Ttl(i64),
    ReplyWithoutTarget,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::UnknownKind(kind) => write!(
                f,
                "kind `{kind}` is not one of question, bug_report, feature_request, reply, other"
            ),
            Refusal::ServerKind => write!(
                f,
                "kind `invitation` is written by the server when a role is invited, never sent"
            ),
            Refusal::EmptyBody => write!(f, "body must not be empty"),
            Refusal::BodyTooLarge(bytes) => write!(
                f,
                "body is {bytes} bytes; a message holds at most {MAX_BODY_BYTES}"
            ),
            Refusal::Key => write!(
                f,
                "idempotency_key must name this send, in 1 to {MAX_KEY_BYTES} bytes"
            ),
            Refusal::Ttl(secs) => write!(
                f,
                "expires_in_seconds must be between 1 and {MAX_TTL_SECONDS} (365 days); got {secs}"
            ),
            Refusal::ReplyWithoutTarget => write!(f, "a message of kind `reply` names reply_to"),
        }
    }
}

/// The checks that need no row: the kind, the body's size, the key, the expiry.
/// Returns the expiry in seconds the message will carry.
pub fn check(draft: &Draft<'_>) -> Result<i64, Refusal> {
    if draft.kind == SERVER_KIND {
        return Err(Refusal::ServerKind);
    }
    if !KINDS.contains(&draft.kind) {
        return Err(Refusal::UnknownKind(draft.kind.to_owned()));
    }
    if draft.body.is_empty() {
        return Err(Refusal::EmptyBody);
    }
    if draft.body.len() > MAX_BODY_BYTES {
        return Err(Refusal::BodyTooLarge(draft.body.len()));
    }
    if draft.idempotency_key.is_empty() || draft.idempotency_key.len() > MAX_KEY_BYTES {
        return Err(Refusal::Key);
    }
    if draft.kind == "reply" && draft.reply_to.is_none() {
        return Err(Refusal::ReplyWithoutTarget);
    }
    let ttl = draft.expires_in_seconds.unwrap_or(DEFAULT_TTL_SECONDS);
    if !(1..=MAX_TTL_SECONDS).contains(&ttl) {
        return Err(Refusal::Ttl(ttl));
    }
    Ok(ttl)
}

/// A stored message.
#[derive(Debug, Clone)]
pub struct Stored {
    pub message_id: String,
    pub sender_id: String,
    pub recipient_role: String,
    pub kind: String,
    pub body: String,
    pub reply_to: Option<String>,
    pub created_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
    pub acknowledged_at: Option<UtcTimestamp>,
    /// The thread an `invitation` names (`PARTICIPATION.2.5`); a principal's
    /// send names none.
    pub thread_id: Option<String>,
    /// Whether its recipient has been retired (`PARTICIPATION.3.3`). Read by
    /// the sender's view alone; every other read leaves it `false`.
    pub recipient_retired: bool,
    /// Only the sender's view projects a shared open.
    pub shared_opened_at: Option<UtcTimestamp>,
}

impl sqlx::FromRow<'_, PgRow> for Stored {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        use crate::db::decode_utc_timestamp;

        Ok(Self {
            message_id: row.try_get("message_id")?,
            sender_id: row.try_get("sender_id")?,
            recipient_role: row.try_get("recipient_role")?,
            kind: row.try_get("kind")?,
            body: row.try_get("body")?,
            reply_to: row.try_get("reply_to")?,
            created_at: decode_utc_timestamp(row.try_get("created_at")?, "created_at")?,
            expires_at: decode_utc_timestamp(row.try_get("expires_at")?, "expires_at")?,
            acknowledged_at: row
                .try_get::<Option<time::OffsetDateTime>, _>("acknowledged_at")?
                .map(|at| decode_utc_timestamp(at, "acknowledged_at"))
                .transpose()?,
            thread_id: row.try_get("thread_id")?,
            recipient_retired: match row.try_get("recipient_retired") {
                Err(sqlx::Error::ColumnNotFound(_)) => false,
                result => result?,
            },
            shared_opened_at: match row
                .try_get::<Option<time::OffsetDateTime>, _>("shared_opened_at")
            {
                Err(sqlx::Error::ColumnNotFound(_)) => None,
                result => result?
                    .map(|at| decode_utc_timestamp(at, "shared_opened_at"))
                    .transpose()?,
            },
        })
    }
}

/// What became of a message, derived when read (nothing sweeps): the design's
/// `queued`, `acknowledged` and `expired`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Queued,
    Acknowledged,
    Expired,
    /// Still waiting for acknowledgement when its recipient was retired
    /// (`PARTICIPATION.3.3`).
    RecipientRetired,
}

impl Stored {
    /// Its state at `now`. An acknowledgement made before expiry stands.
    /// Retirement takes precedence over expiry for pending messages.
    pub fn state(&self, now: UtcTimestamp) -> State {
        if self.acknowledged_at.is_some() {
            State::Acknowledged
        } else if self.recipient_retired {
            State::RecipientRetired
        } else if self.expires_at <= now {
            State::Expired
        } else {
            State::Queued
        }
    }

    /// Whether `draft`, sent with the same key, asks for this message again: a
    /// redelivery is answered with it, anything else is a key reused.
    pub fn answers(&self, draft: &Draft<'_>, ttl: i64) -> bool {
        let lifetime_seconds =
            self.expires_at.signed_nanoseconds_since(self.created_at) / 1_000_000_000;
        self.recipient_role == draft.recipient_role
            && self.kind == draft.kind
            && self.body == draft.body
            && self.reply_to.as_deref() == draft.reply_to
            && lifetime_seconds == i128::from(ttl)
    }

    /// The recipient's view: the message whole, with who sent it.
    pub fn delivery(&self) -> serde_json::Value {
        let mut delivery = self.delivery_metadata();
        delivery["body"] = serde_json::json!(self.body);
        delivery
    }

    /// What a listener needs to detect arrivals without reading content.
    pub fn delivery_metadata(&self) -> serde_json::Value {
        serde_json::json!({
            "message_id": self.message_id,
            "sender_id": self.sender_id,
            "kind": self.kind,
            "reply_to": self.reply_to,
            "thread_id": self.thread_id,
            "created_at": self.created_at.to_rfc3339(),
            "expires_at": self.expires_at.to_rfc3339(),
        })
    }

    /// The sender's view: everything but the body, which it wrote.
    pub fn receipt(&self, now: UtcTimestamp) -> serde_json::Value {
        let mut receipt = serde_json::json!({
            "message_id": self.message_id,
            "sender_id": self.sender_id,
            "recipient_role": self.recipient_role,
            "kind": self.kind,
            "reply_to": self.reply_to,
            "thread_id": self.thread_id,
            "created_at": self.created_at.to_rfc3339(),
            "expires_at": self.expires_at.to_rfc3339(),
            "acknowledged_at": self.acknowledged_at.map(|at| at.to_rfc3339()),
            "state": self.state(now),
        });
        if let Some(at) = self.shared_opened_at {
            receipt["opened_at"] = serde_json::json!(at.to_rfc3339());
        }
        receipt
    }
}

const COLUMNS: &str = "message_id, sender_id, recipient_role, kind, body, reply_to, \
     created_at, expires_at, acknowledged_at, thread_id";

/// The message a sender already sent under `key`, if any.
pub async fn by_key(
    connection: &mut PgConnection,
    tenant_id: &str,
    sender_id: &str,
    key: &str,
) -> Result<Option<Stored>, sqlx::Error> {
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM role_messages \
         WHERE tenant_id = $1 AND sender_id = $2 AND idempotency_key = $3"
    ))
    .bind(tenant_id)
    .bind(sender_id)
    .bind(key)
    .fetch_optional(connection)
    .await
}

/// Whether `role_id` is a role of `tenant_id`. ⛔ One question for a role that
/// does not exist and a role of another tenant, so the answer cannot tell them
/// apart.
pub async fn recipient_in_tenant(
    connection: &mut PgConnection,
    tenant_id: &str,
    role_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM agent_roles WHERE role_id = $1 AND tenant_id = $2)",
    )
    .bind(role_id)
    .bind(tenant_id)
    .fetch_one(connection)
    .await
}

/// Whether `message_id` is a message of `tenant_id` that `principal_id` sent or
/// received: the only messages it may reply to. ⛔ Asked within the tenant, so
/// another tenant's message id is answered as one that does not exist.
pub async fn visible_to(
    connection: &mut PgConnection,
    tenant_id: &str,
    principal_id: &str,
    message_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM role_messages WHERE tenant_id = $1 AND message_id = $2 \
         AND (sender_id = $3 OR recipient_role = $3))",
    )
    .bind(tenant_id)
    .bind(message_id)
    .bind(principal_id)
    .fetch_one(connection)
    .await
}

/// The author of a retained incoming message, scoped to its exact recipient.
pub(crate) async fn incoming_sender(
    connection: &mut PgConnection,
    tenant_id: &str,
    recipient_role: &str,
    message_id: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT sender_id FROM role_messages \
         WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3",
    )
    .bind(tenant_id)
    .bind(recipient_role)
    .bind(message_id)
    .fetch_optional(connection)
    .await
}

#[derive(sqlx::FromRow)]
pub(crate) struct ReadStatus {
    pub opened_at: Option<time::OffsetDateTime>,
    pub acknowledged_at: Option<time::OffsetDateTime>,
    pub expired: bool,
}

/// Observe one retained incoming message without delivering or opening it.
pub(crate) async fn incoming_read_status(
    connection: &mut PgConnection,
    tenant_id: &str,
    recipient_role: &str,
    message_id: &str,
) -> Result<Option<ReadStatus>, sqlx::Error> {
    sqlx::query_as(
        "SELECT opened_at, acknowledged_at, expires_at <= statement_timestamp() AS expired \
         FROM role_messages WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3",
    )
    .bind(tenant_id)
    .bind(recipient_role)
    .bind(message_id)
    .fetch_optional(connection)
    .await
}

/// Write the message, created at `now` and expiring `ttl` seconds later.
/// `None` when a concurrent send with the same key committed first: the caller
/// rolls back and answers with that one.
pub async fn insert(
    connection: &mut PgConnection,
    tenant_id: &str,
    sender_id: &str,
    draft: &Draft<'_>,
    ttl: i64,
    now: UtcTimestamp,
) -> Result<Option<Stored>, sqlx::Error> {
    // A literal, not `format!`: the bound-instant census reads only literal SQL
    // (`scripts/census_bound_instants.py`), and `created_at` is bound from Rust.
    sqlx::query_as(
        "INSERT INTO role_messages (message_id, tenant_id, sender_id, recipient_role, kind, \
         body, reply_to, idempotency_key, created_at, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9 + make_interval(secs => $10)) \
         ON CONFLICT (tenant_id, sender_id, idempotency_key) DO NOTHING \
         RETURNING message_id, sender_id, recipient_role, kind, body, reply_to, \
         created_at, expires_at, acknowledged_at, thread_id",
    )
    .bind(format!("msg_{}", uuid::Uuid::now_v7().simple()))
    .bind(tenant_id)
    .bind(sender_id)
    .bind(draft.recipient_role)
    .bind(draft.kind)
    .bind(draft.body)
    .bind(draft.reply_to)
    .bind(draft.idempotency_key)
    .bind(crate::db::encode_utc_timestamp(now)?)
    .bind(ttl as f64)
    .fetch_optional(connection)
    .await
}

/// The most messages one read returns, and the default.
pub const MAX_PAGE: i64 = 200;
pub const DEFAULT_PAGE: i64 = 50;

/// Which side of a message a reader stands on: the recipient's mailbox lists
/// what is waiting for it, the sender's view lists what it sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Mailbox,
    ReadMailbox,
    Sent,
}

/// Whether `after` names a message on the reader's side: a page may only
/// start after one of the reader's own messages. ⛔ Another principal's
/// message, or another tenant's, is answered as one that does not exist.
pub async fn on_side(
    connection: &mut PgConnection,
    side: Side,
    tenant_id: &str,
    reader: &str,
    message_id: &str,
) -> Result<bool, sqlx::Error> {
    let sql = match side {
        Side::Mailbox | Side::ReadMailbox => {
            "SELECT EXISTS (SELECT 1 FROM role_messages \
             WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3)"
        }
        Side::Sent => {
            "SELECT EXISTS (SELECT 1 FROM role_messages \
             WHERE tenant_id = $1 AND sender_id = $2 AND message_id = $3)"
        }
    };
    sqlx::query_scalar(sql)
        .bind(tenant_id)
        .bind(reader)
        .bind(message_id)
        .fetch_one(connection)
        .await
}

/// One page of the reader's side, oldest first by `(created_at, message_id)`,
/// starting after `after`. The mailbox holds what is neither acknowledged nor
/// expired, so a read with no `after` starts at the oldest message still
/// waiting and nothing waiting is skipped for good; the sent view holds
/// everything the reader sent, whatever became of it.
/// A mailbox cutoff restricts the result to messages written before it that
/// the recipient has yet to open.
pub async fn page(
    connection: &mut PgConnection,
    side: Side,
    tenant_id: &str,
    reader: &str,
    after: Option<&str>,
    limit: i64,
    unopened_before: Option<UtcTimestamp>,
) -> Result<Vec<Stored>, sqlx::Error> {
    const MAILBOX_PAGE: &str = "SELECT message_id, sender_id, recipient_role, kind, \
             CASE WHEN $6 THEN body ELSE '' END AS body, reply_to, \
             created_at, expires_at, acknowledged_at, thread_id FROM role_messages m \
             WHERE m.tenant_id = $1 AND m.recipient_role = $2 \
             AND m.acknowledged_at IS NULL AND m.expires_at > now() \
             AND ($5::TIMESTAMPTZ IS NULL OR (m.opened_at IS NULL AND m.created_at < $5)) \
             AND ($3::TEXT IS NULL OR (m.created_at, m.message_id) > \
             (SELECT c.created_at, c.message_id FROM role_messages c \
              WHERE c.tenant_id = $1 AND c.recipient_role = $2 AND c.message_id = $3)) \
             ORDER BY m.created_at, m.message_id LIMIT $4";
    let sql = match side {
        Side::Mailbox => Cow::Borrowed(MAILBOX_PAGE),
        // All content readers lock rows in the same order before recording receipts.
        Side::ReadMailbox => Cow::Owned(format!("{MAILBOX_PAGE} FOR UPDATE")),
        Side::Sent => Cow::Borrowed(
            "SELECT message_id, sender_id, recipient_role, kind, body, reply_to, \
             created_at, expires_at, acknowledged_at, thread_id, \
             CASE WHEN read_receipt_shared THEN opened_at END AS shared_opened_at, \
             EXISTS (SELECT 1 FROM role_retirements r WHERE r.role_id = m.recipient_role) \
             AS recipient_retired FROM role_messages m \
             WHERE m.tenant_id = $1 AND m.sender_id = $2 \
             AND ($3::TEXT IS NULL OR (m.created_at, m.message_id) > \
             (SELECT c.created_at, c.message_id FROM role_messages c \
              WHERE c.tenant_id = $1 AND c.sender_id = $2 AND c.message_id = $3)) \
             ORDER BY m.created_at, m.message_id LIMIT $4",
        ),
    };
    let query = sqlx::query_as(&sql)
        .bind(tenant_id)
        .bind(reader)
        .bind(after)
        .bind(limit);
    let query = match side {
        Side::Mailbox | Side::ReadMailbox => query
            .bind(
                unopened_before
                    .map(crate::db::encode_utc_timestamp)
                    .transpose()?,
            )
            .bind(matches!(side, Side::ReadMailbox)),
        Side::Sent => query,
    };
    query.fetch_all(connection).await
}

#[derive(sqlx::FromRow)]
struct PriorOpen {
    opened_at: Option<time::OffsetDateTime>,
    read_receipt_shared: bool,
    expires_at: time::OffsetDateTime,
}

pub(crate) enum OpenOutcome {
    Recorded {
        opened_at: UtcTimestamp,
        shared: bool,
        replayed: bool,
    },
    Expired,
    Missing,
}

/// Share a receipt for each body being returned, with the rows already locked.
pub(crate) async fn record_content_reads(
    transaction: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    rows: &mut Vec<Stored>,
) -> Result<(), sqlx::Error> {
    if rows.is_empty() {
        return Ok(());
    }
    let at = crate::authority::transaction::database_now_utc_in_tx(transaction).await?;
    rows.retain(|row| row.expires_at > at);
    let ids = rows
        .iter()
        .map(|row| row.message_id.as_str())
        .collect::<Vec<_>>();
    share_reads(transaction, tenant_id, recipient, &ids, at).await
}

/// Read a single retained body, optionally requiring its acknowledgement.
/// The row lock ties the receipt and retention check to the body returned.
pub(crate) async fn read_retained(
    transaction: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    message_id: &str,
    require_ack: bool,
) -> Result<Option<Stored>, sqlx::Error> {
    let message: Option<Stored> = sqlx::query_as(
        "SELECT message_id, sender_id, recipient_role, kind, body, reply_to, \
         created_at, expires_at, acknowledged_at, thread_id FROM role_messages \
         WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3 \
           AND (NOT $4 OR acknowledged_at IS NOT NULL) FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(message_id)
    .bind(require_ack)
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(message) = message else {
        return Ok(None);
    };
    let at = crate::authority::transaction::database_now_utc_in_tx(transaction).await?;
    if message.expires_at <= at {
        return Ok(None);
    }
    share_reads(transaction, tenant_id, recipient, &[message_id], at).await?;
    Ok(Some(message))
}

async fn share_reads(
    transaction: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    message_ids: &[&str],
    at: UtcTimestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE role_messages SET opened_at = $4, read_receipt_shared = TRUE \
         WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = ANY($3) \
           AND NOT read_receipt_shared",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(message_ids)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Record an explicit open for clients that use the compatibility endpoint.
/// Lock the message before consulting advancing database time.
pub(crate) async fn mark_open(
    transaction: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    message_id: &str,
) -> Result<OpenOutcome, sqlx::Error> {
    let prior: Option<PriorOpen> = sqlx::query_as(
        "SELECT opened_at, read_receipt_shared, expires_at FROM role_messages \
         WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(message_id)
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(prior) = prior else {
        return Ok(OpenOutcome::Missing);
    };
    let prior_opened_at = prior
        .opened_at
        .map(|at| crate::db::decode_utc_timestamp(at, "opened_at"))
        .transpose()?;
    let expires_at = crate::db::decode_utc_timestamp(prior.expires_at, "expires_at")?;
    if let Some(opened_at) = prior_opened_at.filter(|_| prior.read_receipt_shared) {
        return Ok(OpenOutcome::Recorded {
            opened_at,
            shared: true,
            replayed: true,
        });
    }

    let opened_at = crate::authority::transaction::database_now_utc_in_tx(transaction).await?;
    if expires_at <= opened_at {
        return Ok(prior_opened_at.map_or(OpenOutcome::Expired, |opened_at| {
            OpenOutcome::Recorded {
                opened_at,
                shared: false,
                replayed: true,
            }
        }));
    }
    share_reads(transaction, tenant_id, recipient, &[message_id], opened_at).await?;
    Ok(OpenOutcome::Recorded {
        opened_at,
        shared: true,
        replayed: false,
    })
}

/// What an acknowledgement found.
#[derive(Debug)]
pub enum Acknowledged {
    /// This call acknowledged it.
    Now(Stored),
    /// It was acknowledged before; the first acknowledgement stands.
    Already(Stored),
    /// It expired before acknowledgement. That expiry stands.
    Expired(Stored),
    /// There is no recorded open and the requester did not override the guard.
    Unread,
    /// No message of this id is in the caller's mailbox.
    Missing,
}

#[derive(Clone, Copy)]
pub enum AcknowledgementPolicy {
    RequireOpen,
    AllowUnread,
}

/// Acknowledge `message_id` on the caller's retained transaction. The caller
/// holds the tenant authority guard and rechecks the role's current liveness.
/// Lock the exact input BEFORE sampling advancing database time, so neither
/// a row wait nor an earlier BEGIN can backdate an ACK beyond input expiry.
/// This helper never commits: a completion caller can include other effects.
/// ⛔ Another role's message, or another tenant's, is `Missing`, the answer a
/// message that does not exist gets.
pub async fn acknowledge(
    transaction: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    message_id: &str,
    policy: AcknowledgementPolicy,
) -> Result<Acknowledged, sqlx::Error> {
    let row = sqlx::query(
        "SELECT message_id, sender_id, recipient_role, kind, body, reply_to, \
         created_at, expires_at, acknowledged_at, thread_id, opened_at IS NOT NULL AS opened \
         FROM role_messages \
         WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(message_id)
    .fetch_optional(&mut **transaction)
    .await?;
    let Some(row) = row else {
        return Ok(Acknowledged::Missing);
    };
    let stored = Stored::from_row(&row)?;
    if stored.acknowledged_at.is_some() {
        return Ok(Acknowledged::Already(stored));
    }
    let now = crate::authority::transaction::database_now_utc_in_tx(transaction).await?;
    if stored.expires_at <= now {
        return Ok(Acknowledged::Expired(stored));
    }
    if matches!(policy, AcknowledgementPolicy::RequireOpen) && !row.try_get::<bool, _>("opened")? {
        return Ok(Acknowledged::Unread);
    }
    let updated = sqlx::query_as(
        "UPDATE role_messages SET acknowledged_at = $4 \
         WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3 \
         AND acknowledged_at IS NULL AND expires_at > $4 \
         RETURNING message_id, sender_id, recipient_role, kind, body, reply_to, \
         created_at, expires_at, acknowledged_at, thread_id",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(message_id)
    .bind(crate::db::encode_utc_timestamp(now)?)
    .fetch_one(&mut **transaction)
    .await?;
    Ok(Acknowledged::Now(updated))
}

/// An invitation's notice (`PARTICIPATION.2.5`): what the invite's transaction
/// writes into the invitee's mailbox.
#[derive(Debug, Clone, Copy)]
pub struct Notice<'a> {
    pub inviter: &'a str,
    pub invitee: &'a str,
    pub thread_id: &'a str,
    /// The invite's event: one notice per invitation, so a replayed invite
    /// command writes nothing new and a re-invitation writes a fresh one.
    pub event_id: &'a str,
    pub ttl: i64,
}

impl Notice<'_> {
    /// ⛔ The body names the thread and the inviter, never the subject: an
    /// invitee that has not accepted may not be entitled to read the thread,
    /// so the notice tells it only that the invitation exists.
    pub fn body(&self) -> String {
        format!(
            "`{}` invites you to thread `{}`; accept or decline it on the thread",
            self.inviter, self.thread_id
        )
    }
}

/// Write an invitation's notice. The server's own write: no `message_send`
/// grant and no `sender` quota apply, the invite having passed its own. Its
/// instant is the database's clock, read once in the statement, so no Rust
/// copy of it exists to disagree with the stored one.
pub async fn insert_notice(
    connection: &mut PgConnection,
    tenant_id: &str,
    notice: &Notice<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "WITH t AS (SELECT clock_timestamp() AS at) \
         INSERT INTO role_messages (message_id, tenant_id, sender_id, recipient_role, kind, \
         body, idempotency_key, created_at, expires_at, thread_id) \
         SELECT $1, $2, $3, $4, 'invitation', $5, $6, t.at, \
         t.at + make_interval(secs => $7), $8 FROM t \
         ON CONFLICT (tenant_id, sender_id, idempotency_key) DO NOTHING",
    )
    .bind(format!("msg_{}", uuid::Uuid::now_v7().simple()))
    .bind(tenant_id)
    .bind(notice.inviter)
    .bind(notice.invitee)
    .bind(notice.body())
    .bind(format!("invitation:{}", notice.event_id))
    .bind(notice.ttl as f64)
    .bind(notice.thread_id)
    .execute(connection)
    .await?;
    Ok(())
}

/// The refusal that stands for every sender (`PARTICIPATION.2.4`).
pub const EVERY_SENDER: &str = "*";

/// Whether `recipient` refuses `sender`, by name or as every sender.
pub async fn refuses(
    connection: &mut PgConnection,
    tenant_id: &str,
    recipient: &str,
    sender: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM message_refusals \
         WHERE tenant_id = $1 AND recipient_role = $2 AND sender_id IN ($3, '*'))",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(sender)
    .fetch_one(connection)
    .await
}

/// Whether `principal_id` is a role or a person of `tenant_id`: the only
/// senders a recipient may name. ⛔ A principal of another tenant and one
/// that does not exist get the same answer.
pub async fn principal_in_tenant(
    connection: &mut PgConnection,
    tenant_id: &str,
    principal_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM agent_roles WHERE role_id = $1 AND tenant_id = $2) \
         OR EXISTS (SELECT 1 FROM human_principals WHERE principal_id = $1 AND tenant_id = $2)",
    )
    .bind(principal_id)
    .bind(tenant_id)
    .fetch_one(connection)
    .await
}

/// The recipient's refusals, oldest first: each refused sender and since when.
pub async fn refusals(
    connection: &mut PgConnection,
    tenant_id: &str,
    recipient: &str,
) -> Result<Vec<(String, UtcTimestamp)>, sqlx::Error> {
    let rows = sqlx::query_as(
        "SELECT sender_id, created_at FROM message_refusals \
         WHERE tenant_id = $1 AND recipient_role = $2 ORDER BY created_at, sender_id",
    )
    .bind(tenant_id)
    .bind(recipient)
    .fetch_all(connection)
    .await?;
    rows.into_iter()
        .map(|(sender, at)| Ok((sender, crate::db::decode_utc_timestamp(at, "created_at")?)))
        .collect()
}

/// Refuse `sender` (or [`EVERY_SENDER`]). `true` when this call wrote the
/// refusal, `false` when it already stood. The caller retains the exclusive
/// tenant guard and owns commit; this provisional result grants no authority.
pub async fn refuse(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    sender: &str,
) -> Result<bool, sqlx::Error> {
    let written: Option<String> = sqlx::query_scalar(
        "INSERT INTO message_refusals (tenant_id, recipient_role, sender_id) \
         VALUES ($1, $2, $3) ON CONFLICT DO NOTHING RETURNING sender_id",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(sender)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(written.is_some())
}

/// Clear a refusal provisionally. `true` when one stood. The caller retains
/// the exclusive tenant guard and owns commit, as for [`refuse`].
pub async fn clear_refusal(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    recipient: &str,
    sender: &str,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "DELETE FROM message_refusals \
         WHERE tenant_id = $1 AND recipient_role = $2 AND sender_id = $3",
    )
    .bind(tenant_id)
    .bind(recipient)
    .bind(sender)
    .execute(&mut **tx)
    .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft<'a>(kind: &'a str, body: &'a str) -> Draft<'a> {
        Draft {
            recipient_role: "role_b",
            kind,
            body,
            reply_to: None,
            idempotency_key: "k1",
            expires_in_seconds: None,
        }
    }

    #[test]
    fn a_draft_gets_the_default_expiry() {
        assert_eq!(check(&draft("question", "why?")), Ok(DEFAULT_TTL_SECONDS));
    }

    #[test]
    fn a_principal_never_sends_an_invitation() {
        assert_eq!(
            check(&draft("invitation", "join us")),
            Err(Refusal::ServerKind)
        );
        assert_eq!(
            check(&draft("memo", "x")),
            Err(Refusal::UnknownKind("memo".into()))
        );
    }

    #[test]
    fn the_body_is_one_byte_to_sixty_four_kibibytes() {
        let full = "a".repeat(MAX_BODY_BYTES);
        assert!(check(&draft("other", &full)).is_ok());
        let over = "a".repeat(MAX_BODY_BYTES + 1);
        assert_eq!(
            check(&draft("other", &over)),
            Err(Refusal::BodyTooLarge(MAX_BODY_BYTES + 1))
        );
        assert_eq!(check(&draft("other", "")), Err(Refusal::EmptyBody));
        // Bytes, not characters: 16,384 four-byte characters fill it exactly.
        let wide = "😀".repeat(MAX_BODY_BYTES / 4);
        assert!(check(&draft("other", &wide)).is_ok());
        let wider = format!("{wide}a");
        assert_eq!(
            check(&draft("other", &wider)),
            Err(Refusal::BodyTooLarge(MAX_BODY_BYTES + 1))
        );
    }

    #[test]
    fn the_expiry_is_one_second_to_a_year() {
        for (asked, ok) in [
            (Some(1), true),
            (Some(MAX_TTL_SECONDS), true),
            (Some(0), false),
            (Some(-5), false),
            (Some(MAX_TTL_SECONDS + 1), false),
            (Some(i64::MAX), false),
        ] {
            let d = Draft {
                expires_in_seconds: asked,
                ..draft("question", "q")
            };
            assert_eq!(check(&d).is_ok(), ok, "{asked:?}");
        }
    }

    #[test]
    fn a_key_is_one_to_two_hundred_fifty_five_bytes() {
        // Both edges: the longest key is accepted, one byte more is not.
        let full = "k".repeat(MAX_KEY_BYTES);
        let long = "k".repeat(MAX_KEY_BYTES + 1);
        for (key, ok) in [
            ("", false),
            ("k", true),
            (full.as_str(), true),
            (long.as_str(), false),
        ] {
            let d = Draft {
                idempotency_key: key,
                ..draft("question", "q")
            };
            assert_eq!(check(&d).is_ok(), ok, "{} bytes", key.len());
        }
    }

    #[test]
    fn a_reply_names_what_it_answers() {
        assert_eq!(
            check(&draft("reply", "yes")),
            Err(Refusal::ReplyWithoutTarget)
        );
        let d = Draft {
            reply_to: Some("msg_1"),
            ..draft("reply", "yes")
        };
        assert!(check(&d).is_ok());
    }

    #[test]
    fn the_recipient_reads_the_body_and_the_sender_does_not() {
        let created: UtcTimestamp = "2026-10-02T00:00:00.123456Z".parse().unwrap();
        let stored = Stored {
            message_id: "msg_1".into(),
            sender_id: "role_a".into(),
            recipient_role: "role_b".into(),
            kind: "question".into(),
            body: "which build broke?".into(),
            reply_to: None,
            created_at: created,
            expires_at: "2026-10-02T00:01:00.123456Z".parse().unwrap(),
            acknowledged_at: None,
            thread_id: None,
            recipient_retired: false,
            shared_opened_at: None,
        };
        let delivery = stored.delivery();
        assert_eq!(delivery["body"], "which build broke?");
        assert_eq!(delivery["sender_id"], "role_a");
        assert_eq!(delivery["created_at"], "2026-10-02T00:00:00.123456+00:00");
        let receipt = stored.receipt(created);
        assert!(receipt.get("body").is_none());
        assert!(receipt.get("opened_at").is_none());
        assert!(receipt["acknowledged_at"].is_null());
        assert_eq!(receipt["state"], "queued");
    }

    #[test]
    fn the_state_is_derived_when_read() {
        let created = "2026-10-02T00:00:00Z".parse().unwrap();
        let expiry = "2026-10-02T00:01:00Z".parse().unwrap();
        let later = "2026-10-02T00:01:30Z".parse().unwrap();
        let mut stored = Stored {
            message_id: "msg_1".into(),
            sender_id: "role_a".into(),
            recipient_role: "role_b".into(),
            kind: "question".into(),
            body: "q".into(),
            reply_to: None,
            created_at: created,
            expires_at: expiry,
            acknowledged_at: None,
            thread_id: None,
            recipient_retired: false,
            shared_opened_at: None,
        };
        assert_eq!(stored.state(created), State::Queued);
        assert_eq!(stored.state(expiry), State::Expired);
        stored.acknowledged_at = Some("2026-10-02T00:00:30Z".parse().unwrap());
        assert_eq!(stored.state(later), State::Acknowledged);
        // `PARTICIPATION.3.3`: a retired recipient is final for an unread
        // message, and an acknowledgement made before still stands.
        stored.recipient_retired = true;
        assert_eq!(stored.state(created), State::Acknowledged);
        stored.acknowledged_at = None;
        assert_eq!(stored.state(created), State::RecipientRetired);
        assert_eq!(stored.state(later), State::RecipientRetired);
    }
}
