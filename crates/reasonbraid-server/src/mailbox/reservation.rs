//! Private finite reservation and atomic logical admission, with no BODY exposure.

use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, GrantAction, GrantSubject, MailboxCommandId,
    MailboxMessageKind, MailboxMessageRef, MailboxReservationId, MailboxResources, ResourceTarget,
    TenantId, UtcTimestamp,
};
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::{ledger, ExecutionNodeKey};
use crate::authority::{self, AuthorizationOutcome, CommandAuthz, GuardMode};

/// Derived by the trusted caller. Node/epoch and the restrictive time cap are
/// original binding DATA, never a credential, current lease or dispatch permit.
#[derive(Debug, Clone)]
pub(crate) struct Request<'a> {
    pub tenant: TenantId,
    pub recipient: AgentRoleId,
    pub input: &'a MailboxMessageRef,
    pub command: MailboxCommandId,
    pub node: ExecutionNodeKey,
    pub lease_epoch: i64,
    pub not_after: UtcTimestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stored {
    pub command_id: String,
    pub reservation_id: String,
    pub tenant_id: String,
    pub input_message_id: String,
    pub recipient_role: String,
    pub root_message_id: String,
    pub policy_version: i64,
    pub node_id: String,
    pub lease_epoch: i64,
    pub held: sqlx::types::Json<MailboxResources>,
    pub authz_ref: String,
    pub issued_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for Stored {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            command_id: row.try_get("command_id")?,
            reservation_id: row.try_get("reservation_id")?,
            tenant_id: row.try_get("tenant_id")?,
            input_message_id: row.try_get("input_message_id")?,
            recipient_role: row.try_get("recipient_role")?,
            root_message_id: row.try_get("root_message_id")?,
            policy_version: row.try_get("policy_version")?,
            node_id: row.try_get("node_id")?,
            lease_epoch: row.try_get("lease_epoch")?,
            held: row.try_get("held")?,
            authz_ref: row.try_get("authz_ref")?,
            issued_at: crate::db::decode_utc_timestamp(row.try_get("issued_at")?, "issued_at")?,
            expires_at: crate::db::decode_utc_timestamp(row.try_get("expires_at")?, "expires_at")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    Recipient,
    Root,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    Ineligible,
    Retired,
    Disabled,
    WindowClosed,
    InputAcknowledged,
    DepthStopped,
    SenderRefused,
    AlreadyAdmitted,
    NoHeadroom(Scope),
    NoSlot(Scope),
    ArithmeticOverflow,
    SpendBreaker { reason: String },
    Authorization { reason: String, record_id: String },
}

/// Provisional results only. Existing is a scoped lookup, not a matched claim
/// replay or current permission to expose its body. Collision requires caller
/// rollback before readback. Storage errors abort the entire composition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Reserved(Stored),
    Existing(Stored),
    Refused(Refusal),
    Collision,
}

#[derive(sqlx::FromRow)]
struct Policy {
    policy_version: i64,
    enabled: bool,
    total_dimensions: Value,
    per_attempt: Value,
    per_root: Value,
    max_reply_depth: i64,
    max_concurrent: i64,
    issued_at: OffsetDateTime,
    expires_at: OffsetDateTime,
}

#[derive(sqlx::FromRow)]
struct Root {
    founder_role: String,
    per_root: Value,
    max_reply_depth: i64,
    max_concurrent: i64,
    issued_at: OffsetDateTime,
    expires_at: OffsetDateTime,
}

#[derive(sqlx::FromRow)]
struct Input {
    sender_id: String,
    kind: String,
    reply_to: Option<String>,
    created_at: OffsetDateTime,
    expires_at: OffsetDateTime,
    acknowledged_at: Option<OffsetDateTime>,
    body_hash: Vec<u8>,
    root_message_id: Option<String>,
    input_depth: Option<i64>,
    parent_root: Option<String>,
    parent_depth: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct Hint {
    kind: String,
    reply_to: Option<String>,
    root_message_id: Option<String>,
    handling_present: bool,
}

/// Selects an internal algorithm, never authority or original-owner proof.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Admission {
    Existing,
    Derive,
}

fn invalid_storage() -> sqlx::Error {
    sqlx::Error::Protocol("stored mailbox reservation inputs are malformed".into())
}

fn resources(value: Value) -> Result<MailboxResources, sqlx::Error> {
    serde_json::from_value(value).map_err(|_| invalid_storage())
}

fn slot_limit(value: i64) -> Result<u64, sqlx::Error> {
    u32::try_from(value)
        .ok()
        .filter(|value| *value > 0)
        .map(u64::from)
        .ok_or_else(invalid_storage)
}

async fn existing(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
) -> Result<Option<Stored>, sqlx::Error> {
    sqlx::query_as(
        "SELECT c.command_id,c.reservation_id,c.tenant_id,c.input_message_id,
                c.recipient_role,l.root_message_id,c.policy_version,c.node_id,
                c.lease_epoch,c.held,c.authz_ref,c.issued_at,c.expires_at
         FROM mailbox_commands c
         JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=
              (c.tenant_id,c.input_message_id,c.recipient_role)
         WHERE c.tenant_id=$1 AND c.input_message_id=$2 AND c.recipient_role=$3
           AND c.command_id=$4",
    )
    .bind(request.tenant.to_string())
    .bind(request.input.as_str())
    .bind(request.recipient.to_string())
    .bind(request.command.to_string())
    .fetch_optional(&mut **tx)
    .await
}

fn lineage_matches(input: &Input, root_id: &str, message_id: &str) -> bool {
    match input.input_depth {
        Some(0) => root_id == message_id && input.reply_to.is_none() && input.kind != "reply",
        Some(depth) if depth > 0 => {
            input.kind == "reply"
                && input.reply_to.is_some()
                && input.parent_root.as_deref() == Some(root_id)
                && input.parent_depth.and_then(|parent| parent.checked_add(1)) == Some(depth)
        }
        _ => false,
    }
}

/// Caller authenticates/derives this same-tenant role; this service acquires the
/// actual Shared tenant guard and retains all locks on the borrowed transaction.
/// Call it before lower row locks. It neither commits nor exposes a command body,
/// binds an original host or reserves thread money. New holds share the tenant
/// breaker with thread work; authenticated claim still composes current node,
/// lease, local binding and original host premises independently.
pub(crate) async fn reserve_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
) -> Result<Outcome, sqlx::Error> {
    reserve_with_admission_in_tx(tx, request, Admission::Existing).await
}

/// Derive and insert missing original root/lineage/logical identity only after
/// the same live gates and finite headroom checks used by existing reservation.
/// All five record families remain on the caller's transaction. A logical
/// refusal writes no admission metadata; collision/storage requires rollback.
/// This establishes no current node/lease, local binding or BODY permission.
pub(crate) async fn admit_and_reserve_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
) -> Result<Outcome, sqlx::Error> {
    reserve_with_admission_in_tx(tx, request, Admission::Derive).await
}

async fn reserve_with_admission_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
    admission: Admission,
) -> Result<Outcome, sqlx::Error> {
    let tenant = request.tenant.to_string();
    let recipient = request.recipient.to_string();
    let refused = |reason| Ok(Outcome::Refused(reason));
    authority::transaction::acquire_in_tx(tx, request.tenant, GuardMode::Shared).await?;
    if request.lease_epoch <= 0
        || !crate::messages::recipient_in_tenant(tx, &tenant, &recipient).await?
    {
        return refused(Refusal::Ineligible);
    }
    if authority::role_retired(tx, &recipient).await? {
        return refused(Refusal::Retired);
    }
    // A routing hint only. Revalidate against the locked input/logical rows.
    let hint: Option<Hint> = sqlx::query_as(
        "SELECT m.kind,m.reply_to,l.root_message_id,
                h.input_message_id IS NOT NULL AS handling_present
         FROM role_messages m LEFT JOIN mailbox_message_lineage l
           ON (l.tenant_id,l.message_id,l.recipient_role)=(m.tenant_id,m.message_id,m.recipient_role)
         LEFT JOIN mailbox_handlings h
           ON (h.tenant_id,h.input_message_id,h.recipient_role)=(m.tenant_id,m.message_id,m.recipient_role)
         WHERE m.tenant_id=$1 AND m.message_id=$2 AND m.recipient_role=$3",
    )
    .bind(&tenant)
    .bind(request.input.as_str())
    .bind(&recipient)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(hint) = hint else {
        return refused(Refusal::Ineligible);
    };
    if admission == Admission::Existing && !hint.handling_present {
        return refused(Refusal::Ineligible);
    }
    let path = if admission == Admission::Derive
        && hint.root_message_id.is_none()
        && hint.kind == "reply"
    {
        let Some(path) =
            super::ancestry::capture_in_tx(tx, request.tenant, request.input.as_str(), &recipient)
                .await?
        else {
            return refused(Refusal::Ineligible);
        };
        Some(path)
    } else {
        None
    };
    let may_found_root = admission == Admission::Derive
        && hint.root_message_id.is_none()
        && hint.kind != "reply"
        && hint.reply_to.is_none();
    let root_id = match hint.root_message_id {
        Some(root) => root,
        None if admission == Admission::Derive && hint.kind == "reply" => {
            path.as_ref().ok_or_else(invalid_storage)?.root().to_owned()
        }
        None if may_found_root => request.input.as_str().to_owned(),
        None => return refused(Refusal::Ineligible),
    };
    let policy: Option<Policy> = sqlx::query_as(
        "SELECT a.policy_version,p.enabled,p.total_dimensions,p.per_attempt,
                p.per_root,p.max_reply_depth,p.max_concurrent,p.issued_at,p.expires_at
         FROM mailbox_allocations a JOIN mailbox_policy_versions p
           ON (p.tenant_id,p.recipient_role,p.policy_version)=
              (a.tenant_id,a.recipient_role,a.policy_version)
         WHERE a.tenant_id=$1 AND a.recipient_role=$2 FOR UPDATE OF a",
    )
    .bind(&tenant)
    .bind(&recipient)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(policy) = policy else {
        return refused(Refusal::Disabled);
    };
    let root: Option<Root> = sqlx::query_as(
        "SELECT r.founder_role,p.per_root,p.max_reply_depth,p.max_concurrent,
                r.issued_at,r.expires_at
         FROM mailbox_roots r JOIN mailbox_policy_versions p
           ON (p.tenant_id,p.recipient_role,p.policy_version)=
              (r.tenant_id,r.founder_role,r.policy_version)
         JOIN role_messages origin
           ON (origin.tenant_id,origin.message_id,origin.recipient_role)=
              (r.tenant_id,r.root_message_id,r.founder_role)
         JOIN agent_roles origin_sender
           ON (origin_sender.tenant_id,origin_sender.role_id)=(origin.tenant_id,origin.sender_id)
         WHERE r.tenant_id=$1 AND r.root_message_id=$2 AND p.enabled
           AND origin.kind<>'reply' AND origin.reply_to IS NULL FOR UPDATE OF r",
    )
    .bind(&tenant)
    .bind(&root_id)
    .fetch_optional(&mut **tx)
    .await?;
    let new_root = root.is_none();
    let root = match root {
        Some(root) => root,
        None if may_found_root => Root {
            founder_role: recipient.clone(),
            per_root: policy.per_root.clone(),
            max_reply_depth: policy.max_reply_depth,
            max_concurrent: policy.max_concurrent,
            issued_at: policy.issued_at,
            expires_at: policy.expires_at,
        },
        None => return refused(Refusal::Ineligible),
    };
    // Root-before-all-sources; actual lineage is read in a separate statement
    // AFTER every source wait. The result is data, not a replacement for any
    // live authority/source/window/headroom gate below.
    let derived = if let Some(path) = path {
        let Some(derived) = path.lock_and_derive_in_tx(tx, request.tenant).await? else {
            return refused(Refusal::Ineligible);
        };
        Some(derived)
    } else {
        None
    };
    // Explicit input-before-logical order, shared by later completion paths.
    let input: Option<Input> = sqlx::query_as(
        "SELECT m.sender_id,m.kind,m.reply_to,m.created_at,m.expires_at,m.acknowledged_at,
                sha256(convert_to(m.body,'UTF8')) AS body_hash,l.root_message_id,l.input_depth,
                parent.root_message_id AS parent_root,parent.input_depth AS parent_depth
         FROM role_messages m LEFT JOIN mailbox_message_lineage l
           ON (l.tenant_id,l.message_id,l.recipient_role)=(m.tenant_id,m.message_id,m.recipient_role)
         LEFT JOIN mailbox_message_lineage parent
           ON parent.tenant_id=m.tenant_id AND parent.message_id=m.reply_to
         WHERE m.tenant_id=$1 AND m.message_id=$2 AND m.recipient_role=$3 FOR UPDATE OF m",
    )
    .bind(&tenant)
    .bind(request.input.as_str())
    .bind(&recipient)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(mut input) = input else {
        return refused(Refusal::Ineligible);
    };
    let admitted: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT admitted_at FROM mailbox_handlings
         WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3 FOR UPDATE",
    )
    .bind(&tenant)
    .bind(request.input.as_str())
    .bind(&recipient)
    .fetch_optional(&mut **tx)
    .await?;
    let admitted = admitted
        .map(|at| crate::db::decode_utc_timestamp(at, "admitted_at"))
        .transpose()?;
    if admitted.is_none() && admission == Admission::Existing {
        return refused(Refusal::Ineligible);
    }
    let new_lineage = input.root_message_id.is_none();
    if new_lineage {
        if admission != Admission::Derive {
            return refused(Refusal::Ineligible);
        }
        input.input_depth = if new_root {
            Some(0)
        } else if input.kind == "reply" {
            let Some(derived) = &derived else {
                return refused(Refusal::Ineligible);
            };
            // These virtual parent fields were derived from retained actual
            // source rows. Their missing lineage will be written only if ALL
            // gates succeed, never from a caller's ancestry assertion.
            input.parent_root = Some(root_id.clone());
            input.parent_depth = derived.parent_depth;
            derived.input_depth
        } else {
            return refused(Refusal::Ineligible);
        };
        input.root_message_id = Some(root_id.clone());
    }
    if input.root_message_id.as_deref() != Some(root_id.as_str()) {
        return refused(Refusal::Ineligible);
    }
    if let Some(stored) = existing(tx, request).await? {
        return Ok(Outcome::Existing(stored));
    }
    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM mailbox_commands
         WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3)",
    )
    .bind(&tenant)
    .bind(request.input.as_str())
    .bind(&recipient)
    .fetch_one(&mut **tx)
    .await?;
    if already {
        return refused(Refusal::AlreadyAdmitted);
    }
    // An old admission missing its physical command is incomplete history,
    // never a reason for the deriving entry to reconstruct a fresh attempt.
    if admission == Admission::Derive
        && (admitted.is_some() || (!new_root && input.input_depth == Some(0)))
    {
        return refused(Refusal::Ineligible);
    }
    let policy_issued_at = crate::db::decode_utc_timestamp(policy.issued_at, "issued_at")?;
    let policy_expires_at = crate::db::decode_utc_timestamp(policy.expires_at, "expires_at")?;
    let root_issued_at = crate::db::decode_utc_timestamp(root.issued_at, "issued_at")?;
    let root_expires_at = crate::db::decode_utc_timestamp(root.expires_at, "expires_at")?;
    let input_created_at = crate::db::decode_utc_timestamp(input.created_at, "created_at")?;
    let input_expires_at = crate::db::decode_utc_timestamp(input.expires_at, "expires_at")?;
    let (root_issued_at, root_expires_at) = if new_root {
        (
            root_issued_at.max(input_created_at),
            root_expires_at.min(input_expires_at),
        )
    } else {
        (root_issued_at, root_expires_at)
    };
    let total = resources(policy.total_dimensions)?;
    let held = resources(policy.per_attempt)?;
    let root_cap = resources(root.per_root)?;
    if policy.policy_version <= 0 || held.calls == 0 || held.wall_clock_seconds == 0 {
        return Err(invalid_storage());
    }
    let depth_limit = u32::try_from(root.max_reply_depth).map_err(|_| invalid_storage())?;
    let recipient_slots = slot_limit(policy.max_concurrent)?;
    let root_slots = slot_limit(root.max_concurrent)?;
    // Shared order: recipient allocation/root/sources/logical rows BEFORE the
    // tenant breaker, compatible with thread ceiling→breaker. Keep this ACTUAL
    // lock before sampling the final advancing authority/source/window instant.
    crate::budget::prelock_spend_breaker_in_tx(tx, &tenant).await?;
    let totals = match ledger::totals(tx, &tenant, &recipient, &root_id).await {
        Ok(totals) => Some(totals),
        Err(ledger::Failure::Overflow(_)) => None,
        Err(ledger::Failure::Storage(error)) => return Err(error),
    };
    let at = UtcTimestamp::from(authority::transaction::database_now_in_tx(tx).await?);
    let principal = GrantSubject::Role(request.recipient);
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(&principal),
        principal,
        delegation: None,
        action: GrantAction::MessageHandle,
        target: ResourceTarget::Tenant {
            tenant_id: request.tenant,
        },
    };
    let record_id = match authority::authorize_in_tx(&mut **tx, &authz, at.into()).await? {
        AuthorizationOutcome::Allowed { record_id, .. } => record_id,
        AuthorizationOutcome::Denied { reason, record_id } => {
            crate::telemetry::metrics().incr("authorization_denials");
            return refused(Refusal::Authorization { reason, record_id });
        }
    };
    let Some(totals) = totals else {
        return refused(Refusal::ArithmeticOverflow);
    };
    if !policy.enabled {
        return refused(Refusal::Disabled);
    }
    if at < policy_issued_at
        || at >= policy_expires_at
        || at < root_issued_at
        || at >= root_expires_at
        || at < input_created_at
        || at >= input_expires_at
        || admitted.is_some_and(|admitted| at < admitted)
        || request.not_after <= at
    {
        return refused(Refusal::WindowClosed);
    }
    if input.acknowledged_at.is_some() {
        return refused(Refusal::InputAcknowledged);
    }
    let depth = input
        .input_depth
        .and_then(|depth| u32::try_from(depth).ok());
    if !lineage_matches(&input, &root_id, request.input.as_str())
        || depth
            .and_then(|depth| depth.checked_add(1))
            .is_none_or(|next| next > depth_limit)
        || (depth == Some(0) && root.founder_role != recipient)
    {
        return refused(Refusal::DepthStopped);
    }
    if serde_json::from_value::<MailboxMessageKind>(Value::String(input.kind)).is_err()
        || input.sender_id.parse::<AgentRoleId>().is_err()
        || !crate::messages::recipient_in_tenant(tx, &tenant, &input.sender_id).await?
    {
        return refused(Refusal::Ineligible);
    }
    if authority::role_retired(tx, &input.sender_id).await? {
        return refused(Refusal::Retired);
    }
    if crate::messages::refuses(tx, &tenant, &recipient, &input.sender_id).await? {
        return refused(Refusal::SenderRefused);
    }
    if totals.recipient_open >= recipient_slots {
        return refused(Refusal::NoSlot(Scope::Recipient));
    }
    if totals.root_open >= root_slots {
        return refused(Refusal::NoSlot(Scope::Root));
    }
    for (used, ceiling, scope) in [
        (totals.recipient, total, Scope::Recipient),
        (totals.root, root_cap, Scope::Root),
    ] {
        let Ok(projected) = used.dimensions().add(&held.dimensions()) else {
            return refused(Refusal::ArithmeticOverflow);
        };
        if !ceiling.dimensions().covers(&projected) {
            return refused(Refusal::NoHeadroom(scope));
        }
    }
    // This fresh selection already authorized above. Read its actual parent
    // windows only to RESTRICT expiry; an old/copied audit is never authorization.
    let authority_expires: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT LEAST(g.expires_at,b.expires_at) FROM authorization_records r
         JOIN authority_grants g ON g.grant_id=r.grant_id AND g.tenant_id=r.tenant_id
         JOIN enrollment_boundaries b ON b.boundary_id=g.boundary_id AND b.tenant_id=g.tenant_id
         WHERE r.record_id=$1 AND r.tenant_id=$2 AND r.boundary_id=b.boundary_id
           AND r.action=$3 AND r.decision='allowed'",
    )
    .bind(&record_id)
    .bind(&tenant)
    .bind(GrantAction::MessageHandle.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    let authority_expires_at = crate::db::decode_utc_timestamp(
        authority_expires.ok_or_else(invalid_storage)?,
        "authority expiry",
    )?;
    let expires = [
        request.not_after,
        input_expires_at,
        root_expires_at,
        policy_expires_at,
        authority_expires_at,
    ]
    .into_iter()
    .min()
    .ok_or_else(invalid_storage)?;
    if expires <= at {
        return refused(Refusal::WindowClosed);
    }
    // Same retained latch: no further primary-domain waits. Only an otherwise
    // eligible finite next envelope can trip the shared breaker. Logical refusal
    // may commit its latch; actual storage failure requires whole caller rollback.
    if let Err(error) = crate::budget::check_spend_breaker_detailed_in_tx(
        &mut **tx,
        &tenant,
        &held.dimensions(),
        at.into(),
    )
    .await
    {
        return match error {
            crate::budget::SpendError::Storage(error) => Err(error),
            crate::budget::SpendError::Unavailable { detail } => {
                refused(Refusal::SpendBreaker { reason: detail })
            }
        };
    }
    // No admission row is written until every live gate/headroom check passes.
    // A collision after this point makes the entire composition roll back.
    if new_root {
        let inserted: Option<String> = sqlx::query_scalar(
            "INSERT INTO mailbox_roots
             (tenant_id,root_message_id,founder_role,policy_version,issued_at,expires_at,authz_ref,created_at)
             VALUES($1,$2,$3,$4,$5,$6,$7,$5)
             ON CONFLICT DO NOTHING RETURNING root_message_id",
        )
        .bind(&tenant).bind(&root_id).bind(&recipient).bind(policy.policy_version)
        .bind(crate::db::encode_utc_timestamp(at)?)
        .bind(crate::db::encode_utc_timestamp(root_expires_at)?)
        .bind(&record_id)
        .fetch_optional(&mut **tx).await?;
        if inserted.is_none() {
            return Ok(Outcome::Collision);
        }
    }
    if let Some(derived) = &derived {
        for parent in derived
            .missing
            .iter()
            .filter(|parent| parent.message_id != request.input.as_str())
        {
            let inserted: Option<String> = sqlx::query_scalar(
                "INSERT INTO mailbox_message_lineage
                 (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at)
                 SELECT tenant_id,message_id,recipient_role,$4,$5,created_at
                 FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND recipient_role=$3
                 ON CONFLICT DO NOTHING RETURNING message_id",
            )
            .bind(&tenant)
            .bind(&parent.message_id)
            .bind(&parent.recipient_role)
            .bind(&root_id)
            .bind(parent.input_depth)
            .fetch_optional(&mut **tx)
            .await?;
            if inserted.is_none() {
                return Ok(Outcome::Collision);
            }
        }
    }
    if new_lineage {
        let inserted: Option<String> = sqlx::query_scalar(
            "INSERT INTO mailbox_message_lineage
             (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at)
             VALUES($1,$2,$3,$4,$5,$6)
             ON CONFLICT DO NOTHING RETURNING message_id",
        )
        .bind(&tenant)
        .bind(request.input.as_str())
        .bind(&recipient)
        .bind(&root_id)
        .bind(input.input_depth.ok_or_else(invalid_storage)?)
        .bind(crate::db::encode_utc_timestamp(at)?)
        .fetch_optional(&mut **tx)
        .await?;
        if inserted.is_none() {
            return Ok(Outcome::Collision);
        }
    }
    if admitted.is_none() {
        let inserted: Option<String> = sqlx::query_scalar(
            "INSERT INTO mailbox_handlings
             (tenant_id,input_message_id,recipient_role,initial_authz_ref,admitted_at)
             VALUES($1,$2,$3,$4,$5)
             ON CONFLICT DO NOTHING RETURNING input_message_id",
        )
        .bind(&tenant)
        .bind(request.input.as_str())
        .bind(&recipient)
        .bind(&record_id)
        .bind(crate::db::encode_utc_timestamp(at)?)
        .fetch_optional(&mut **tx)
        .await?;
        if inserted.is_none() {
            return Ok(Outcome::Collision);
        }
    }
    let reservation = MailboxReservationId::new().to_string();
    let command = request.command.to_string();
    let inserted: Option<String> = sqlx::query_scalar(
        "INSERT INTO mailbox_commands
         (command_id,tenant_id,input_message_id,recipient_role,policy_version,authz_ref,
          node_id,lease_epoch,reservation_id,held,input_body_sha256,issued_at,expires_at)
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
         ON CONFLICT DO NOTHING RETURNING command_id",
    )
    .bind(&command)
    .bind(&tenant)
    .bind(request.input.as_str())
    .bind(&recipient)
    .bind(policy.policy_version)
    .bind(&record_id)
    .bind(request.node.to_string())
    .bind(request.lease_epoch)
    .bind(&reservation)
    .bind(sqlx::types::Json(held))
    .bind(input.body_hash)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .bind(crate::db::encode_utc_timestamp(expires)?)
    .fetch_optional(&mut **tx)
    .await?;
    if inserted.is_none() {
        return Ok(Outcome::Collision);
    }
    sqlx::query(
        "INSERT INTO mailbox_command_accounting(command_id,tenant_id,recorded_at,state)
         VALUES($1,$2,$3,'reserved')",
    )
    .bind(&command)
    .bind(&tenant)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .execute(&mut **tx)
    .await?;
    // Return the database representation, including its timestamp precision,
    // so the provisional result equals subsequent original-command readback.
    let stored = existing(tx, request).await?.ok_or_else(invalid_storage)?;
    Ok(Outcome::Reserved(stored))
}

#[cfg(test)]
use crate::pg_test_support;

#[cfg(test)]
pub(crate) mod tests;
