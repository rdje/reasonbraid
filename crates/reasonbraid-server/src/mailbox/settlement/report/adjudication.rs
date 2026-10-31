//! Actual guarded administrative admission; its result is snapshot DATA only.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use reasonbraid_core::{
    actor_handle_for_subject, AdministrativeEffectRecord, AdministrativeOperation,
    AdministrativeOutcome, AdministrativeReason, AdministrativeRefusal, AgentRoleId, EventId,
    GrantAction, GrantSubject, MailboxBody, MailboxOutcome, ResourceTarget, TenantId,
};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, Postgres, Transaction};

use super::super::{lock_original_in_tx, Locked, Scope};
use super::Stored;
use crate::authority::{
    self,
    principal::{principal_route, PrincipalRoute},
    transaction::{database_now_in_tx, GuardError},
    AuthorizationOutcome, CommandAuthz, GuardMode, TenantTransaction,
};

/// The authenticated caller supplies its actual principal; a GrantSubject value
/// alone is no credential. Permission is evaluated here against current storage.
pub(crate) struct Request<'a> {
    pub tenant: TenantId,
    pub principal: &'a GrantSubject,
    pub event: EventId,
    pub reason: &'a AdministrativeReason,
}

/// Current admission/source snapshot, not cached send/publication permission,
/// original execution ownership or a new attempt. Caller retains the real tx.
#[derive(PartialEq, Eq)]
pub(crate) struct Admitted {
    pub record_id: String,
    pub event: EventId,
    pub command_id: String,
    pub input_message_id: String,
    pub recipient_role: String,
    pub saved_answer: MailboxBody,
}

impl std::fmt::Debug for Admitted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Admitted")
            .field("record_id", &self.record_id)
            .field("event", &self.event)
            .field("command_id", &self.command_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotFound,
    Incomplete,
    NotUnknownAnswer,
    AlreadyAnswered,
}

#[must_use = "compose a current admission or handle its actual audit/refusal before committing"]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Admitted(Admitted),
    Denied { record_id: String, reason: String },
    Refused { record_id: String, reason: Refusal },
}

#[derive(Debug)]
pub(crate) enum Error {
    Transaction(GuardError),
    BindingChanged,
    Retired(AgentRoleId),
}

impl From<GuardError> for Error {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

async fn authorize(
    conn: &mut PgConnection,
    request: &Request<'_>,
    route: &PrincipalRoute,
    scopes: &BTreeSet<TenantId>,
) -> Result<AuthorizationOutcome, Error> {
    let current = principal_route(conn, request.principal).await?;
    if current.enrollment != route.enrollment || !current.scopes(request.tenant).is_subset(scopes) {
        return Err(Error::BindingChanged);
    }
    if let GrantSubject::Role(role) = request.principal {
        if authority::role_retired(conn, &role.to_string()).await? {
            return Err(Error::Retired(*role));
        }
    }
    // Actual advancing database time AFTER original-row waits, never BEGIN time.
    let at = database_now_in_tx(conn).await?;
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(request.principal),
        principal: request.principal.clone(),
        delegation: None,
        action: GrantAction::TenantAdmin,
        target: ResourceTarget::Tenant {
            tenant_id: request.tenant,
        },
    };
    Ok(authority::authorize_in_tx(&mut *conn, &authz, at).await?)
}

async fn refuse(
    conn: &mut PgConnection,
    request: &Request<'_>,
    record_id: String,
    at: DateTime<Utc>,
    reason: Refusal,
) -> Result<Outcome, Error> {
    let (code, detail) = match reason {
        Refusal::NotFound => (
            AdministrativeRefusal::NotFound,
            "no original report of this tenant",
        ),
        Refusal::Incomplete => (
            AdministrativeRefusal::InvalidTransition,
            "original report history is incomplete",
        ),
        Refusal::NotUnknownAnswer => (
            AdministrativeRefusal::InvalidTransition,
            "original report is not an unknown saved answer",
        ),
        Refusal::AlreadyAnswered => (
            AdministrativeRefusal::InvalidTransition,
            "original logical answer key is already occupied",
        ),
    };
    let effect = AdministrativeEffectRecord {
        record_id: record_id.parse().map_err(|_| {
            sqlx::Error::Protocol("invalid generated administrative record id".into())
        })?,
        tenant_id: request.tenant,
        operation: AdministrativeOperation::MailboxSavedAnswerAdjudicate {
            report_event_id: request.event,
        },
        submitted_reason: Some(request.reason.clone()),
        outcome: AdministrativeOutcome::Refused {
            code,
            detail: AdministrativeReason::new(detail).expect("fixed bounded administrative detail"),
        },
        effected_at: at,
    };
    authority::record_administrative_effect_in_tx(conn, &effect).await?;
    Ok(Outcome::Refused { record_id, reason })
}

async fn unavailable(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
    route: &PrincipalRoute,
    scopes: &BTreeSet<TenantId>,
    reason: Refusal,
) -> Result<Outcome, Error> {
    match authorize(&mut **tx, request, route, scopes).await? {
        AuthorizationOutcome::Denied { record_id, reason } => {
            Ok(Outcome::Denied { record_id, reason })
        }
        AuthorizationOutcome::Allowed {
            record_id,
            decided_at,
            ..
        } => refuse(&mut **tx, request, record_id, decided_at, reason).await,
    }
}

/// Actual caller-owned guarded context only. Every current principal scope must
/// already be held; this never expands/acquires a new guard key from metadata.
/// Original rows are locked before fresh route/retirement/time/permission checks.
/// No pool, commit, publication, input ACK, unknown settlement or host proof.
///
/// Admitted is a snapshot. Composition5.3/6 must invoke actual admission after
/// its own quota/source/reply waits and atomically write the final effect with
/// publication/correction. Stored/copied metadata cannot replace that evaluation.
pub(crate) async fn admit_in_tx(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
) -> Result<Outcome, Error> {
    let route = principal_route(
        context.connection(request.tenant, GuardMode::Shared)?,
        request.principal,
    )
    .await?;
    let scopes = route.scopes(request.tenant);
    for scope in &scopes {
        context.require_scope(*scope, GuardMode::Shared)?;
    }
    let tx = context.transaction(request.tenant, GuardMode::Shared)?;
    let target: Option<(String, String)> = sqlx::query_as(
        "SELECT command_id,node_id FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2",
    )
    .bind(request.tenant.to_string())
    .bind(request.event.to_string())
    .fetch_optional(&mut **tx)
    .await?;
    let Some((command, node)) = target else {
        return unavailable(tx, request, &route, &scopes, Refusal::NotFound).await;
    };
    let malformed =
        |_| sqlx::Error::Protocol("invalid original report command/node identity".into());
    let scope = Scope {
        tenant: request.tenant,
        node: node.parse().map_err(malformed)?,
    };
    match lock_original_in_tx(tx, &scope, command.parse().map_err(malformed)?).await? {
        Ok(locked) => admit_locked(locked, request, &route, &scopes).await,
        Err(_) => unavailable(tx, request, &route, &scopes, Refusal::Incomplete).await,
    }
}

async fn admit_locked(
    locked: Locked<'_, '_>,
    request: &Request<'_>,
    route: &PrincipalRoute,
    scopes: &BTreeSet<TenantId>,
) -> Result<Outcome, Error> {
    let (record_id, at) = match authorize(&mut **locked.tx, request, route, scopes).await? {
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome::Denied { record_id, reason })
        }
        AuthorizationOutcome::Allowed {
            record_id,
            decided_at,
            ..
        } => (record_id, decided_at),
    };
    let stored: Option<Stored> = sqlx::query_as("SELECT event_id,command_id,input_message_id,recipient_role,node_id,accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,completion_status,reply_message_id,reply_recipient_role,accepted_at FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2")
        .bind(&locked.tenant).bind(request.event.to_string()).fetch_optional(&mut **locked.tx).await?;
    let Some(stored) = stored else {
        return refuse(
            &mut **locked.tx,
            request,
            record_id,
            at,
            Refusal::Incomplete,
        )
        .await;
    };
    let decoded =
        reasonbraid_core::MailboxReport::from_json_slice(stored.report_json.as_bytes()).ok();
    let canonical = decoded
        .as_ref()
        .and_then(|report| serde_json::to_string(report).ok());
    if canonical.as_deref() != Some(stored.report_json.as_str())
        || Sha256::digest(stored.report_json.as_bytes()).to_vec() != stored.report_fingerprint
        || stored.command_id != locked.command
        || stored.node_id != locked.node
        || stored.input_message_id != locked.route.input_message_id
        || stored.recipient_role != locked.route.recipient_role
        || stored.completion_status != locked.current.state
        || locked.current.attempt_id.as_deref() != Some(stored.attempt_id.as_str())
        || !locked
            .current
            .closed_at
            .is_some_and(|at| stored.accepted_at >= at)
    {
        return refuse(
            &mut **locked.tx,
            request,
            record_id,
            at,
            Refusal::Incomplete,
        )
        .await;
    }
    let Some(reasonbraid_core::MailboxReport {
        outcome: MailboxOutcome::Answer { body },
        ..
    }) = decoded
    else {
        return refuse(
            &mut **locked.tx,
            request,
            record_id,
            at,
            Refusal::NotUnknownAnswer,
        )
        .await;
    };
    if stored.completion_status != "outcome_unknown"
        || stored.reply_message_id.is_some()
        || stored.reply_recipient_role.is_some()
    {
        return refuse(
            &mut **locked.tx,
            request,
            record_id,
            at,
            Refusal::NotUnknownAnswer,
        )
        .await;
    }
    let answered: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_answers WHERE tenant_id=$1 AND input_message_id=$2 AND recipient_role=$3)")
        .bind(&locked.tenant).bind(&locked.route.input_message_id).bind(&locked.route.recipient_role).fetch_one(&mut **locked.tx).await?;
    if answered {
        return refuse(
            &mut **locked.tx,
            request,
            record_id,
            at,
            Refusal::AlreadyAnswered,
        )
        .await;
    }
    Ok(Outcome::Admitted(Admitted {
        record_id,
        event: request.event,
        command_id: locked.command,
        input_message_id: locked.route.input_message_id,
        recipient_role: locked.route.recipient_role,
        saved_answer: body,
    }))
}

#[cfg(test)]
pub(in crate::mailbox) mod tests;
