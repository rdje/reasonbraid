//! Prepared explicit correction through an actual current node/Role. Original
//! unknown execution and full holds remain unchanged; no host owner is made.
use super::super::guarded::Error;
use super::{Outcome, Refusal};
use crate::{
    mailbox::{claim, settlement},
    messages::send::adjudication,
    node_channel::MailboxCaller,
    NodeChannelState,
};
use reasonbraid_core::{AdministrativeReason, EventId, GrantSubject, MailboxCommandId};

/// Original report/correction identity and audit reason only. Actual caller,
/// tenant, node and represented Role are never selected by this payload.
pub(crate) struct Intent {
    pub report_event: EventId,
    pub correction: EventId,
    pub reason: AdministrativeReason,
}

async fn in_caller(caller: &mut MailboxCaller<'_, '_>, intent: Intent) -> Result<Outcome, Error> {
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let principal = GrantSubject::Role(role);
    let request = super::Request {
        tenant,
        principal: &principal,
        delegation: None,
        event: intent.report_event,
        correction: intent.correction,
        reason: &intent.reason,
    };
    // Check independent actual Admin+Send BEFORE target lookup. No new Handle
    // prerequisite for this explicit no-new-attempt operation. These are early
    // DATA only: the existing controller rechecks at its final post-quota instant.
    let permission = adjudication::check_permissions_in_tx(
        caller.tenant_transaction()?,
        tenant,
        &principal,
        None,
    )
    .await
    .map_err(super::Error::from)?;
    if !matches!(permission, adjudication::Permission::Allowed { .. }) {
        return Ok(
            super::permission_refusal(caller.tenant_transaction()?, &request, permission).await?,
        );
    }
    let command: Option<String> = sqlx::query_scalar(
        "SELECT c.command_id FROM mailbox_report_receipts r JOIN mailbox_commands c
           ON (c.tenant_id,c.command_id,c.recipient_role,c.node_id)=
              (r.tenant_id,r.command_id,r.recipient_role,r.node_id)
         WHERE r.tenant_id=$1 AND r.event_id=$2 AND c.recipient_role=$3
           AND c.node_id=$4 AND r.channel_version=$5",
    )
    .bind(tenant.to_string())
    .bind(intent.report_event.to_string())
    .bind(role.to_string())
    .bind(&node)
    .bind(claim::PREPARED_CHANNEL_VERSION)
    .fetch_optional(&mut **caller.transaction()?)
    .await?;
    let Some(command) = command else {
        return Ok(super::refuse_current(
            caller.tenant_transaction()?,
            &request,
            Refusal::NotFound,
        )
        .await?);
    };
    let command: MailboxCommandId = command.parse().map_err(|_| Error::Incomplete)?;
    let scope = settlement::Scope {
        tenant,
        node: node.parse().map_err(|_| Error::Incomplete)?,
    };
    {
        let locked =
            settlement::lock_original_in_tx(caller.transaction()?, &scope, command).await?;
        if locked.is_err() {
            return Ok(super::refuse_current(
                caller.tenant_transaction()?,
                &request,
                Refusal::Incomplete,
            )
            .await?);
        }
    }
    let original = claim::history::command_in_caller(caller, command).await?;
    caller.revalidate().await?;
    if original.is_none() {
        return Ok(super::refuse_current(
            caller.tenant_transaction()?,
            &request,
            Refusal::Incomplete,
        )
        .await?);
    }
    let result = super::publish_in_tx(caller.tenant_transaction()?, &request).await?;
    let complete = if matches!(result, Outcome::Published(_) | Outcome::Existing(_)) {
        claim::history::command_in_caller(caller, command)
            .await?
            .is_some()
    } else {
        true
    };
    caller.revalidate().await?;
    if !complete {
        return Err(Error::Incomplete);
    }
    Ok(result)
}

/// Direct actual node Role only; no actor/delegation, authority or accounting
/// selector in intent. The runner owns the actual context/commit uncertainty.
/// Parent controller owns current admin/Send, exact saved body and all effects.
pub(crate) async fn publish(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    intent: Intent,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { in_caller(&mut caller, intent).await })
        })
        .await
}
