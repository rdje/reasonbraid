//! First potential-source kernel only. NoAdmission is internal DATA, never an
//! Empty/terminal once result. Complete bounded selection remains a separate
//! composition; this kernel never moves to another root after lower locks.

use super::{
    handle_in_caller, replay, sources, AuthorizationOutcome, Empty, Error, MailboxCaller, Request,
    PREPARED_CHANNEL_VERSION,
};
use crate::{
    mailbox::{
        pending::{self, OriginalExposure, OriginalExposureOutcome, PendingOutcome},
        reservation,
    },
    NodeChannelState,
};
use chrono::{DateTime, Utc};
use futures_util::future::BoxFuture;
use reasonbraid_core::{AuthorizationRecordId, MailboxCommandId, RequestId, UtcTimestamp};

/// Confirmed caller result DATA only. This cannot reconstruct the live event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub request_id: RequestId,
    pub command_id: MailboxCommandId,
    pub authz_ref: AuthorizationRecordId,
    pub decided_at: UtcTimestamp,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoAdmission {
    NoPotentialSource,
    Refused {
        reason: reservation::Refusal,
        later_potential: bool,
    },
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome<T> {
    Original { receipt: Offer, value: T },
    OfferedReplay(Offer),
    EmptyReplay(Empty),
    Denied { record_id: String, reason: String },
    NotAdmitted(NoAdmission),
}

/// Only a logical refusal returns the actual unused callback. Errors propagate
/// out of the creating transaction; no caller may retry them as another source.
pub(super) enum Attempt<T, F> {
    Original {
        receipt: Offer,
        value: T,
    },
    Refused {
        reason: reservation::Refusal,
        body: F,
    },
}

async fn in_caller<T, F>(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
    body: F,
) -> Result<Outcome<T>, Error>
where
    T: Send,
    F: for<'scope, 'connection> FnOnce(
            OriginalExposure<'scope, 'connection>,
        ) -> BoxFuture<'scope, Result<T, Error>>
        + Send,
{
    let (fingerprint, original) = replay::in_caller(caller, request).await?;
    match original {
        replay::Outcome::Missing => (),
        replay::Outcome::Empty(receipt) => return Ok(Outcome::EmptyReplay(receipt)),
        replay::Outcome::Offered(receipt) => return Ok(Outcome::OfferedReplay(receipt)),
        replay::Outcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    let page = match sources::capture_in_caller(caller, None).await? {
        sources::Outcome::Captured { page, .. } => page,
        sources::Outcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    };
    let Some(source) = page.sources.first() else {
        return Ok(Outcome::NotAdmitted(NoAdmission::NoPotentialSource));
    };
    Ok(
        match attempt_in_caller(
            caller,
            request,
            fingerprint,
            source,
            page.lease_expires_at,
            body,
        )
        .await?
        {
            Attempt::Original { receipt, value } => Outcome::Original { receipt, value },
            Attempt::Refused { reason, .. } => Outcome::NotAdmitted(NoAdmission::Refused {
                reason,
                later_potential: page.sources.len() > 1 || page.has_more,
            }),
        },
    )
}

/// One actual candidate, never a second root while its lower locks are held.
/// Captured metadata restricts the request; only actual New creates the owner.
pub(super) async fn attempt_in_caller<T, F>(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
    fingerprint: Vec<u8>,
    source: &sources::Source,
    lease_expires_at: DateTime<Utc>,
    body: F,
) -> Result<Attempt<T, F>, Error>
where
    T: Send,
    F: for<'scope, 'connection> FnOnce(
            OriginalExposure<'scope, 'connection>,
        ) -> BoxFuture<'scope, Result<T, Error>>
        + Send,
{
    // This API has no source/tenant/Role/node/budget selectors. Every binding
    // comes from the actual original caller and its freshly captured SQL window.
    let tenant = caller.route().tenant_id();
    let recipient = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let epoch = caller.lease_epoch();
    let command = MailboxCommandId::new();
    let reservation = reservation::Request {
        tenant,
        recipient,
        input: &source.input,
        command,
        node: node.parse().map_err(|_| Error::Incomplete)?,
        lease_epoch: epoch,
        not_after: lease_expires_at,
    };
    let original = match pending::reserve_in_tx(caller.transaction()?, &reservation).await? {
        PendingOutcome::New(original) => original,
        PendingOutcome::Other(reservation::Outcome::Refused(reason)) => {
            // A refusal retains lower locks. Do not select another root here.
            return Ok(Attempt::Refused { reason, body });
        }
        PendingOutcome::Other(reservation::Outcome::Existing(_)) => return Err(Error::Incomplete),
        PendingOutcome::Other(reservation::Outcome::Collision) => return Err(Error::AdmissionRace),
        PendingOutcome::Other(reservation::Outcome::Reserved(_)) => return Err(Error::Incomplete),
    };
    let mut exposure = match original.expose_original().await? {
        OriginalExposureOutcome::Exposed(exposure) => exposure,
        // Whole caller rollback disposes this actual never-exposed reservation.
        OriginalExposureOutcome::WindowClosed(_) => return Err(Error::WindowClosed),
    };
    let stored = exposure.stored();
    if stored.tenant_id != tenant.to_string()
        || stored.recipient_role != recipient.to_string()
        || stored.input_message_id != source.input.as_str()
        || stored.command_id != command.to_string()
        || stored.node_id != node
        || stored.lease_epoch != epoch
    {
        return Err(Error::Incomplete);
    }
    let authz = stored.authz_ref.clone();
    let expires_at = UtcTimestamp::from(stored.expires_at);
    let receipt = Offer {
        request_id: request.request_id,
        command_id: command,
        authz_ref: authz.parse().map_err(|_| Error::Incomplete)?,
        decided_at: UtcTimestamp::from(exposure.exposed_at()),
    };
    // These rows are written only through the actual new exposure's creating
    // transaction. They are not repaired from prior command/receipt metadata.
    sqlx::query("INSERT INTO mailbox_local_bindings(command_id,tenant_id,node_id,lease_epoch,bound_at) VALUES($1,$2,$3,$4,$5)")
        .bind(command.to_string()).bind(tenant.to_string()).bind(&node).bind(epoch)
        .bind(crate::db::encode_utc_timestamp(receipt.decided_at)?)
        .execute(&mut **exposure.transaction()).await?;
    sqlx::query("INSERT INTO mailbox_claim_receipts(request_id,tenant_id,recipient_role,node_id,issuing_lease_epoch,channel_version,request_fingerprint,authz_ref,result,command_id,decided_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'offered',$9,$10)")
        .bind(request.request_id.to_string()).bind(tenant.to_string()).bind(recipient.to_string())
        .bind(node).bind(epoch).bind(PREPARED_CHANNEL_VERSION).bind(fingerprint)
        .bind(authz).bind(command.to_string()).bind(crate::db::encode_utc_timestamp(receipt.decided_at)?)
        .execute(&mut **exposure.transaction()).await?;
    let value = body(exposure).await?;
    // The server callback can wait while intrinsic authority or the original
    // immutable window expires. No provisional value may escape on that basis.
    // Errors roll back the whole original unit, including its cursor and audits;
    // never return a reference to a denial audit that will be rolled back.
    let at = caller.revalidate().await?;
    if !matches!(
        handle_in_caller(caller, at).await?,
        AuthorizationOutcome::Allowed { .. }
    ) {
        return Err(Error::AuthorizationChanged);
    }
    let at = UtcTimestamp::from(at);
    if at < receipt.decided_at || at >= expires_at {
        return Err(Error::WindowClosed);
    }
    Ok(Attempt::Original { receipt, value })
}

/// Prepared private single-candidate composition. Only the actual new event
/// enters the scoped callback; no transaction-borrowed owner can escape as T.
/// Callback performs same-transaction work only, with no transaction-control SQL
/// or external effects. Actual runner revalidates caller and confirms commit.
/// NoAdmission is NOT a completed once claim response and must not be mounted as
/// the final claim endpoint. BODY delivery and complete selection are separate.
pub(crate) async fn admit<T, F>(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
    body: F,
) -> Result<Outcome<T>, Error>
where
    T: Send,
    F: for<'scope, 'connection> FnOnce(
            OriginalExposure<'scope, 'connection>,
        ) -> BoxFuture<'scope, Result<T, Error>>
        + Send
        + 'static,
{
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { in_caller(&mut caller, &request, body).await })
        })
        .await
}
