//! Prepared command-only transport bookkeeping, not a channel or BODY permit.
use super::{Outcome, Refusal, Scope};
use crate::{
    mailbox::claim::{history, Error},
    node_channel::MailboxCaller,
    NodeChannelState,
};
use reasonbraid_core::MailboxCommandId;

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
    let complete = history::command_in_caller(caller, command).await?.is_some();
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
