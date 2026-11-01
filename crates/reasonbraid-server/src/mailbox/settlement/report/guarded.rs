//! Prepared current-caller reports: ordinary completion or conservative archive.
use super::{completion, Context, Outcome, Refusal};
use crate::{
    authority::transaction::GuardError,
    mailbox::{claim, settlement},
    node_channel::MailboxCaller,
    MailboxCallerError, NodeChannelState,
};
use reasonbraid_core::{EventId, GrantSubject, MailboxReport};

/// Original durable event/report intent only, with no tenant, Role, node,
/// reservation, charge selector or current-caller permission in the payload.
pub(crate) struct Request {
    pub event: EventId,
    pub report: MailboxReport,
}

#[derive(Debug)]
pub(crate) enum Error {
    Caller(MailboxCallerError),
    History(claim::Error),
    Incomplete,
    Completion(Box<completion::Error>),
    Correction(Box<super::correction::Error>),
    RollbackRequired,
}
impl From<MailboxCallerError> for Error {
    fn from(value: MailboxCallerError) -> Self {
        Self::Caller(value)
    }
}
impl From<GuardError> for Error {
    fn from(value: GuardError) -> Self {
        Self::Caller(value.into())
    }
}
impl From<sqlx::Error> for Error {
    fn from(value: sqlx::Error) -> Self {
        Self::Caller(value.into())
    }
}
impl From<claim::Error> for Error {
    fn from(value: claim::Error) -> Self {
        Self::History(value)
    }
}
impl From<completion::Error> for Error {
    fn from(value: completion::Error) -> Self {
        match value {
            completion::Error::Guard(error) => Self::Caller(error.into()),
            completion::Error::Storage(error) => Self::Caller(error.into()),
            completion::Error::RollbackRequired => Self::RollbackRequired,
            other => Self::Completion(Box::new(other)),
        }
    }
}
impl From<super::correction::Error> for Error {
    fn from(value: super::correction::Error) -> Self {
        match value {
            super::correction::Error::Guard(error) => Self::Caller(error.into()),
            super::correction::Error::Storage(error) => Self::Caller(error.into()),
            super::correction::Error::RollbackRequired => Self::RollbackRequired,
            other => Self::Correction(Box::new(other)),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Caller(error) => write!(f, "{error}"),
            Self::History(error) => write!(f, "{error}"),
            Self::Incomplete => f.write_str("original mailbox report history is incomplete"),
            Self::Completion(error) => write!(f, "{error}"),
            Self::Correction(error) => write!(f, "{error}"),
            Self::RollbackRequired => {
                f.write_str("whole original report requires rollback and reconciliation")
            }
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caller(error) => Some(error),
            Self::History(error) => Some(error),
            _ => None,
        }
    }
}

enum Acceptance {
    Ordinary,
    CompletionUncertain,
}

async fn in_caller(
    caller: &mut MailboxCaller<'_, '_>,
    request: Request,
    acceptance: Acceptance,
) -> Result<Outcome, Error> {
    let tenant = caller.route().tenant_id();
    let role = caller.route().role_id();
    let scope = settlement::Scope {
        tenant,
        node: caller
            .route()
            .node_id()
            .parse()
            .map_err(|_| Error::Incomplete)?,
    };
    // Retain allocation/root/source/logical/accounting in the existing terminal
    // order BEFORE lower claim/report/answer reads. No accounting-first shortcut.
    {
        let locked = match settlement::lock_original_in_tx(
            caller.transaction()?,
            &scope,
            request.report.command_id,
        )
        .await?
        {
            Ok(locked) => locked,
            Err(reason) => return Ok(Outcome::Refused(Refusal::Accounting(reason))),
        };
        if locked.route.recipient_role != role.to_string() {
            return Ok(Outcome::Refused(Refusal::Accounting(
                settlement::Refusal::NotFound,
            )));
        }
    }
    let original = claim::history::command_in_caller(caller, request.report.command_id).await?;
    caller.revalidate().await?;
    let Some(original) = original else {
        return Err(Error::Incomplete);
    };
    let context = Context {
        scope,
        event: request.event,
        lease_epoch: caller.lease_epoch(),
        channel_version: claim::PREPARED_CHANNEL_VERSION,
        authz_ref: original.authz_ref.parse().map_err(|_| Error::Incomplete)?,
    };
    let result = match acceptance {
        Acceptance::Ordinary => {
            let principal = GrantSubject::Role(role);
            completion::complete_in_tx(
                caller.tenant_transaction()?,
                &principal,
                &context,
                &request.report,
            )
            .await?
        }
        Acceptance::CompletionUncertain => {
            let result = super::accept_in_tx(
                caller.transaction()?,
                &context,
                &request.report,
                settlement::Disposition::CompletionUncertain,
            )
            .await?;
            // The lower immutable replay precedes disposition. A previously
            // known receipt cannot acknowledge a new uncertainty delivery mode.
            // Nothing here can downgrade known history or grant usage credit.
            if matches!(&result, Outcome::Recorded(receipt) | Outcome::Existing(receipt)
                if receipt.completion_status != "outcome_unknown")
            {
                return Err(Error::RollbackRequired);
            }
            result
        }
    };
    if matches!(result, Outcome::Collision) {
        return Err(Error::RollbackRequired);
    }
    let complete = if matches!(result, Outcome::Recorded(_) | Outcome::Existing(_)) {
        claim::history::command_in_caller(caller, request.report.command_id)
            .await?
            .is_some()
    } else {
        true
    };
    // Preserve accounting/receipt atomicity if identity or the actual current
    // lease expires during original/effect/terminal-child waits.
    caller.revalidate().await?;
    if !complete {
        return Err(Error::Incomplete);
    }
    Ok(result)
}

/// Current same-node replacement leases may carry the SAME durable event/report.
/// Original command/binding epoch and the first accepted receipt stay immutable.
/// The runner owns commit/rollback and retains uncertain-commit errors. Report
/// assertions establish no original host completion, provider usage or retry owner.
pub(crate) async fn accept(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { in_caller(&mut caller, request, Acceptance::Ordinary).await })
        })
        .await
}

/// Conservative delivery of an original report whose completion is uncertain.
/// The assertion can only retain full-held unknown, including saved Answer DATA.
/// It grants no reply, known charge, input ACK, completion proof or retry owner.
pub(crate) async fn archive_uncertain(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    request: Request,
) -> Result<Outcome, Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move {
                in_caller(&mut caller, request, Acceptance::CompletionUncertain).await
            })
        })
        .await
}
