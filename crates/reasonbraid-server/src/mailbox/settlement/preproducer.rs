//! Current original-command checks only. No BODY, reservation, Node owner or
//! continuing permission can be recovered from the returned audit metadata.
use super::{lock_original_in_tx, report::publication, Scope};
use crate::{
    authority::{self, AuthorizationOutcome, CommandAuthz},
    mailbox::claim::{self, Error},
    node_channel::MailboxCaller,
    NodeChannelState,
};
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorizationRecordId, GrantAction, GrantSubject,
    MailboxCommandId, MailboxNoReplyReason, ResourceTarget, TenantId, UtcTimestamp,
};

/// An observation at checked_at, never a serializable producer capability.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Checked {
    pub command_id: MailboxCommandId,
    pub tenant_id: TenantId,
    pub recipient_role: AgentRoleId,
    pub node_id: String,
    pub lease_epoch: i64,
    pub checked_at: UtcTimestamp,
    pub handle_authz_ref: AuthorizationRecordId,
    pub send_authz_ref: AuthorizationRecordId,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Checked(Checked),
    Denied {
        action: GrantAction,
        record_id: String,
        reason: String,
    },
    NotFound,
    Closed,
    WindowClosed,
    Ineligible(MailboxNoReplyReason),
}

async fn authorize(
    caller: &mut MailboxCaller<'_, '_>,
    action: GrantAction,
    at: DateTime<Utc>,
) -> Result<Result<AuthorizationRecordId, Outcome>, Error> {
    let principal = GrantSubject::Role(caller.route().role_id());
    let command = CommandAuthz {
        actor: actor_handle_for_subject(&principal),
        principal,
        delegation: None,
        action,
        target: ResourceTarget::Tenant {
            tenant_id: caller.route().tenant_id(),
        },
    };
    Ok(
        match authority::authorize_in_tx(&mut **caller.transaction()?, &command, at).await? {
            AuthorizationOutcome::Allowed { record_id, .. } => {
                Ok(record_id.parse().map_err(|_| Error::Incomplete)?)
            }
            AuthorizationOutcome::Denied { reason, record_id } => {
                crate::telemetry::metrics().incr("authorization_denials");
                Err(Outcome::Denied {
                    action,
                    record_id,
                    reason,
                })
            }
        },
    )
}

async fn in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    command: MailboxCommandId,
) -> Result<Outcome, Error> {
    // Refuse missing authority before probing original-command existence. These
    // audits are not carried forward as permission after lower history waits.
    let at = caller.revalidate().await?;
    for action in [GrantAction::MessageHandle, GrantAction::MessageSend] {
        if let Err(denied) = authorize(caller, action, at).await? {
            return Ok(denied);
        }
    }
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let scope = Scope {
        tenant,
        node: node.parse().map_err(|_| Error::Incomplete)?,
    };
    let source = {
        // Same order as completion, before any lower claim/report/answer locks.
        let mut locked = match lock_original_in_tx(caller.transaction()?, &scope, command).await? {
            Ok(locked) => locked,
            Err(super::Refusal::NotFound) => return Ok(Outcome::NotFound),
            Err(_) => return Err(Error::Incomplete),
        };
        if locked.route.recipient_role != role.to_string() {
            return Ok(Outcome::NotFound);
        }
        if !matches!(locked.current.state.as_str(), "offered" | "received") {
            return Ok(Outcome::Closed);
        }
        publication::Original::from_locked(tenant, &mut locked)
            .await
            .map_err(|error| match error {
                publication::Error::Storage(error) => Error::from(error),
                publication::Error::Guard(error) => Error::from(error),
                _ => Error::Incomplete,
            })?
            .ok_or(Error::Incomplete)?
    };
    if claim::history::command_in_caller(caller, command)
        .await?
        .is_none()
    {
        return Err(Error::Incomplete);
    }
    // All original locks/history waits have completed. Sample advancing SQL
    // time separately: a clock projection in a locking SELECT can predate wait.
    let at = caller.revalidate().await?;
    let handle_authz_ref = match authorize(caller, GrantAction::MessageHandle, at).await? {
        Ok(record) => record,
        Err(denied) => return Ok(denied),
    };
    let send_authz_ref = match authorize(caller, GrantAction::MessageSend, at).await? {
        Ok(record) => record,
        Err(denied) => return Ok(denied),
    };
    let at = UtcTimestamp::from(at);
    let (window, sender): (bool, String) = sqlx::query_as(
        "SELECT c.issued_at<=$4 AND $4<c.expires_at AND a.exposed_at<=$4,m.sender_id
         FROM mailbox_commands c JOIN mailbox_command_accounting a
           ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id)
         JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=
           (c.tenant_id,c.input_message_id,c.recipient_role)
         WHERE c.tenant_id=$1 AND c.command_id=$2 AND c.node_id=$3",
    )
    .bind(tenant.to_string())
    .bind(command.to_string())
    .bind(&node)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .fetch_one(&mut **caller.transaction()?)
    .await?;
    if !window {
        return Ok(Outcome::WindowClosed);
    }
    if authority::role_retired(&mut **caller.transaction()?, &sender).await? {
        return Ok(Outcome::Ineligible(MailboxNoReplyReason::RoleRetired));
    }
    if let Some(reason) = source.check_in_tx(caller.transaction()?, at).await? {
        return Ok(Outcome::Ineligible(reason));
    }
    // The enclosing runner also revalidates current caller after this callback
    // and retains original commit/uncertainty errors. No send or quota is run.
    Ok(Outcome::Checked(Checked {
        command_id: command,
        tenant_id: tenant,
        recipient_role: role,
        node_id: node,
        lease_epoch: caller.lease_epoch(),
        checked_at: at,
        handle_authz_ref,
        send_authz_ref,
    }))
}

/// Actual current credential/lease/scope and both own actions, for one original
/// command only. New same-node leases can carry this check; original history is
/// immutable. The result never authorizes another attempt or constructs custody.
pub(crate) async fn check(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    command: MailboxCommandId,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { in_caller(&mut caller, command).await })
        })
        .await
}
