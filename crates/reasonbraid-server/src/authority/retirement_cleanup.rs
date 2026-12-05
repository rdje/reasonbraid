//! Private consequence of a committed retirement, not a new caller admission.
//! Only stored allowed TenantAdmin evidence AND its applied role-retire effect
//! can construct this intent. Revoking the original actor does not erase that
//! cause; no live grant is evaluated and no fresh allowance is manufactured.

use reasonbraid_core::{
    actor_handle_for_subject, ActorPrincipalId, AdministrativeOperation, AdministrativeOutcome,
    AgentRoleId, AuthorizationEvaluation, AuthorizationRecordId, Decision, GrantAction,
    GrantSubject, ResourceTarget, TenantId, ThreadId, UtcTimestamp,
};
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

use super::effects::load_tenant_administrative_effect_in_tx;
use super::records::load_tenant_authorization_record_in_tx;
use super::transaction::{transact, GuardError, GuardMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RetirementCleanup {
    tenant_id: TenantId,
    role_id: AgentRoleId,
    record_id: AuthorizationRecordId,
    principal: GrantSubject,
    actor: ActorPrincipalId,
    retired_at: UtcTimestamp,
}

impl RetirementCleanup {
    /// This namespace is reserved at the ordinary command entry point. Its key
    /// and hash always use the original cause/actor, never the recovering caller.
    pub(crate) const KEY_PREFIX: &'static str = "retirement-cleanup:";

    pub(crate) fn tenant_id(&self) -> TenantId {
        self.tenant_id
    }

    pub(crate) fn principal(&self) -> &GrantSubject {
        &self.principal
    }

    pub(crate) fn body(&self) -> Value {
        json!({"tenant_id": self.tenant_id, "participant": self.role_id})
    }

    pub(crate) fn key(&self, thread_id: ThreadId) -> String {
        format!(
            "{}{role}:{record}:{thread_id}",
            Self::KEY_PREFIX,
            role = self.role_id,
            record = self.record_id
        )
    }

    pub(crate) fn cause(&self) -> Value {
        json!({
            "kind": "committed_role_retirement",
            "authorization_record_id": self.record_id,
            "tenant_id": self.tenant_id,
            "role_id": self.role_id,
            "actor": self.actor,
        })
    }

    /// Recheck after the idempotency wait, while the thread transaction retains
    /// the target tenant guard. An inconsistent cause aborts the entire removal.
    pub(crate) async fn validate_in_tx(&self, tx: &mut PgConnection) -> Result<(), sqlx::Error> {
        if load_in_tx(tx, self.tenant_id, self.role_id).await? != *self {
            return Err(invalid_cause());
        }
        Ok(())
    }
}

fn invalid_cause() -> sqlx::Error {
    sqlx::Error::Protocol("stored retirement cleanup cause is missing or inconsistent".into())
}

pub(crate) async fn load_retirement_cleanup(
    pool: &PgPool,
    tenant_id: TenantId,
    role_id: AgentRoleId,
) -> Result<RetirementCleanup, GuardError> {
    transact(pool, &[(tenant_id, GuardMode::Shared)], move |tx| {
        Box::pin(async move {
            Ok(load_in_tx(
                tx.connection(tenant_id, GuardMode::Shared)?,
                tenant_id,
                role_id,
            )
            .await?)
        })
    })
    .await
}

async fn load_in_tx(
    tx: &mut PgConnection,
    tenant_id: TenantId,
    role_id: AgentRoleId,
) -> Result<RetirementCleanup, sqlx::Error> {
    let (record_id, retired_at, reason): (String, time::OffsetDateTime, String) = sqlx::query_as(
        "SELECT record_id, retired_at, reason FROM role_retirements \
         WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(tenant_id.to_string())
    .bind(role_id.to_string())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid_cause)?;
    let retired_at = crate::db::decode_utc_timestamp(retired_at, "retired_at")?;
    let record_id = record_id.parse().map_err(|_| invalid_cause())?;
    let admission = load_tenant_authorization_record_in_tx(tx, tenant_id, record_id)
        .await?
        .ok_or_else(invalid_cause)?;
    let effect = load_tenant_administrative_effect_in_tx(tx, tenant_id, record_id)
        .await?
        .ok_or_else(invalid_cause)?;
    if admission.decision != Decision::Allowed
        || admission.action != GrantAction::TenantAdmin
        || admission.target != (ResourceTarget::Tenant { tenant_id })
        || admission.subject.is_some()
        || admission.evaluation != (AuthorizationEvaluation::BoundaryChecked {})
        || admission.decided_at != retired_at
        || effect.operation != (AdministrativeOperation::RoleRetire { role_id })
        || effect.outcome != (AdministrativeOutcome::Applied {})
        || effect.effected_at != retired_at
        || effect.submitted_reason.as_ref().map(|r| r.as_str()) != Some(reason.as_str())
    {
        return Err(invalid_cause());
    }
    // Actor handles are opaque. Recover the original nondelegated principal
    // from its retained source grant, checking BOTH that grant's tenant/boundary
    // binding and its actor handle. Its present status is deliberately irrelevant.
    let grant = admission.grant_id.as_deref().ok_or_else(invalid_cause)?;
    let boundary = admission.boundary_id.as_deref().ok_or_else(invalid_cause)?;
    let (kind, id): (String, String) = sqlx::query_as(
        "SELECT subject_kind, subject_id FROM authority_grants \
         WHERE tenant_id = $1 AND grant_id = $2 AND boundary_id = $3",
    )
    .bind(tenant_id.to_string())
    .bind(grant)
    .bind(boundary)
    .fetch_optional(tx)
    .await?
    .ok_or_else(invalid_cause)?;
    let principal = super::subject_from_parts(&kind, &id).ok_or_else(invalid_cause)?;
    if actor_handle_for_subject(&principal) != admission.actor {
        return Err(invalid_cause());
    }
    Ok(RetirementCleanup {
        tenant_id,
        role_id,
        record_id,
        principal,
        actor: admission.actor,
        retired_at,
    })
}
