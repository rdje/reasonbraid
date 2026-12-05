//! Non-owning original claim receipt DATA with required represented history.
//! Shared by prepared admission factories; no BODY or new execution object.
use super::{
    first::Offer, handle_in_caller, original_empty, request_context_in_caller,
    AuthorizationOutcome, Empty, Error, MailboxCaller, Request,
};
use crate::NodeChannelState;
use reasonbraid_core::{AuthorizationRecordId, MailboxCommandId};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Missing,
    Empty(Empty),
    Offered(Offer),
    Denied { record_id: String, reason: String },
}

pub(in crate::mailbox) async fn current_handle(
    caller: &mut MailboxCaller<'_, '_>,
) -> Result<AuthorizationOutcome, Error> {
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
    let complete = super::history::is_complete_in_caller(
        caller,
        command,
        &super::history::Context {
            lease_epoch: previous.issuing_lease_epoch,
            authz_ref: &previous.authz_ref,
            exposed_at: previous.decided_at.into(),
        },
    )
    .await?;
    // History, including represented terminal children, can wait. Interpret its
    // DATA only after a fresh actual caller/H evaluation.
    match current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
    }
    if !complete {
        return Err(Error::Incomplete);
    }
    let record_id: AuthorizationRecordId =
        previous.authz_ref.parse().map_err(|_| Error::Incomplete)?;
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
