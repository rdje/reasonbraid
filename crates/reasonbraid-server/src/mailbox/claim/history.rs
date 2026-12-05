//! Shared original command/history DATA. No current Handle or receipt permit.
//! The caller revalidates actual identity/permission after every possible wait.
use super::{original_authorization_valid, Error, MailboxCaller, Request};
use crate::authority;
use reasonbraid_core::{
    AuthorizationRecordId, MailboxCommandId, MailboxReservationId, RequestId, UtcTimestamp,
};
use sqlx::{postgres::PgRow, Row};
use time::OffsetDateTime;

/// Original claim correlation, read from immutable history, never a current epoch.
pub(in crate::mailbox) struct Context<'a> {
    pub lease_epoch: i64,
    pub authz_ref: &'a str,
    pub exposed_at: UtcTimestamp,
}

struct Original {
    authz_ref: String,
    reservation_id: String,
    issued_at: UtcTimestamp,
    state: Option<String>,
    exposed_at: Option<UtcTimestamp>,
    original_valid: bool,
    accounting_valid: bool,
    binding_valid: bool,
}

impl sqlx::FromRow<'_, PgRow> for Original {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let exposed_at = row
            .try_get::<Option<OffsetDateTime>, _>("exposed_at")?
            .map(|at| crate::db::decode_utc_timestamp(at, "exposed_at"))
            .transpose()?;
        Ok(Self {
            authz_ref: row.try_get("authz_ref")?,
            reservation_id: row.try_get("reservation_id")?,
            issued_at: crate::db::decode_utc_timestamp(row.try_get("issued_at")?, "issued_at")?,
            state: row.try_get("state")?,
            exposed_at,
            original_valid: row.try_get("original_valid")?,
            accounting_valid: row.try_get("accounting_valid")?,
            binding_valid: row.try_get("binding_valid")?,
        })
    }
}

/// Includes original source/root/captured policy, audit, local binding and
/// represented terminal children. False means incomplete; no history is repaired.
/// Neither expiry nor current H is inferred from these historical predicates.
pub(in crate::mailbox) async fn is_complete_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    command: MailboxCommandId,
    context: &Context<'_>,
) -> Result<bool, Error> {
    let tenant = caller.route().tenant_id();
    let recipient = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    // All source text stays in PostgreSQL; only a digest comparison comes back.
    // LEFT JOINs preserve an incomplete original instead of hiding missing data.
    let original:Option<Original>=sqlx::query_as(
        "SELECT c.authz_ref,c.reservation_id,c.issued_at,a.state,a.exposed_at,
          COALESCE(m.message_id IS NOT NULL AND sender.role_id IS NOT NULL
            AND h.input_message_id IS NOT NULL AND l.message_id IS NOT NULL
            AND r.root_message_id IS NOT NULL AND root_source.message_id IS NOT NULL
            AND p.policy_version IS NOT NULL AND rp.policy_version IS NOT NULL
            AND m.kind IN ('question','bug_report','feature_request','reply','other')
            AND c.input_body_sha256=sha256(convert_to(m.body,'UTF8'))
            AND c.issued_at>=m.created_at AND c.expires_at<=m.expires_at
            AND c.issued_at>=h.admitted_at AND h.initial_authz_ref=c.authz_ref
            AND c.issued_at>=r.issued_at AND c.expires_at<=r.expires_at
            AND r.issued_at>=root_source.created_at AND r.expires_at<=root_source.expires_at
            AND r.issued_at>=rp.issued_at AND r.expires_at<=rp.expires_at
            AND c.issued_at>=p.issued_at AND c.expires_at<=p.expires_at
            AND l.input_depth IS NOT NULL AND l.input_depth<rp.max_reply_depth
            AND mailbox_resources_cover(rp.per_root,c.held)
            AND mailbox_resources_cover(p.per_attempt,c.held),FALSE) AS original_valid,
          COALESCE(mailbox_accounting_row_valid(a,c),FALSE) AS accounting_valid,
          COALESCE(b.command_id IS NOT NULL AND local_node.node_id IS NOT NULL
            AND b.node_id=c.node_id AND b.lease_epoch=c.lease_epoch
            AND b.bound_at=$6 AND b.bound_at=a.exposed_at
            AND b.bound_at>=c.issued_at AND b.bound_at<c.expires_at,FALSE) AS binding_valid
         FROM mailbox_commands c
         LEFT JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
         LEFT JOIN mailbox_local_bindings b ON (b.tenant_id,b.command_id)=(c.tenant_id,c.command_id)
         LEFT JOIN nodes local_node ON (local_node.tenant_id,local_node.node_id)=(b.tenant_id,b.node_id)
         LEFT JOIN mailbox_handlings h ON (h.tenant_id,h.input_message_id,h.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         LEFT JOIN agent_roles sender ON (sender.tenant_id,sender.role_id)=(m.tenant_id,m.sender_id)
         LEFT JOIN mailbox_roots r ON (r.tenant_id,r.root_message_id)=(l.tenant_id,l.root_message_id)
         LEFT JOIN role_messages root_source ON (root_source.tenant_id,root_source.message_id,root_source.recipient_role)=(r.tenant_id,r.root_message_id,r.founder_role)
         LEFT JOIN mailbox_policy_versions p ON (p.tenant_id,p.recipient_role,p.policy_version)=(c.tenant_id,c.recipient_role,c.policy_version)
         LEFT JOIN mailbox_policy_versions rp ON (rp.tenant_id,rp.recipient_role,rp.policy_version)=(r.tenant_id,r.founder_role,r.policy_version)
         WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.recipient_role=$3 AND c.node_id=$4 AND c.lease_epoch=$5",
    ).bind(tenant.to_string()).bind(command.to_string()).bind(recipient.to_string())
        .bind(&node).bind(context.lease_epoch)
        .bind(crate::db::encode_utc_timestamp(context.exposed_at)?)
        .fetch_optional(&mut **caller.transaction()?).await?;
    let record_id: AuthorizationRecordId = match context.authz_ref.parse() {
        Ok(record_id) => record_id,
        Err(_) => return Ok(false),
    };
    let record = authority::load_tenant_authorization_record_in_tx(
        &mut **caller.transaction()?,
        tenant,
        record_id,
    )
    .await?;
    let (Some(original), Some(record)) = (original, record) else {
        return Ok(false);
    };
    if !original.original_valid
        || !original.accounting_valid
        || !original.binding_valid
        || original.authz_ref != context.authz_ref
        || original.exposed_at != Some(context.exposed_at)
        || !original_authorization_valid(&record, record_id, tenant, recipient, original.issued_at)
    {
        return Ok(false);
    }
    if original
        .reservation_id
        .parse::<MailboxReservationId>()
        .is_err()
    {
        return Ok(false);
    }
    match original.state.as_deref() {
        Some("offered" | "received") => (),
        Some("outcome_unknown" | "answered" | "closed_no_reply") => {
            let complete = crate::mailbox::settlement::report::history::is_complete_in_tx(
                caller.transaction()?,
                tenant,
                &node,
                command,
            )
            .await?;
            if !complete {
                return Ok(false);
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub(in crate::mailbox) struct OriginalClaim {
    request_id: String,
    issuing_lease_epoch: i64,
    channel_version: i64,
    request_fingerprint: Vec<u8>,
    pub authz_ref: String,
    decided_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for OriginalClaim {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            request_id: row.try_get("request_id")?,
            issuing_lease_epoch: row.try_get("issuing_lease_epoch")?,
            channel_version: row.try_get("channel_version")?,
            request_fingerprint: row.try_get("request_fingerprint")?,
            authz_ref: row.try_get("authz_ref")?,
            decided_at: crate::db::decode_utc_timestamp(row.try_get("decided_at")?, "decided_at")?,
        })
    }
}

/// Original claim/history DATA for transport/report readers. Call only after
/// retaining accounting in the service's existing lock order. The returned
/// snapshot grants no permission; revalidate the actual caller after all waits.
pub(in crate::mailbox) async fn command_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    command: MailboxCommandId,
) -> Result<Option<OriginalClaim>, Error> {
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let original: Option<OriginalClaim> = sqlx::query_as(
        "SELECT r.request_id,r.issuing_lease_epoch,r.channel_version,
                r.request_fingerprint,r.authz_ref,r.decided_at
         FROM mailbox_commands c JOIN mailbox_claim_receipts r
           ON (r.tenant_id,r.command_id,r.recipient_role,r.node_id,r.issuing_lease_epoch)=
              (c.tenant_id,c.command_id,c.recipient_role,c.node_id,c.lease_epoch)
         WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.recipient_role=$3
           AND c.node_id=$4 AND r.result='offered' FOR SHARE OF r",
    )
    .bind(tenant.to_string())
    .bind(command.to_string())
    .bind(role.to_string())
    .bind(&node)
    .fetch_optional(&mut **caller.transaction()?)
    .await?;
    let Some(original) = original else {
        return Ok(None);
    };
    let complete = {
        let request = original.request_id.parse::<RequestId>().ok();
        let fingerprint_matches = if let Some(request_id) = request {
            super::fingerprint_for_epoch(
                caller,
                &Request { request_id },
                original.issuing_lease_epoch,
            )? == original.request_fingerprint
        } else {
            false
        };
        original.channel_version == super::PREPARED_CHANNEL_VERSION
            && original.issuing_lease_epoch <= caller.lease_epoch()
            && fingerprint_matches
            && is_complete_in_caller(
                caller,
                command,
                &Context {
                    lease_epoch: original.issuing_lease_epoch,
                    authz_ref: &original.authz_ref,
                    exposed_at: original.decided_at,
                },
            )
            .await?
    };
    Ok(complete.then_some(original))
}

/// Original Empty DATA for historical inspection, independent of today's lease
/// epoch comparison used by admission. No accounting row exists for Empty.
pub(in crate::mailbox) async fn empty_for_request_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
) -> Result<Option<(super::Empty, i64)>, Error> {
    let tenant = caller.route().tenant_id().to_string();
    let role = caller.route().role_id().to_string();
    let node = caller.route().node_id().to_owned();
    let previous: Option<super::Previous> = sqlx::query_as(
        "SELECT node_id,issuing_lease_epoch,channel_version,request_fingerprint,
                authz_ref,result,command_id,decided_at FROM mailbox_claim_receipts
         WHERE tenant_id=$1 AND recipient_role=$2 AND node_id=$3 AND request_id=$4
         FOR SHARE",
    )
    .bind(tenant)
    .bind(role)
    .bind(node)
    .bind(request.request_id.to_string())
    .fetch_optional(&mut **caller.transaction()?)
    .await?;
    let Some(previous) = previous else {
        return Ok(None);
    };
    if previous.result != "empty"
        || previous.command_id.is_some()
        || previous.issuing_lease_epoch <= 0
        || previous.issuing_lease_epoch > caller.lease_epoch()
        || previous.channel_version != super::PREPARED_CHANNEL_VERSION
        || previous.request_fingerprint
            != super::fingerprint_for_epoch(caller, request, previous.issuing_lease_epoch)?
    {
        return Err(Error::Incomplete);
    }
    let receipt = super::original_empty(caller, request, &previous).await?;
    Ok(Some((receipt, previous.issuing_lease_epoch)))
}
