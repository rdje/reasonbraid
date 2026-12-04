//! Historical request selector, never admission replay or a new execution owner.
use super::{claim, Error, Outcome as CommandOutcome, Snapshot};
use crate::{authority::AuthorizationOutcome, node_channel::MailboxCaller, NodeChannelState};
use chrono::{DateTime, Utc};
#[cfg(test)]
use reasonbraid_core::UtcTimestamp;
use reasonbraid_core::{AuthorizationRecordId, MailboxCommandId, RequestId};
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, schemars(rename = "MailboxHistoricalEmpty", deny_unknown_fields))]
pub(crate) struct HistoricalEmpty {
    pub request_id: RequestId,
    pub issuing_lease_epoch: i64,
    pub channel_version: i64,
    pub authz_ref: AuthorizationRecordId,
    #[cfg_attr(test, schemars(with = "UtcTimestamp"))]
    pub decided_at: DateTime<Utc>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) enum Outcome {
    Empty(HistoricalEmpty),
    Command(Box<Snapshot>),
    NotFound,
    Incomplete,
    Denied { record_id: String, reason: String },
}

pub(in crate::mailbox) async fn in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: &claim::Request,
) -> Result<Outcome, Error> {
    match claim::replay::current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason });
        }
    }
    let tenant = caller.route().tenant_id().to_string();
    let role = caller.route().role_id().to_string();
    let node = caller.route().node_id().to_owned();
    // This is an untrusted selector only. Offered inspection retains accounting
    // before claim history in the existing command inspector. Locking the claim
    // here first would reverse that service's established order.
    let selector: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT result,command_id FROM mailbox_claim_receipts
         WHERE tenant_id=$1 AND recipient_role=$2 AND node_id=$3 AND request_id=$4",
    )
    .bind(tenant)
    .bind(role)
    .bind(node)
    .bind(request.request_id.to_string())
    .fetch_optional(&mut **caller.transaction()?)
    .await?;
    let result = match selector {
        None => Ok(Outcome::NotFound),
        Some((result, None)) if result == "empty" => {
            match claim::history::empty_for_request_in_caller(caller, request).await {
                Ok(Some((receipt, issuing_lease_epoch))) => Ok(Outcome::Empty(HistoricalEmpty {
                    request_id: receipt.request_id,
                    issuing_lease_epoch,
                    channel_version: claim::PREPARED_CHANNEL_VERSION,
                    authz_ref: receipt.authz_ref,
                    decided_at: receipt.decided_at,
                })),
                Ok(None) => Ok(Outcome::Incomplete),
                Err(error) => Err(error),
            }
        }
        Some((result, Some(command))) if result == "offered" => {
            match command.parse::<MailboxCommandId>() {
                Ok(command) => match super::in_caller(caller, command).await? {
                    CommandOutcome::Found(snapshot)
                        if snapshot.request_id == request.request_id =>
                    {
                        Ok(Outcome::Command(snapshot))
                    }
                    CommandOutcome::Denied { record_id, reason } => {
                        return Ok(Outcome::Denied { record_id, reason });
                    }
                    _ => Ok(Outcome::Incomplete),
                },
                Err(_) => Ok(Outcome::Incomplete),
            }
        }
        _ => Ok(Outcome::Incomplete),
    };
    // Even an incomplete original audit/checksum is interpreted only after the
    // last actual caller/H check. Old issuance evidence is never current H.
    match claim::replay::current_handle(caller).await? {
        AuthorizationOutcome::Allowed { .. } => (),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason });
        }
    }
    match result {
        Err(Error::Incomplete) => Ok(Outcome::Incomplete),
        other => other,
    }
}

/// RequestId selects original DATA under the actual current session. This does
/// not relax the current-epoch checksum/conflict rules of any claim factory.
pub(crate) async fn inspect(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: claim::Request,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { in_caller(&mut caller, &request).await })
        })
        .await
}
