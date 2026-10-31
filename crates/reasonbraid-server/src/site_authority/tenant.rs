//! Site admission composed on the actual caller's retained tenant transaction.

use std::{future::Future, pin::Pin};

use reasonbraid_core::TenantId;

use super::*;
use crate::authority::{transaction::GuardError, GuardMode, TenantTransaction};

pub(crate) struct Request<'a> {
    pub tenant: TenantId,
    /// Actual caller-resolved subject; this value is not an identity credential.
    pub subject: &'a GrantSubject,
    pub action: Action,
    pub target: Value,
    pub reason: &'a Reason,
}

/// Domain facts for the final site audit, never a permission/ownership token.
pub(crate) enum Effect<T> {
    Applied(T),
    NoOp(T),
    // The native gate control observes an inspection without a domain mutation.
    #[cfg(test)]
    Inspected(T),
    Refused {
        value: T,
        reason: &'static str,
    },
}
impl<T> Effect<T> {
    fn into_parts(self) -> (T, &'static str, &'static str) {
        match self {
            Self::Applied(value) => (value, "applied", "applied"),
            Self::NoOp(value) => (value, "noop", "noop"),
            #[cfg(test)]
            Self::Inspected(value) => (value, "inspected", "inspected"),
            Self::Refused { value, reason } => (value, "denied", reason),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome<T> {
    Completed {
        audit_id: String,
        value: T,
    },
    Denied {
        audit_id: String,
        reason: &'static str,
    },
}

/// Retain tenant-before-site ordering on the SAME actual transaction. The
/// callback runs only after current site grant/actual parent admission; the
/// database clock it receives is sampled after the actual site-guard wait.
/// Domain callers prelock their other rows before entering and independently
/// admit tenant mutations at this instant, with every required scope retained.
/// No pool, commit, savepoint, guard expansion or reusable metadata permit.
/// A denial is a provisional audited outcome, not an error: the caller may
/// commit it. Every error requires whole caller rollback, including audit faults.
pub(crate) async fn authorized_in_context<'connection, T, E, F>(
    context: &mut TenantTransaction<'connection>,
    request: &Request<'_>,
    effect: F,
) -> Result<Outcome<T>, E>
where
    E: From<GuardError> + From<super::Error>,
    F: for<'scope> FnOnce(
        &'scope mut TenantTransaction<'connection>,
        DateTime<Utc>,
    )
        -> Pin<Box<dyn Future<Output = Result<Effect<T>, E>> + Send + 'scope>>,
{
    let tx = context.transaction(request.tenant, GuardMode::Exclusive)?;
    let at = lock(tx).await?;
    let (actor_kind, actor) = subject_parts(request.subject);
    let intent = Intent {
        actor_kind,
        actor,
        action: request.action.as_str(),
        target: request.target.clone(),
        requested_reason: request.reason.as_str().to_owned(),
    };
    let evaluation = evaluate(tx, request.subject, request.action, at).await?;
    let Some(grant_id) = evaluation.grant_id else {
        let audit_id = crate::site_authority::audit(
            tx,
            &intent,
            super::Outcome {
                grant_id: None,
                boundary_id: None,
                outcome: "denied",
                reason: "site_authority_required",
                evaluation: evaluation.checks,
                at,
            },
        )
        .await?;
        return Ok(Outcome::Denied {
            audit_id,
            reason: "site_authority_required",
        });
    };
    let (value, outcome, reason) = effect(context, at).await?.into_parts();
    let audit_id = crate::site_authority::audit(
        context.transaction(request.tenant, GuardMode::Exclusive)?,
        &intent,
        super::Outcome {
            grant_id: Some(grant_id),
            boundary_id: evaluation.boundary_id,
            outcome,
            reason,
            evaluation: evaluation.checks,
            at,
        },
    )
    .await?;
    Ok(Outcome::Completed { audit_id, value })
}

#[cfg(test)]
pub(crate) mod tests;
