//! Additional H-only mandate issuance, never a physical execution owner.

use chrono::{DateTime, Utc};
use reasonbraid_core::{
    action_covered, actor_handle_for_subject, boundary_active_at, AdministrativeEffectRecord,
    AdministrativeOperation, AdministrativeOutcome, AdministrativeReason, AdministrativeRefusal,
    AgentRoleId, AuthorityGrant, AuthorizationDecisionRecord, AuthorizationRecordId, Decision,
    EnrollmentAuthorityBoundary, EventId, GrantAction, GrantStatus, GrantSubject, HumanPrincipalId,
    ResourceTarget, TargetSelector, TenantId, UtcTimestamp,
};

use crate::authority::{
    self, transaction::GuardError, AuthorizationOutcome, CommandAuthz, GrantCreateError, GuardMode,
    TenantTransaction,
};
use crate::site_authority::{self as site, tenant as site_tx};

#[derive(Clone)]
pub(crate) struct Request {
    pub tenant: TenantId,
    /// Actual resolved requesting human, never a body-selected issuer.
    pub principal: HumanPrincipalId,
    pub recipient: AgentRoleId,
    pub request: EventId,
    /// Submitted data; the actual grant window is canonicalized separately.
    pub requested_expires_at: UtcTimestamp,
    pub reason: AdministrativeReason,
}
#[derive(Debug, PartialEq)]
pub(crate) enum Change {
    Issued(Box<AuthorityGrant>),
    Existing(Box<AuthorityGrant>),
    Denied {
        reason: String,
    },
    Refused {
        code: AdministrativeRefusal,
        detail: &'static str,
    },
}
#[derive(Debug, PartialEq)]
pub(crate) struct Outcome {
    pub authorization_record_id: Option<String>,
    pub site_audit_id: Option<String>,
    pub change: Change,
}
#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    Site(site::Error),
    Grant(GrantCreateError),
    UnknownIssuer,
}
impl From<GuardError> for Error {
    fn from(error: GuardError) -> Self {
        Self::Guard(error)
    }
}
impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Guard(GuardError::Storage(error))
    }
}
impl From<site::Error> for Error {
    fn from(error: site::Error) -> Self {
        Self::Site(error)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guard(e) => write!(f, "{e}"),
            Self::Site(e) => write!(f, "{e}"),
            Self::Grant(e) => write!(f, "{e}"),
            Self::UnknownIssuer => {
                f.write_str("the actual issuer must be a human enrolled in this tenant")
            }
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Guard(e) => Some(e),
            Self::Site(e) => Some(e),
            Self::Grant(e) => Some(e),
            Self::UnknownIssuer => None,
        }
    }
}

fn grant_id(request: &Request) -> String {
    format!("grt_mailbox_{}_{}", request.tenant, request.request)
}
fn operation(request: &Request) -> AdministrativeOperation {
    AdministrativeOperation::MailboxHandleGrantIssue {
        recipient_role: request.recipient,
        request_id: request.request,
        requested_expires_at: request.requested_expires_at,
    }
}
fn canonical(value: UtcTimestamp) -> Option<UtcTimestamp> {
    let submitted = DateTime::<Utc>::from(value);
    DateTime::from_timestamp_micros(submitted.timestamp_micros()).map(Into::into)
}
async fn administrator(
    context: &mut TenantTransaction<'_>,
    request: &Request,
    at: DateTime<Utc>,
) -> Result<AuthorizationOutcome, Error> {
    let principal = GrantSubject::Human(request.principal);
    Ok(authority::authorize_in_tx(
        context.connection(request.tenant, GuardMode::Exclusive)?,
        &CommandAuthz {
            actor: actor_handle_for_subject(&principal),
            principal,
            delegation: None,
            action: GrantAction::TenantAdmin,
            target: ResourceTarget::Tenant {
                tenant_id: request.tenant,
            },
        },
        at,
    )
    .await?)
}

struct Domain {
    record_id: String,
    change: Change,
}
/// Historical traces can require refusal, never confer permission or repair.
struct History {
    grant: Option<AuthorityGrant>,
    applied_ids: Vec<String>,
    reconciled: bool,
}
async fn finish(
    context: &mut TenantTransaction<'_>,
    request: &Request,
    record_id: String,
    at: DateTime<Utc>,
    change: Change,
) -> Result<site_tx::Effect<Domain>, Error> {
    let outcome = match &change {
        Change::Issued(_) => AdministrativeOutcome::Applied {},
        Change::Existing(_) => AdministrativeOutcome::NoOp {
            detail: AdministrativeReason::new(
                "the original Handle grant is already recorded; no renewal or reactivation",
            )
            .unwrap(),
        },
        Change::Refused { code, detail } => AdministrativeOutcome::Refused {
            code: *code,
            detail: AdministrativeReason::new(*detail).unwrap(),
        },
        Change::Denied { .. } => {
            return Ok(site_tx::Effect::Refused {
                value: Domain { record_id, change },
                reason: "tenant_authority_required",
            })
        }
    };
    authority::record_administrative_effect_in_tx(
        context.connection(request.tenant, GuardMode::Exclusive)?,
        &AdministrativeEffectRecord {
            record_id: record_id.parse().map_err(|_| {
                sqlx::Error::Protocol("invalid actual Handle issuance admission id".into())
            })?,
            tenant_id: request.tenant,
            operation: operation(request),
            submitted_reason: Some(request.reason.clone()),
            outcome,
            effected_at: at.into(),
        },
    )
    .await?;
    let value = Domain { record_id, change };
    Ok(match &value.change {
        Change::Issued(_) => site_tx::Effect::Applied(value),
        Change::Existing(_) => site_tx::Effect::NoOp(value),
        _ => site_tx::Effect::Refused {
            value,
            reason: "handle_grant_refused",
        },
    })
}

fn template(
    request: &Request,
    parent: &EnrollmentAuthorityBoundary,
    at: UtcTimestamp,
    expires_at: UtcTimestamp,
    status: GrantStatus,
) -> AuthorityGrant {
    AuthorityGrant {
        grant_id: grant_id(request),
        boundary_id: parent.boundary_id.clone(),
        tenant_id: request.tenant,
        issuer: request.principal,
        subject: GrantSubject::Role(request.recipient),
        actions: vec![GrantAction::MessageHandle],
        selector: TargetSelector::TenantWide,
        risk_ceiling: parent.risk_ceiling,
        spend_limits: parent.spend_ceiling.clone(),
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: at,
        expires_at,
        status,
    }
}

async fn complete_history(
    context: &mut TenantTransaction<'_>,
    request: &Request,
    grant: &AuthorityGrant,
    effect: &AdministrativeEffectRecord,
    admission: &AuthorizationDecisionRecord,
) -> Result<bool, Error> {
    let decided_at = admission.decided_at;
    if effect.tenant_id != request.tenant
        || effect.operation != operation(request)
        || effect.submitted_reason.as_ref() != Some(&request.reason)
        || !matches!(effect.outcome, AdministrativeOutcome::Applied {})
        || admission.record_id != effect.record_id
        || admission.tenant_id != request.tenant
        || admission.actor != actor_handle_for_subject(&GrantSubject::Human(request.principal))
        || admission.subject.is_some()
        || admission.action != GrantAction::TenantAdmin
        || admission.target
            != (ResourceTarget::Tenant {
                tenant_id: request.tenant,
            })
        || admission.decision != Decision::Allowed
        || admission.boundary_id.as_deref() != Some(grant.boundary_id.as_str())
        || effect.effected_at != decided_at
        || grant.valid_from != decided_at
    {
        return Ok(false);
    }
    let rooted:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM site_audit WHERE actor_kind='human' AND actor=$1 AND action='mailbox_handle_grant_issue' AND target=$2 AND requested_reason=$3 AND decided_at=$4 AND decision='allowed' AND outcome='applied' AND grant_id IS NOT NULL AND boundary_id IS NOT NULL)")
        .bind(request.principal.to_string()).bind(serde_json::json!({"tenant_id":request.tenant,"operation":operation(request)}))
        .bind(request.reason.as_str()).bind(DateTime::<Utc>::from(grant.valid_from)).fetch_one(context.connection(request.tenant,GuardMode::Exclusive)?).await?;
    if !rooted {
        return Ok(false);
    }
    let Some(parent) =
        authority::load_tenant_boundary_in_guard(context, request.tenant, &grant.boundary_id)
            .await?
    else {
        return Ok(false);
    };
    let Some(expires) = canonical(request.requested_expires_at) else {
        return Ok(false);
    };
    Ok(
        grant == &template(request, &parent, decided_at, expires, grant.status)
            && action_covered(&parent.permitted_actions, GrantAction::MessageHandle)
            && parent.valid_from <= grant.valid_from
            && grant.expires_at <= parent.expires_at
            && grant.expires_at > grant.valid_from,
    )
}

async fn admitted(
    context: &mut TenantTransaction<'_>,
    request: &Request,
    at: DateTime<Utc>,
    history: History,
) -> Result<site_tx::Effect<Domain>, Error> {
    let record_id = match administrator(context, request, at).await? {
        AuthorizationOutcome::Allowed { record_id, .. } => record_id,
        AuthorizationOutcome::Denied { record_id, reason } => {
            return finish(context, request, record_id, at, Change::Denied { reason }).await
        }
    };
    let parent = authority::load_active_boundary_in_guard(context, request.tenant).await?;
    let Some(parent) = parent.filter(|p| {
        boundary_active_at(p, at.into())
            && action_covered(&p.permitted_actions, GrantAction::MessageHandle)
    }) else {
        return finish(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::Unauthorized,
                detail: "the existing live enrollment boundary must permit message_handle",
            },
        )
        .await;
    };
    let own: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM agent_roles WHERE tenant_id=$1 AND role_id=$2)",
    )
    .bind(request.tenant.to_string())
    .bind(request.recipient.to_string())
    .fetch_one(context.connection(request.tenant, GuardMode::Exclusive)?)
    .await?;
    if !own {
        return finish(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::NotFound,
                detail: "no recipient role of this tenant",
            },
        )
        .await;
    }
    if authority::role_retired(
        context.connection(request.tenant, GuardMode::Exclusive)?,
        &request.recipient.to_string(),
    )
    .await?
    {
        return finish(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::InvalidTransition,
                detail: "the recipient role is retired",
            },
        )
        .await;
    }
    // Surviving reconciliation/audit traces cannot make this a fresh request.
    // Current root/admin were independently checked above; these historical
    // facts can only refuse, never mint or revive permission.
    let prior_root:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM site_audit WHERE action='mailbox_handle_grant_issue' AND target->>'tenant_id'=$1 AND target->'operation'->>'request_id'=$2 AND outcome='applied')")
        .bind(request.tenant.to_string()).bind(request.request.to_string())
        .fetch_one(context.connection(request.tenant,GuardMode::Exclusive)?).await?;
    if history.grant.is_some()
        || !history.applied_ids.is_empty()
        || history.reconciled
        || prior_root
    {
        let incomplete = Change::Refused {
            code: AdministrativeRefusal::InvalidTransition,
            detail: "original Handle grant request history is incomplete",
        };
        let (Some(grant), [id]) = (history.grant, history.applied_ids.as_slice()) else {
            return finish(context, request, record_id, at, incomplete).await;
        };
        let id: AuthorizationRecordId = id.parse().map_err(|_| {
            sqlx::Error::Protocol("invalid stored Handle request admission id".into())
        })?;
        let Some(effect) = authority::load_tenant_administrative_effect_in_tx(
            context.connection(request.tenant, GuardMode::Exclusive)?,
            request.tenant,
            id,
        )
        .await?
        else {
            return finish(context, request, record_id, at, incomplete).await;
        };
        let Some(admission) = authority::load_tenant_authorization_record_in_tx(
            context.connection(request.tenant, GuardMode::Exclusive)?,
            request.tenant,
            id,
        )
        .await?
        else {
            return finish(context, request, record_id, at, incomplete).await;
        };
        if effect.operation != operation(request)
            || effect.submitted_reason.as_ref() != Some(&request.reason)
            || grant.issuer != request.principal
        {
            return finish(context,request,record_id,at,Change::Refused {code:AdministrativeRefusal::InvalidTransition,detail:"the request id is already bound to another original specification or issuer"}).await;
        }
        if !complete_history(context, request, &grant, &effect, &admission).await? {
            return finish(context, request, record_id, at, incomplete).await;
        }
        return finish(
            context,
            request,
            record_id,
            at,
            Change::Existing(Box::new(grant)),
        )
        .await;
    }
    let Some(expires) = canonical(request.requested_expires_at)
        .filter(|e| *e > UtcTimestamp::from(at) && *e <= parent.expires_at)
    else {
        return finish(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::InvalidCommand,
                detail:
                    "requested Handle expiry must be future and within the existing parent window",
            },
        )
        .await;
    };
    let grant = template(request, &parent, at.into(), expires, GrantStatus::Active);
    match authority::create_grant_in_guard(context, &grant).await {
        Ok(()) => {}
        Err(
            GrantCreateError::Refused(_)
            | GrantCreateError::BoundaryNotLive { .. }
            | GrantCreateError::MissingBoundary { .. },
        ) => {
            return finish(
                context,
                request,
                record_id,
                at,
                Change::Refused {
                    code: AdministrativeRefusal::InvalidCommand,
                    detail: "the current parent refuses the requested Handle grant",
                },
            )
            .await
        }
        Err(error) => return Err(Error::Grant(error)),
    }
    let stored = authority::load_grant_in_guard(context, request.tenant, &grant.grant_id)
        .await?
        .ok_or_else(|| sqlx::Error::Protocol("new Handle grant was not read back".into()))?;
    if stored != grant {
        return Err(sqlx::Error::Protocol(
            "new Handle grant differs from canonical issuance".into(),
        )
        .into());
    }
    finish(
        context,
        request,
        record_id,
        at,
        Change::Issued(Box::new(stored)),
    )
    .await
}

/// Actual target Exclusive context, own enrolled human and two independent
/// current authority domains. Prelock original data before the actual site
/// gate; its clock governs final tenant admission and the resulting grant.
/// No pool/commit, boundary widening, Send grant, protected policy installation,
/// budget reset or execution owner. Every error needs whole caller rollback.
pub(crate) async fn issue_in_tx(
    context: &mut TenantTransaction<'_>,
    request: &Request,
) -> Result<Outcome, Error> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM human_principals WHERE tenant_id=$1 AND principal_id=$2)",
    )
    .bind(request.tenant.to_string())
    .bind(request.principal.to_string())
    .fetch_one(context.connection(request.tenant, GuardMode::Exclusive)?)
    .await?;
    if !exists {
        return Err(Error::UnknownIssuer);
    }
    let initial_at = context.database_now().await?;
    if let AuthorizationOutcome::Denied { record_id, reason } =
        administrator(context, request, initial_at).await?
    {
        return Ok(Outcome {
            authorization_record_id: Some(record_id),
            site_audit_id: None,
            change: Change::Denied { reason },
        });
    }
    let grant = authority::load_grant_in_guard(context, request.tenant, &grant_id(request)).await?;
    let rows:Vec<(String,String)>=sqlx::query_as("SELECT record_id,outcome->>'kind' FROM administrative_effects WHERE tenant_id=$1 AND operation->>'kind'='mailbox_handle_grant_issue' AND operation->>'request_id'=$2 AND outcome->>'kind' IN ('applied','no_op') FOR SHARE")
        .bind(request.tenant.to_string()).bind(request.request.to_string()).fetch_all(context.connection(request.tenant,GuardMode::Exclusive)?).await?;
    let mut history = History {
        grant,
        applied_ids: Vec::new(),
        reconciled: false,
    };
    for (id, kind) in rows {
        if kind == "applied" {
            history.applied_ids.push(id);
        } else {
            history.reconciled = true;
        }
    }
    let principal = GrantSubject::Human(request.principal);
    let site_reason = site::Reason::new(request.reason.as_str())?;
    let owned = request.clone();
    let produced = crate::site_authority::tenant::authorized_in_context(
        context,
        &site_tx::Request {
            tenant: request.tenant,
            subject: &principal,
            action: site::Action::MailboxHandleGrantIssue,
            target: serde_json::json!({"tenant_id":request.tenant,"operation":operation(request)}),
            reason: &site_reason,
        },
        move |context, at| {
            Box::pin(async move { admitted(context, &owned, at.into(), history).await })
        },
    )
    .await?;
    Ok(match produced {
        site_tx::Outcome::Completed { audit_id, value } => Outcome {
            authorization_record_id: Some(value.record_id),
            site_audit_id: Some(audit_id),
            change: value.change,
        },
        site_tx::Outcome::Denied { audit_id, reason } => Outcome {
            authorization_record_id: None,
            site_audit_id: Some(audit_id),
            change: Change::Denied {
                reason: reason.into(),
            },
        },
    })
}

#[cfg(test)]
pub(crate) mod tests;
