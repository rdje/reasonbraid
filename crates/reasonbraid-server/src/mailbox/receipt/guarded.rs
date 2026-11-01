//! Prepared command-only transport bookkeeping, not a channel or BODY permit.
use super::{Outcome, Refusal, Scope};
use crate::{
    mailbox::claim::{self, history, Error, Request},
    node_channel::MailboxCaller,
    NodeChannelState,
};
use chrono::{DateTime, Utc};
use reasonbraid_core::{MailboxCommandId, RequestId};

#[derive(sqlx::FromRow)]
struct OriginalClaim {
    request_id: String,
    issuing_lease_epoch: i64,
    channel_version: i64,
    request_fingerprint: Vec<u8>,
    authz_ref: String,
    decided_at: DateTime<Utc>,
}

async fn in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    command: MailboxCommandId,
) -> Result<Outcome, Error> {
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let node = caller.route().node_id().to_owned();
    let scoped: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM mailbox_commands
         WHERE tenant_id=$1 AND command_id=$2 AND node_id=$3 AND recipient_role=$4)",
    )
    .bind(tenant.to_string())
    .bind(command.to_string())
    .bind(&node)
    .bind(role.to_string())
    .fetch_one(&mut **caller.transaction()?)
    .await?;
    if !scoped {
        return Ok(Outcome::Refused(Refusal::NotFound));
    }
    // Accounting must precede claim/report/answer locks. Any provisional first
    // timestamp is rolled back if later original history or actual caller fails.
    let result = super::record_in_tx(
        caller.transaction()?,
        &Scope {
            tenant,
            node: node.parse().map_err(|_| Error::Incomplete)?,
            command,
        },
    )
    .await?;
    if matches!(result, Outcome::Refused(_)) {
        return Ok(result);
    }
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
    let complete = match original {
        Some(original) => {
            let request = original.request_id.parse::<RequestId>().ok();
            let fingerprint_matches = if let Some(request_id) = request {
                claim::fingerprint_for_epoch(
                    caller,
                    &Request { request_id },
                    original.issuing_lease_epoch,
                )? == original.request_fingerprint
            } else {
                false
            };
            original.channel_version == claim::PREPARED_CHANNEL_VERSION
                && original.issuing_lease_epoch <= caller.lease_epoch()
                && fingerprint_matches
                && history::is_complete_in_caller(
                    caller,
                    command,
                    &history::Context {
                        lease_epoch: original.issuing_lease_epoch,
                        authz_ref: &original.authz_ref,
                        exposed_at: original.decided_at,
                    },
                )
                .await?
        }
        None => false,
    };
    // No original window upper bound: transport receipt can be late, and a
    // current replacement lease can carry it. Neither fact renews execution.
    // Validate after every history/accounting wait, before interpreting DATA.
    caller.revalidate().await?;
    if !complete {
        return Err(Error::Incomplete);
    }
    Ok(result)
}

/// Intent selects only the original command. Actual tenant/Role/node/current
/// lease come from the guarded runner; immutable issuing epoch stays history.
/// The runner commits or rolls back everything and preserves uncertain commits.
/// No input ACK, paid credit, retry owner, BODY or original host proof follows.
pub(crate) async fn record(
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
