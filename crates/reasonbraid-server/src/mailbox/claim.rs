//! Prepared private original claim, source selection and metadata services.
//! Body delivery and the authenticated carrier are integrated separately.

use crate::{
    authority::{self, transaction::GuardError, AuthorizationOutcome, CommandAuthz},
    node_channel::MailboxCaller,
    MailboxCallerError, NodeChannelState,
};
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorizationEvaluation, AuthorizationRecordId,
    Decision, GrantAction, GrantSubject, RequestId, ResourceTarget, TenantId, UtcTimestamp,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{postgres::PgRow, Row};
use std::fmt;

// Distinct from recruitment's 0x5EC5/0x5EC6 two-key classes. Hash collisions
// only serialize unrelated request IDs; they never match a stored request.
pub(crate) const CLAIM_LOCK_CLASS: i32 = 0x4D4243;
// Mailbox format9 is DATA, never authentication or current authority.
// Actual caller guards verify the original signed9 token/epoch binding.
pub(crate) const PREPARED_CHANNEL_VERSION: i64 = 9;

pub(crate) mod delivery;
pub(crate) mod first;
pub(in crate::mailbox) mod history;
pub(crate) mod replay;
pub(crate) mod scan;
pub(crate) mod select;
pub(crate) mod sources;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub request_id: RequestId,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Empty {
    pub request_id: RequestId,
    pub authz_ref: AuthorizationRecordId,
    pub decided_at: UtcTimestamp,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Empty { receipt: Empty, replayed: bool },
    Denied { record_id: String, reason: String },
}
#[derive(Debug)]
pub(crate) enum Error {
    Caller(MailboxCallerError),
    Conflict,
    Incomplete,
    /// A raw live mailbox cannot produce an Empty result.
    NonEmpty,
    /// The empty-only API cannot return offered history; use the complete reader.
    Offered,
    CursorScope,
    AdmissionRace,
    WindowClosed,
    /// Final permission failed after provisional original work; whole rollback.
    AuthorizationChanged,
}
impl From<MailboxCallerError> for Error {
    fn from(error: MailboxCallerError) -> Self {
        Self::Caller(error)
    }
}
impl From<GuardError> for Error {
    fn from(error: GuardError) -> Self {
        Self::Caller(error.into())
    }
}
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Caller(error.into())
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Caller(error) => fmt::Display::fmt(error, f),
            Self::Conflict => f.write_str("claim request identity conflicts"),
            Self::Incomplete => f.write_str("original mailbox claim history is incomplete"),
            Self::NonEmpty => f.write_str("live mailbox sources cannot produce an empty claim"),
            Self::Offered => f.write_str("offered claim requires the original-offer reader"),
            Self::CursorScope => {
                f.write_str("mailbox source cursor belongs to another recipient scope")
            }
            Self::AdmissionRace => f.write_str("mailbox original admission did not complete"),
            Self::WindowClosed => f.write_str("original mailbox admission window closed"),
            Self::AuthorizationChanged => {
                f.write_str("mailbox handling permission changed during original admission")
            }
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caller(error) => Some(error),
            _ => None,
        }
    }
}

struct Previous {
    node_id: String,
    issuing_lease_epoch: i64,
    channel_version: i64,
    request_fingerprint: Vec<u8>,
    authz_ref: String,
    result: String,
    command_id: Option<String>,
    decided_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for Previous {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            node_id: row.try_get("node_id")?,
            issuing_lease_epoch: row.try_get("issuing_lease_epoch")?,
            channel_version: row.try_get("channel_version")?,
            request_fingerprint: row.try_get("request_fingerprint")?,
            authz_ref: row.try_get("authz_ref")?,
            result: row.try_get("result")?,
            command_id: row.try_get("command_id")?,
            decided_at: crate::db::decode_utc_timestamp(row.try_get("decided_at")?, "decided_at")?,
        })
    }
}

fn fingerprint(caller: &MailboxCaller<'_, '_>, request: &Request) -> Result<Vec<u8>, Error> {
    fingerprint_for_epoch(caller, request, caller.lease_epoch())
}

/// Checksum DATA for an original immutable issuing epoch. This does not validate
/// a session or grant permission; current caller checks remain independent.
pub(in crate::mailbox) fn fingerprint_for_epoch(
    caller: &MailboxCaller<'_, '_>,
    request: &Request,
    epoch: i64,
) -> Result<Vec<u8>, Error> {
    // Fixed field order and strict existing ID displays; no raw JSON map order,
    // caller-selected target, bearer token or mutable lease expiry enters it.
    #[derive(Serialize)]
    struct Context<'a> {
        format: u8,
        channel_version: i64,
        request_id: RequestId,
        tenant_id: TenantId,
        recipient_role: AgentRoleId,
        node_id: &'a str,
        lease_epoch: i64,
    }
    let bytes = serde_json::to_vec(&Context {
        format: 1,
        channel_version: PREPARED_CHANNEL_VERSION,
        request_id: request.request_id,
        tenant_id: caller.route().tenant_id(),
        recipient_role: caller.route().role_id(),
        node_id: caller.route().node_id(),
        lease_epoch: epoch,
    })
    .map_err(|_| sqlx::Error::Protocol("claim context encoding failed".into()))?;
    let mut hash = Sha256::new();
    hash.update(b"reasonbraid/mailbox-claim/v1\0");
    hash.update(bytes);
    Ok(hash.finalize().to_vec())
}

async fn previous(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
) -> Result<Option<Previous>, Error> {
    let tenant = caller.route().tenant_id().to_string();
    let role = caller.route().role_id().to_string();
    let tx = caller.transaction()?;
    let previous = sqlx::query_as::<_, Previous>(
        "SELECT node_id,issuing_lease_epoch,channel_version,request_fingerprint,
                authz_ref,result,command_id,decided_at FROM mailbox_claim_receipts
         WHERE tenant_id=$1 AND recipient_role=$2 AND request_id=$3",
    )
    .bind(tenant)
    .bind(role)
    .bind(request.request_id.to_string())
    .fetch_optional(&mut **tx)
    .await?;
    if previous.is_none() {
        // Minimal global-ID collision probe only. Never decode a foreign outcome.
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM mailbox_claim_receipts WHERE request_id=$1)",
        )
        .bind(request.request_id.to_string())
        .fetch_one(&mut **tx)
        .await?;
        if exists {
            return Err(Error::Conflict);
        }
    }
    Ok(previous)
}

async fn original_empty(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
    original: &Previous,
) -> Result<Empty, Error> {
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let record_id: AuthorizationRecordId =
        original.authz_ref.parse().map_err(|_| Error::Incomplete)?;
    let Some(record) = authority::load_tenant_authorization_record_in_tx(
        &mut **caller.transaction()?,
        tenant,
        record_id,
    )
    .await?
    else {
        return Err(Error::Incomplete);
    };
    if !original_authorization_valid(&record, record_id, tenant, role, original.decided_at) {
        return Err(Error::Incomplete);
    }
    Ok(Empty {
        request_id: request.request_id,
        authz_ref: record_id,
        decided_at: original.decided_at,
    })
}

/// Original audit DATA only, shared by empty and offered history. Today's H
/// remains the actual evaluator call after waits, never this stored predicate.
fn original_authorization_valid(
    record: &reasonbraid_core::AuthorizationDecisionRecord,
    record_id: AuthorizationRecordId,
    tenant: TenantId,
    role: AgentRoleId,
    decided_at: UtcTimestamp,
) -> bool {
    record.record_id == record_id
        && record.tenant_id == tenant
        && record.actor == actor_handle_for_subject(&GrantSubject::Role(role))
        && record.subject.is_none()
        && record.action == GrantAction::MessageHandle
        && record.target == (ResourceTarget::Tenant { tenant_id: tenant })
        && record.decision == Decision::Allowed
        && matches!(
            record.evaluation,
            AuthorizationEvaluation::BoundaryChecked {}
        )
        && record.boundary_id.is_some()
        && record.grant_id.is_some()
        && record.decided_at == decided_at
}

/// Current H evaluation only; `at` must be a fresh actual caller SQL clock.
/// Neither an old audit nor a source/cursor snapshot supplies permission.
async fn handle_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    at: DateTime<Utc>,
) -> Result<AuthorizationOutcome, Error> {
    let principal = GrantSubject::Role(caller.route().role_id());
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(&principal),
        principal,
        delegation: None,
        action: GrantAction::MessageHandle,
        target: ResourceTarget::Tenant {
            tenant_id: caller.route().tenant_id(),
        },
    };
    Ok(authority::authorize_in_tx(&mut **caller.transaction()?, &authz, at).await?)
}

/// Actual key/session/context comparison, shared with the non-owning reader.
/// The returned rows/fingerprint are DATA, never current H or paid ownership.
async fn request_context_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
) -> Result<(Vec<u8>, Option<Previous>), Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
        .bind(CLAIM_LOCK_CLASS)
        .bind(request.request_id.to_string())
        .execute(&mut **caller.transaction()?)
        .await?;
    // A queued session can expire. Refuse before even interpreting original
    // history; H still gets its own fresh clock after those reads below.
    let _ = caller.revalidate().await?;
    let fingerprint = fingerprint(caller, request)?;
    let previous = previous(caller, request).await?;
    if let Some(previous) = &previous {
        if previous.node_id != caller.route().node_id()
            || previous.issuing_lease_epoch != caller.lease_epoch()
            || previous.channel_version != PREPARED_CHANNEL_VERSION
            || previous.request_fingerprint != fingerprint
        {
            return Err(Error::Conflict);
        }
    }
    Ok((fingerprint, previous))
}

async fn original_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
) -> Result<(Vec<u8>, Option<Empty>), Error> {
    let (fingerprint, previous) = request_context_in_caller(caller, request).await?;
    let original = if let Some(previous) = &previous {
        if previous.result == "offered" {
            return Err(Error::Offered);
        }
        if previous.result != "empty" || previous.command_id.is_some() {
            return Err(Error::Incomplete);
        }
        Some(original_empty(caller, request, previous).await?)
    } else {
        None
    };
    Ok((fingerprint, original))
}

async fn empty_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
) -> Result<Outcome, Error> {
    let (fingerprint, original) = original_in_caller(caller, request).await?;
    // Request-key waiting precedes this advancing clock and the current H gate.
    // The original receipt/its old audit is not current Handle permission.
    let at = caller.revalidate().await?;
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let authz_ref = match handle_in_caller(caller, at).await? {
        AuthorizationOutcome::Allowed { record_id, .. } => record_id,
        AuthorizationOutcome::Denied { reason, record_id } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    };
    if let Some(receipt) = original {
        return Ok(Outcome::Empty {
            receipt,
            replayed: true,
        });
    }
    let at = UtcTimestamp::from(at);
    let populated: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM role_messages WHERE tenant_id=$1 AND recipient_role=$2
         AND acknowledged_at IS NULL AND created_at<=$3 AND expires_at>$3)",
    )
    .bind(tenant.to_string())
    .bind(role.to_string())
    .bind(crate::db::encode_utc_timestamp(at)?)
    .fetch_one(&mut **caller.transaction()?)
    .await?;
    if populated {
        return Err(Error::NonEmpty);
    }
    let node = caller.route().node_id().to_owned();
    let epoch = caller.lease_epoch();
    sqlx::query(
        "INSERT INTO mailbox_claim_receipts(request_id,tenant_id,recipient_role,node_id,
         issuing_lease_epoch,channel_version,request_fingerprint,authz_ref,result,command_id,decided_at)
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,'empty',NULL,$9)",
    ).bind(request.request_id.to_string()).bind(tenant.to_string()).bind(role.to_string())
        .bind(node).bind(epoch).bind(PREPARED_CHANNEL_VERSION)
        .bind(fingerprint).bind(&authz_ref).bind(crate::db::encode_utc_timestamp(at)?)
        .execute(&mut **caller.transaction()?).await?;
    Ok(Outcome::Empty {
        receipt: Empty {
            request_id: request.request_id,
            authz_ref: authz_ref.parse().map_err(|_| Error::Incomplete)?,
            decided_at: at,
        },
        replayed: false,
    })
}

/// Only the prepared zero-live-message branch. Nonempty work rolls back rather
/// than persisting false Empty. The bounded selector owns original admission;
/// offered-history reconciliation and body delivery remain separate.
/// The real signed handshake authenticates the session; this private Rust call's
/// prepared9 DATA context does not qualify a channel9 network exchange.
pub(crate) async fn empty(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { empty_in_caller(&mut caller, &request).await })
        })
        .await
}
