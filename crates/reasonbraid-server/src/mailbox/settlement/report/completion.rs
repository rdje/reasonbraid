//! Ordinary atomic completion; authenticated transport/host premises are external.

use super::super::{lock_original_in_tx, Disposition};
use super::{answered, publication, Context, Outcome, Refusal};
use crate::authority::{transaction::GuardError, GuardMode, TenantTransaction};
use crate::messages::SendError;
use reasonbraid_core::{
    GrantSubject, MailboxOutcome, MailboxReport, MAX_MAILBOX_REPORT_JSON_BYTES,
};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    Storage(sqlx::Error),
    Send(SendError),
    Publication(publication::Error),
    CallerBinding,
    RollbackRequired,
}
impl From<GuardError> for Error {
    fn from(value: GuardError) -> Self {
        Self::Guard(value)
    }
}
impl From<sqlx::Error> for Error {
    fn from(value: sqlx::Error) -> Self {
        Self::Storage(value)
    }
}
impl From<SendError> for Error {
    fn from(value: SendError) -> Self {
        Self::Send(value)
    }
}
impl From<publication::Error> for Error {
    fn from(value: publication::Error) -> Self {
        Self::Publication(value)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guard(error) => write!(f, "{error}"),
            Self::Storage(error) => write!(f, "{error}"),
            Self::Send(error) => write!(f, "{error:?}"),
            Self::Publication(error) => write!(f, "{error}"),
            Self::CallerBinding => f.write_str("ordinary completion caller binding differs"),
            Self::RollbackRequired => f.write_str(
                "whole ordinary completion requires rollback and original report reconciliation",
            ),
        }
    }
}

fn no_publication(outcome: Outcome) -> Result<Outcome, Error> {
    match outcome {
        Outcome::Collision => Err(Error::RollbackRequired),
        other => Ok(other),
    }
}

/// The caller supplies its ACTUAL independently authenticated role, never one
/// reconstructed from stored C IDs. Node credentials/current lease/original site
/// binding and actual host completion remain independently verified after waits
/// before commit by endpoint4/producer6. No input flag/DTO supplies that proof.
///
/// One actual guarded caller transaction owns all reply/quota/ACK/accounting/
/// receipt/answer effects. Error requires whole rollback; uncertain COMMIT stays
/// GuardError::Commit/CommitDeadline, not guessed rollback or new execution.
/// Reconcile the SAME durable report/event. This helper never owns pool/commit.
#[allow(dead_code)] // Controller exists privately; authenticated endpoint is later.
pub(crate) async fn complete_in_tx(
    transaction: &mut TenantTransaction<'_>,
    principal: &GrantSubject,
    context: &Context,
    report: &MailboxReport,
) -> Result<Outcome, Error> {
    if context.lease_epoch <= 0 || context.channel_version <= 0 {
        return Ok(Outcome::Refused(Refusal::InvalidContext));
    }
    crate::messages::send::handling::check_caller(transaction, context.scope.tenant, principal)
        .await?;
    let canonical = serde_json::to_string(report)
        .map_err(|_| sqlx::Error::Protocol("cannot encode original completion report".into()))?;
    if canonical.len() > MAX_MAILBOX_REPORT_JSON_BYTES {
        return Err(sqlx::Error::Protocol(
            "original completion report exceeds encoded bound".into(),
        )
        .into());
    }
    let fingerprint = Sha256::digest(canonical.as_bytes()).to_vec();
    let previous = {
        let tx = transaction.transaction(context.scope.tenant, GuardMode::Shared)?;
        let mut locked = match lock_original_in_tx(tx, &context.scope, report.command_id).await? {
            Ok(locked) => locked,
            Err(reason) => return Ok(Outcome::Refused(Refusal::Accounting(reason))),
        };
        if principal.id_string() != locked.route.recipient_role {
            return Err(Error::CallerBinding);
        }
        // First immutable receipt BEFORE any new publication/current gates.
        // Complete historical acceptance does not expire with today's policy.
        super::previous_in_tx(&mut locked, context, &canonical, &fingerprint).await?
    };
    if let Some(previous) = previous {
        return no_publication(previous);
    }

    if !matches!(report.outcome, MailboxOutcome::Answer { .. }) {
        let result = super::accept_in_tx(
            transaction.transaction(context.scope.tenant, GuardMode::Shared)?,
            context,
            report,
            Disposition::ReportOnly,
        )
        .await?;
        return no_publication(result);
    }
    match publication::publish_in_tx(transaction, principal, &context.scope, report).await? {
        publication::Outcome::Refused(reason) => {
            let result = super::accept_in_tx(
                transaction.transaction(context.scope.tenant, GuardMode::Shared)?,
                context,
                report,
                Disposition::CannotPublish(reason),
            )
            .await?;
            no_publication(result)
        }
        publication::Outcome::Incomplete => Err(Error::RollbackRequired),
        publication::Outcome::Published(published) => {
            let actual = Context {
                scope: super::super::Scope {
                    tenant: context.scope.tenant,
                    node: context.scope.node,
                },
                event: context.event,
                lease_epoch: context.lease_epoch,
                channel_version: context.channel_version,
                authz_ref: published.authz_ref,
            };
            let result = answered::accept_in_tx(
                transaction.transaction(context.scope.tenant, GuardMode::Shared)?,
                &actual,
                report,
                &published.message.message_id,
            )
            .await?;
            // An unrelated newly created proposal cannot survive an Existing or
            // refused/colliding terminal write. Source/root window races and
            // storage faults roll back; transport reconciles the original report.
            match result {
                Outcome::Recorded(receipt) => Ok(Outcome::Recorded(receipt)),
                _ => Err(Error::RollbackRequired),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
