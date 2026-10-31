//! Prepared original-only command delivery. No endpoint or host owner is made.
use super::{select, Error, Request};
use crate::NodeChannelState;
use reasonbraid_core::MailboxCommandData;

/// RequestId-only bounded original admission. Only Original contains command
/// BODY. Replays contain receipt DATA and never enter the original callback.
/// Actual caller/H/window checks and confirmed commit precede a successful return.
pub(crate) async fn admit(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
) -> Result<select::Outcome<MailboxCommandData>, Error> {
    select::admit(state, node, token, epoch, request, |original| {
        Box::pin(async move { original.into_command().await.map_err(Error::from) })
    })
    .await
}
