//! Bounded original selection. Each successful no-offer probe must COMMIT
//! before another root; only the actual unused callback crosses that boundary.
use super::{
    empty_in_caller, first, handle_in_caller, replay, scan, sources, AuthorizationOutcome, Empty,
    Error, MailboxCaller, Request,
};
use crate::{
    mailbox::{pending::OriginalExposure, reservation},
    NodeChannelState,
};
use futures_util::future::BoxFuture;
use std::time::{Duration, Instant};

pub(crate) const MAX_PROBES: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome<T> {
    Original {
        receipt: first::Offer,
        value: T,
    },
    OfferedReplay(first::Offer),
    Empty {
        receipt: Empty,
        replayed: bool,
    },
    Denied {
        record_id: String,
        reason: String,
    },
    /// Not a completed once claim. Progress is DATA; a later request can resume.
    NotAdmitted {
        scanned: usize,
    },
}
enum Probe<T, F> {
    Complete(Outcome<T>),
    Continue { body: F, scanned: bool },
}

async fn probe<T, F>(
    caller: &mut MailboxCaller<'_, '_>,
    request: &Request,
    body: F,
) -> Result<Probe<T, F>, Error>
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
        replay::Outcome::Empty(receipt) => {
            return Ok(Probe::Complete(Outcome::Empty {
                receipt,
                replayed: true,
            }))
        }
        replay::Outcome::Offered(receipt) => {
            return Ok(Probe::Complete(Outcome::OfferedReplay(receipt)))
        }
        replay::Outcome::Denied { record_id, reason } => {
            return Ok(Probe::Complete(Outcome::Denied { record_id, reason }))
        }
    }
    let mut position = match scan::open(caller).await? {
        scan::Open::Opened(position) => position,
        scan::Open::Denied { record_id, reason } => {
            return Ok(Probe::Complete(Outcome::Denied { record_id, reason }))
        }
    };
    let after = position.cursor()?;
    let page = match sources::capture_in_caller(position.caller(), after.as_ref()).await? {
        sources::Outcome::Captured { page, .. } => page,
        sources::Outcome::Denied { record_id, reason } => {
            position.restore().await?;
            return Ok(Probe::Complete(Outcome::Denied { record_id, reason }));
        }
    };
    let Some(source) = page.sources.first() else {
        if after.is_some() {
            return match position.advance(None).await? {
                scan::Move::Moved(position) => {
                    position.finish();
                    Ok(Probe::Continue {
                        body,
                        scanned: false,
                    })
                }
                scan::Move::Denied { record_id, reason } => {
                    Ok(Probe::Complete(Outcome::Denied { record_id, reason }))
                }
            };
        }
        // No potential metadata is not an empty proof. Restore the hint, then
        // reuse the actual original empty service, including its raw live-mail
        // check. Unsupported/refused/already-handled live mail returns NonEmpty;
        // every error stops without selecting another source.
        position.restore().await?;
        return Ok(Probe::Complete(
            match empty_in_caller(caller, request).await? {
                super::Outcome::Empty { receipt, replayed } => Outcome::Empty { receipt, replayed },
                super::Outcome::Denied { record_id, reason } => {
                    Outcome::Denied { record_id, reason }
                }
            },
        ));
    };
    let next = page.first_cursor.as_ref().ok_or(Error::Incomplete)?;
    let mut position = match position.advance(Some(next)).await? {
        scan::Move::Moved(position) => position,
        scan::Move::Denied { record_id, reason } => {
            return Ok(Probe::Complete(Outcome::Denied { record_id, reason }))
        }
    };
    match first::attempt_in_caller(
        position.caller(),
        request,
        fingerprint,
        source,
        page.lease_expires_at,
        body,
    )
    .await?
    {
        first::Attempt::Original { receipt, value } => {
            position.finish();
            Ok(Probe::Complete(Outcome::Original { receipt, value }))
        }
        first::Attempt::Refused {
            reason: reservation::Refusal::Authorization { record_id, reason },
            ..
        } => {
            position.restore().await?;
            Ok(Probe::Complete(Outcome::Denied { record_id, reason }))
        }
        first::Attempt::Refused { body, .. } => {
            // Some structural refusals precede the reservation's H gate. No
            // stale earlier permission may commit this probe's cursor progress.
            let at = position.caller().revalidate().await?;
            match handle_in_caller(position.caller(), at).await? {
                AuthorizationOutcome::Allowed { .. } => {
                    position.finish();
                    Ok(Probe::Continue {
                        body,
                        scanned: true,
                    })
                }
                AuthorizationOutcome::Denied { record_id, reason } => {
                    position.restore().await?;
                    Ok(Probe::Complete(Outcome::Denied { record_id, reason }))
                }
            }
        }
    }
}

/// Prepared private RequestId-only selection. No BODY/provider/channel9 surface.
/// One request deadline covers all route/guard/domain/commit waits. Only confirmed
/// successful probe results permit continuation; any error/unknown commit stops.
pub(crate) async fn admit<T, F>(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
    mut body: F,
) -> Result<Outcome<T>, Error>
where
    T: Send,
    F: for<'scope, 'connection> FnOnce(
            OriginalExposure<'scope, 'connection>,
        ) -> BoxFuture<'scope, Result<T, Error>>
        + Send
        + 'static,
{
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut scanned = 0;
    for _ in 0..MAX_PROBES {
        let request = request.clone();
        // The actual F is returned only by a committed known no-offer probe.
        // No saved metadata, retry flag or reconstructed closure supplies it.
        match state
            .with_mailbox_caller_before(node, token, epoch, deadline, move |mut caller| {
                Box::pin(async move { probe(&mut caller, &request, body).await })
            })
            .await?
        {
            Probe::Complete(outcome) => return Ok(outcome),
            Probe::Continue {
                body: unused,
                scanned: attempted,
            } => {
                body = unused;
                scanned += usize::from(attempted);
            }
        }
    }
    Ok(Outcome::NotAdmitted { scanned })
}
