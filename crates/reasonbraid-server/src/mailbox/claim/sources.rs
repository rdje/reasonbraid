//! Bounded potential-source DATA, before any lower domain row locks.
//! This never reserves/adopts work or turns a page/cursor into permission.

use super::{handle_in_caller, AuthorizationOutcome, Error, MailboxCaller};
use reasonbraid_core::{
    AgentRoleId, MailboxMessageKind, MailboxMessageRef, TenantId, UtcTimestamp,
    MAX_MAILBOX_REFERENCE_BYTES,
};
use time::OffsetDateTime;

pub(crate) const PAGE_SIZE: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cursor {
    tenant: TenantId,
    recipient: AgentRoleId,
    created_at: UtcTimestamp,
    message: MailboxMessageRef,
}

impl Cursor {
    /// Stored ordering DATA only. No constructor here creates source eligibility,
    /// caller authority or an original operation; capture still checks its scope.
    pub(super) fn from_position(
        tenant: TenantId,
        recipient: AgentRoleId,
        created_at: UtcTimestamp,
        message: MailboxMessageRef,
    ) -> Self {
        Self {
            tenant,
            recipient,
            created_at,
            message,
        }
    }

    pub(super) fn matches(&self, tenant: TenantId, recipient: AgentRoleId) -> bool {
        self.tenant == tenant && self.recipient == recipient
    }

    pub(super) fn position(&self) -> (UtcTimestamp, &MailboxMessageRef) {
        (self.created_at, &self.message)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RootHint {
    pub root: MailboxMessageRef,
    pub depth: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Source {
    pub input: MailboxMessageRef,
    pub sender: AgentRoleId,
    pub kind: MailboxMessageKind,
    pub created_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
    pub reply_to: Option<MailboxMessageRef>,
    pub root_hint: Option<RootHint>,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Page {
    pub sources: Vec<Source>,
    /// Exact first-source ordering DATA, including pages without a continuation.
    pub first_cursor: Option<Cursor>,
    pub has_more: bool,
    pub next: Option<Cursor>,
    pub read_at: UtcTimestamp,
    pub checked_at: UtcTimestamp,
    pub lease_expires_at: UtcTimestamp,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Captured { page: Page, record_id: String },
    Denied { record_id: String, reason: String },
}
#[derive(sqlx::FromRow)]
struct Row {
    message_id: String,
    sender_id: String,
    kind: String,
    created_at: OffsetDateTime,
    expires_at: OffsetDateTime,
    reply_to: Option<String>,
    root_message_id: Option<String>,
    input_depth: Option<i64>,
}
fn malformed() -> Error {
    sqlx::Error::Protocol("stored mailbox source metadata is malformed".into()).into()
}
impl TryFrom<Row> for Source {
    type Error = Error;
    fn try_from(row: Row) -> Result<Self, Error> {
        let root_hint = match (row.root_message_id, row.input_depth) {
            (None, None) => None,
            (Some(root), Some(depth)) => Some(RootHint {
                root: MailboxMessageRef::new(root).map_err(|_| malformed())?,
                depth: u32::try_from(depth).map_err(|_| malformed())?,
            }),
            _ => return Err(malformed()),
        };
        Ok(Self {
            input: MailboxMessageRef::new(row.message_id).map_err(|_| malformed())?,
            sender: row.sender_id.parse().map_err(|_| malformed())?,
            kind: serde_json::from_value(serde_json::Value::String(row.kind))
                .map_err(|_| malformed())?,
            created_at: crate::db::decode_utc_timestamp(row.created_at, "created_at")?,
            expires_at: crate::db::decode_utc_timestamp(row.expires_at, "expires_at")?,
            reply_to: row
                .reply_to
                .map(MailboxMessageRef::new)
                .transpose()
                .map_err(|_| malformed())?,
            root_hint,
        })
    }
}

/// A potential-source page only. No lower domain row locks, claim/receipt/hold/ACK/BODY, and
/// no assertion that the whole queue is empty when a page is exhausted.
pub(crate) async fn capture_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    after: Option<&Cursor>,
) -> Result<Outcome, Error> {
    let tenant = caller.route().tenant_id();
    let recipient = caller.route().role_id();
    if after.is_some_and(|cursor| cursor.tenant != tenant || cursor.recipient != recipient) {
        return Err(Error::CursorScope);
    }
    let read_at = caller.revalidate().await?;
    match handle_in_caller(caller, read_at).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    let after_at = after
        .map(|cursor| crate::db::encode_utc_timestamp(cursor.created_at))
        .transpose()?;
    let mut rows=sqlx::query_as::<_,Row>(
        "SELECT m.message_id,m.sender_id,m.kind,m.created_at,m.expires_at,m.reply_to,
                l.root_message_id,l.input_depth FROM role_messages m
         JOIN agent_roles sender ON sender.tenant_id=m.tenant_id AND sender.role_id=m.sender_id
         LEFT JOIN mailbox_message_lineage l ON l.tenant_id=m.tenant_id
           AND l.message_id=m.message_id AND l.recipient_role=m.recipient_role
         WHERE m.tenant_id=$1 AND m.recipient_role=$2
           AND m.acknowledged_at IS NULL AND m.created_at<=$3 AND m.expires_at>$3
           AND m.kind IN ('question','bug_report','feature_request','reply','other')
           AND octet_length(m.message_id) BETWEEN 1 AND $7
           AND (m.reply_to IS NULL OR octet_length(m.reply_to) BETWEEN 1 AND $7)
           AND (l.message_id IS NULL OR l.input_depth IS NOT NULL)
           AND NOT EXISTS(SELECT 1 FROM mailbox_handlings h WHERE h.tenant_id=m.tenant_id
               AND h.input_message_id=m.message_id AND h.recipient_role=m.recipient_role)
           AND NOT EXISTS(SELECT 1 FROM role_retirements r WHERE r.tenant_id=m.tenant_id AND r.role_id=m.sender_id)
           AND NOT EXISTS(SELECT 1 FROM message_refusals f WHERE f.tenant_id=m.tenant_id
               AND f.recipient_role=m.recipient_role AND f.sender_id IN (m.sender_id,'*'))
           AND ($4::timestamptz IS NULL OR (m.created_at,m.message_id)>($4,$5::text))
         ORDER BY m.created_at,m.message_id LIMIT $6",
    ).bind(tenant.to_string()).bind(recipient.to_string())
        .bind(crate::db::encode_utc_timestamp(read_at)?)
        .bind(after_at).bind(after.map(|c| c.message.as_str()))
        .bind((PAGE_SIZE+1) as i64).bind(MAX_MAILBOX_REFERENCE_BYTES as i64)
        .fetch_all(&mut **caller.transaction()?).await?;
    // Source SELECT can wait. Its snapshot is never current H permission.
    let (checked_at, lease_expires_at) = caller.revalidate_window().await?;
    let record_id = match handle_in_caller(caller, checked_at).await? {
        AuthorizationOutcome::Allowed { record_id, .. } => record_id,
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    };
    let has_more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    let sources: Vec<Source> = rows
        .into_iter()
        .map(Source::try_from)
        .collect::<Result<_, _>>()?;
    let first_cursor = sources.first().map(|first| Cursor {
        tenant,
        recipient,
        created_at: first.created_at,
        message: first.input.clone(),
    });
    let next = if has_more {
        sources.last().map(|last| Cursor {
            tenant,
            recipient,
            created_at: last.created_at,
            message: last.input.clone(),
        })
    } else {
        None
    };
    Ok(Outcome::Captured {
        page: Page {
            sources,
            first_cursor,
            has_more,
            next,
            read_at,
            checked_at,
            lease_expires_at,
        },
        record_id,
    })
}
