//! Non-owning original claim receipt DATA with required represented history.
//! Shared by prepared admission factories; no BODY or new execution object.
use super::{
    authority, first::Offer, handle_in_caller, original_authorization_valid, original_empty,
    request_context_in_caller, AuthorizationOutcome, Empty, Error, MailboxCaller, Request,
};
use crate::NodeChannelState;
use chrono::{DateTime, Utc};
use reasonbraid_core::{AuthorizationRecordId, MailboxCommandId, MailboxReservationId};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Missing,
    Empty(Empty),
    Offered(Offer),
    Denied { record_id: String, reason: String },
}

#[derive(sqlx::FromRow)]
struct Original {
    authz_ref: String,
    reservation_id: String,
    issued_at: DateTime<Utc>,
    state: Option<String>,
    exposed_at: Option<DateTime<Utc>>,
    original_valid: bool,
    accounting_valid: bool,
    binding_valid: bool,
}

async fn current_handle(caller: &mut MailboxCaller<'_, '_>) -> Result<AuthorizationOutcome, Error> {
    let at = caller.revalidate().await?;
    handle_in_caller(caller, at).await
}

pub(super) async fn in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
) -> Result<(Vec<u8>, Outcome), Error> {
    let (fingerprint, previous) = request_context_in_caller(caller, request).await?;
    let outcome = from_previous_in_caller(caller, request, previous).await?;
    Ok((fingerprint, outcome))
}

async fn from_previous_in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
    previous: Option<super::Previous>,
) -> Result<Outcome, Error> {
    match current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    let Some(previous) = previous else {
        return Ok(Outcome::Missing);
    };
    if previous.result == "empty" && previous.command_id.is_none() {
        let receipt = original_empty(caller, request, &previous).await?;
        return Ok(match current_handle(caller).await? {
            AuthorizationOutcome::Allowed { .. } => Outcome::Empty(receipt),
            AuthorizationOutcome::Denied { record_id, reason } => {
                Outcome::Denied { record_id, reason }
            }
        });
    }
    if previous.result != "offered" {
        return Err(Error::Incomplete);
    }
    let command: MailboxCommandId = previous
        .command_id
        .as_deref()
        .ok_or(Error::Incomplete)?
        .parse()
        .map_err(|_| Error::Incomplete)?;
    let tenant = caller.route().tenant_id();
    let recipient = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let epoch = caller.lease_epoch();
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
        .bind(&node).bind(epoch).bind(previous.decided_at)
        .fetch_optional(&mut **caller.transaction()?).await?;
    let record_id: AuthorizationRecordId =
        previous.authz_ref.parse().map_err(|_| Error::Incomplete)?;
    let record = authority::load_tenant_authorization_record_in_tx(
        &mut **caller.transaction()?,
        tenant,
        record_id,
    )
    .await?;
    // Interpret missing/invalid history only after the actual reads' waits and
    // the fresh caller/H gate. No earlier audit or row-valid flag supplies H.
    match current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    let original = original.ok_or(Error::Incomplete)?;
    let record = record.ok_or(Error::Incomplete)?;
    if !original.original_valid
        || !original.accounting_valid
        || !original.binding_valid
        || original.authz_ref != previous.authz_ref
        || original.exposed_at != Some(previous.decided_at)
        || !original_authorization_valid(&record, record_id, tenant, recipient, original.issued_at)
    {
        return Err(Error::Incomplete);
    }
    let _: MailboxReservationId = original
        .reservation_id
        .parse()
        .map_err(|_| Error::Incomplete)?;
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
            // Terminal children can wait AFTER the joined-history H gate.
            // Recheck the actual caller/H before interpreting their result.
            match current_handle(caller).await? {
                AuthorizationOutcome::Allowed { .. } => (),
                AuthorizationOutcome::Denied { record_id, reason } => {
                    return Ok(Outcome::Denied { record_id, reason })
                }
            }
            if !complete {
                return Err(Error::Incomplete);
            }
        }
        _ => return Err(Error::Incomplete),
    }
    Ok(Outcome::Offered(Offer {
        request_id: request.request_id,
        command_id: command,
        authz_ref: record_id,
        decided_at: previous.decided_at,
    }))
}

/// Prepared non-owning lookup using the same complete reader as admission.
pub(crate) async fn reconcile(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { Ok(in_caller(&mut caller, &request).await?.1) })
        })
        .await
}
