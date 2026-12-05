//! Explicit finite recipient configuration on the caller's guarded transaction.

use std::{collections::BTreeSet, num::NonZeroU32};

use reasonbraid_core::{
    action_covered, actor_handle_for_subject, boundary_active_at, AdministrativeEffectRecord,
    AdministrativeOperation, AdministrativeOutcome, AdministrativeReason, AdministrativeRefusal,
    AgentRoleId, GrantAction, GrantSubject, MailboxLimits, MailboxLimitsParts, MailboxResources,
    ResourceTarget, TenantId, UtcTimestamp,
};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgRow, types::Json, PgConnection, Row};
use time::OffsetDateTime;

use crate::authority::{
    self,
    principal::{principal_route, PrincipalRoute},
    transaction::GuardError,
    AuthorizationOutcome, CommandAuthz, GuardMode, TenantTransaction,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    pub enabled: bool,
    pub total_dimensions: MailboxResources,
    pub per_attempt: MailboxResources,
    pub per_root: MailboxResources,
    pub max_reply_depth: u32,
    pub max_concurrent: NonZeroU32,
    pub expires_at: UtcTimestamp,
}

pub(crate) struct Request<'a> {
    pub tenant: TenantId,
    pub principal: &'a GrantSubject,
    pub recipient: AgentRoleId,
    /// None means no allocation exists; it never means overwrite any version.
    pub expected_version: Option<i64>,
    pub config: &'a Config,
    pub reason: &'a AdministrativeReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Policy {
    pub policy_version: i64,
    pub enabled: bool,
    pub total_dimensions: Json<MailboxResources>,
    pub per_attempt: Json<MailboxResources>,
    pub per_root: Json<MailboxResources>,
    pub max_reply_depth: i64,
    pub max_concurrent: i64,
    pub issued_at: UtcTimestamp,
    pub expires_at: UtcTimestamp,
    pub authz_ref: String,
    pub created_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for Policy {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let timestamp = |column| crate::db::decode_utc_timestamp(row.try_get(column)?, column);
        Ok(Self {
            policy_version: row.try_get("policy_version")?,
            enabled: row.try_get("enabled")?,
            total_dimensions: row.try_get("total_dimensions")?,
            per_attempt: row.try_get("per_attempt")?,
            per_root: row.try_get("per_root")?,
            max_reply_depth: row.try_get("max_reply_depth")?,
            max_concurrent: row.try_get("max_concurrent")?,
            issued_at: timestamp("issued_at")?,
            expires_at: timestamp("expires_at")?,
            authz_ref: row.try_get("authz_ref")?,
            created_at: timestamp("created_at")?,
        })
    }
}
impl Policy {
    fn matches(&self, config: &Config) -> bool {
        self.enabled == config.enabled
            && self.total_dimensions.0 == config.total_dimensions
            && self.per_attempt.0 == config.per_attempt
            && self.per_root.0 == config.per_root
            && self.max_reply_depth == i64::from(config.max_reply_depth)
            && self.max_concurrent == i64::from(config.max_concurrent.get())
            && self.expires_at == config.expires_at
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Allocation {
    pub policy_version: i64,
    pub created_at: UtcTimestamp,
    pub updated_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for Allocation {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            policy_version: row.try_get("policy_version")?,
            created_at: crate::db::decode_utc_timestamp(row.try_get("created_at")?, "created_at")?,
            updated_at: crate::db::decode_utc_timestamp(row.try_get("updated_at")?, "updated_at")?,
        })
    }
}

pub(crate) enum Selection {
    Unconfigured,
    Configured {
        policy: Box<Policy>,
        allocation: Allocation,
    },
}

type SelectedPolicyRow = (
    bool,
    Option<Json<Allocation>>,
    Option<Json<Policy>>,
    Option<i64>,
);

/// Own-tenant DATA from one statement snapshot after the caller's actual
/// inspection admission. No permission, repair, mutation or execution owner.
/// None is a missing/foreign role; wholly absent history is Unconfigured.
pub(crate) async fn read_selected(
    pool: &sqlx::PgPool,
    tenant: TenantId,
    recipient: AgentRoleId,
) -> Result<Option<Selection>, sqlx::Error> {
    let (own, allocation, policy, latest): SelectedPolicyRow = sqlx::query_as(
        "WITH own_role AS (SELECT role_id FROM agent_roles WHERE tenant_id=$1 AND role_id=$2)
         SELECT EXISTS(SELECT 1 FROM own_role),
         (SELECT to_jsonb(a)-'tenant_id'-'recipient_role' FROM mailbox_allocations a
          WHERE a.tenant_id=$1 AND a.recipient_role=$2 AND EXISTS(SELECT 1 FROM own_role)),
         (SELECT to_jsonb(p)-'tenant_id'-'recipient_role' FROM mailbox_policy_versions p
          JOIN mailbox_allocations a USING(tenant_id,recipient_role,policy_version)
          WHERE p.tenant_id=$1 AND p.recipient_role=$2 AND EXISTS(SELECT 1 FROM own_role)),
         (SELECT max(policy_version) FROM mailbox_policy_versions
          WHERE tenant_id=$1 AND recipient_role=$2 AND EXISTS(SELECT 1 FROM own_role))",
    )
    .bind(tenant.to_string())
    .bind(recipient.to_string())
    .fetch_one(pool)
    .await?;
    if !own {
        return Ok(None);
    }
    match (
        allocation.map(|value| value.0),
        policy.map(|value| value.0),
        latest,
    ) {
        (None, None, None) => Ok(Some(Selection::Unconfigured)),
        (Some(allocation), Some(policy), Some(latest))
            if allocation.policy_version == policy.policy_version
                && latest == policy.policy_version =>
        {
            Ok(Some(Selection::Configured {
                policy: Box::new(policy),
                allocation,
            }))
        }
        _ => Err(sqlx::Error::Protocol(
            "stored mailbox policy history is incomplete or not selected".into(),
        )),
    }
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Applied {
        policy: Policy,
        allocation: Allocation,
    },
    NoOp {
        policy: Policy,
        allocation: Allocation,
    },
    Refused {
        code: AdministrativeRefusal,
        detail: &'static str,
    },
    Denied {
        reason: String,
    },
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub record_id: String,
    pub change: Change,
}
#[derive(Debug)]
pub(crate) enum Error {
    Guard(GuardError),
    BindingChanged,
    Retired(AgentRoleId),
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

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Guard(error) => write!(f, "{error}"),
            Self::BindingChanged => f.write_str("the policy caller's principal route changed"),
            Self::Retired(role) => write!(f, "policy caller role {role} is retired"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Guard(error) => Some(error),
            _ => None,
        }
    }
}

async fn permission(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
    route: &PrincipalRoute,
    scopes: &BTreeSet<TenantId>,
) -> Result<AuthorizationOutcome, Error> {
    let conn = context.connection(request.tenant, GuardMode::Exclusive)?;
    let current = principal_route(conn, request.principal).await?;
    if current != *route || !current.scopes(request.tenant).is_subset(scopes) {
        return Err(Error::BindingChanged);
    }
    if let GrantSubject::Role(role) = request.principal {
        if authority::role_retired(conn, &role.to_string()).await? {
            return Err(Error::Retired(*role));
        }
    }
    let at = context.database_now().await?;
    Ok(authority::authorize_in_tx(
        context.connection(request.tenant, GuardMode::Exclusive)?,
        &CommandAuthz {
            actor: actor_handle_for_subject(request.principal),
            principal: request.principal.clone(),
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

async fn conclude(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
    record_id: String,
    at: UtcTimestamp,
    change: Change,
) -> Result<Outcome, Error> {
    let outcome = match &change {
        Change::Applied { .. } => AdministrativeOutcome::Applied {},
        Change::NoOp { .. } => AdministrativeOutcome::NoOp {
            detail: AdministrativeReason::new("the requested mailbox policy is already selected")
                .unwrap(),
        },
        Change::Refused { code, detail } => AdministrativeOutcome::Refused {
            code: *code,
            detail: AdministrativeReason::new(*detail).unwrap(),
        },
        Change::Denied { .. } => unreachable!("a denied admission has no administrative effect"),
    };
    authority::record_administrative_effect_in_tx(
        context.connection(request.tenant, GuardMode::Exclusive)?,
        &AdministrativeEffectRecord {
            record_id: record_id
                .parse()
                .map_err(|_| sqlx::Error::Protocol("invalid actual policy admission id".into()))?,
            tenant_id: request.tenant,
            operation: AdministrativeOperation::MailboxPolicyProvision {
                recipient_role: request.recipient,
            },
            submitted_reason: Some(request.reason.clone()),
            outcome,
            effected_at: at,
        },
    )
    .await?;
    Ok(Outcome { record_id, change })
}

/// Caller supplies its actual resolved principal and complete retained scopes.
/// Target Exclusive orders all supported policy, authority and reservation
/// writers. Recheck current authority after allocation waits. No pool/commit,
/// grant issuance, boundary widening, local opt-in, BODY or execution owner.
/// Every error requires whole caller rollback, including a final effect fault.
pub(crate) async fn configure_in_tx(
    context: &mut TenantTransaction<'_>,
    request: &Request<'_>,
) -> Result<Outcome, Error> {
    let route = principal_route(
        context.connection(request.tenant, GuardMode::Exclusive)?,
        request.principal,
    )
    .await?;
    let scopes = route.scopes(request.tenant);
    for scope in &scopes {
        context.require_scope(*scope, GuardMode::Shared)?;
    }
    if let AuthorizationOutcome::Denied { record_id, reason } =
        permission(context, request, &route, &scopes).await?
    {
        return Ok(Outcome {
            record_id,
            change: Change::Denied { reason },
        });
    }
    let conn = context.connection(request.tenant, GuardMode::Exclusive)?;
    let allocation: Option<Allocation> = sqlx::query_as(
        "SELECT policy_version,created_at,updated_at FROM mailbox_allocations WHERE tenant_id=$1 AND recipient_role=$2 FOR UPDATE",
    ).bind(request.tenant.to_string()).bind(request.recipient.to_string()).fetch_optional(&mut *conn).await?;
    // Validate the value PostgreSQL actually stores, including microsecond
    // precision, rather than promising a caller's finer timestamp echo.
    let mut config = request.config.clone();
    let expiry: OffsetDateTime = sqlx::query_scalar("SELECT $1::timestamptz")
        .bind(crate::db::encode_utc_timestamp(config.expires_at)?)
        .fetch_one(&mut *conn)
        .await?;
    config.expires_at = crate::db::decode_utc_timestamp(expiry, "expires_at")?;
    let final_permission = permission(context, request, &route, &scopes).await?;
    let (record_id, at) = match final_permission {
        AuthorizationOutcome::Allowed {
            record_id,
            decided_at,
            ..
        } => (record_id, UtcTimestamp::from(decided_at)),
        AuthorizationOutcome::Denied { record_id, reason } => {
            return Ok(Outcome {
                record_id,
                change: Change::Denied { reason },
            })
        }
    };
    let conn = context.connection(request.tenant, GuardMode::Exclusive)?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM agent_roles WHERE tenant_id=$1 AND role_id=$2)",
    )
    .bind(request.tenant.to_string())
    .bind(request.recipient.to_string())
    .fetch_one(&mut *conn)
    .await?;
    let refusal = if !exists {
        Some((
            AdministrativeRefusal::NotFound,
            "no recipient role of this tenant",
        ))
    } else if authority::role_retired(&mut *conn, &request.recipient.to_string()).await? {
        Some((
            AdministrativeRefusal::InvalidTransition,
            "the recipient role is retired",
        ))
    } else {
        None
    };
    if let Some((code, detail)) = refusal {
        return conclude(
            context,
            request,
            record_id,
            at,
            Change::Refused { code, detail },
        )
        .await;
    }
    let boundary = authority::load_active_boundary_in_guard(context, request.tenant).await?;
    if !boundary.as_ref().is_some_and(|b| {
        boundary_active_at(b, at)
            && action_covered(&b.permitted_actions, GrantAction::MessageHandle)
    }) {
        return conclude(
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
    }
    if request.expected_version.is_some_and(|v| v <= 0)
        || MailboxLimits::try_from(MailboxLimitsParts {
            per_attempt: config.per_attempt,
            per_root: config.per_root,
            max_reply_depth: config.max_reply_depth,
            max_concurrent: config.max_concurrent,
            issued_at: at,
            expires_at: config.expires_at,
        })
        .is_err()
    {
        return conclude(context, request, record_id, at, Change::Refused { code: AdministrativeRefusal::InvalidCommand, detail: "mailbox policy requires a positive version and valid finite attempt/root/window bounds" }).await;
    }
    if request.expected_version != allocation.as_ref().map(|a| a.policy_version) {
        return conclude(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::InvalidTransition,
                detail: "the selected mailbox policy version differs from the expected version",
            },
        )
        .await;
    }
    let conn = context.connection(request.tenant, GuardMode::Exclusive)?;
    let latest: Option<i64> = sqlx::query_scalar("SELECT max(policy_version) FROM mailbox_policy_versions WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(request.tenant.to_string()).bind(request.recipient.to_string()).fetch_one(&mut *conn).await?;
    if latest != allocation.as_ref().map(|a| a.policy_version) {
        return conclude(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::InvalidTransition,
                detail: "mailbox policy history is incomplete or not selected",
            },
        )
        .await;
    }
    if let Some(allocation) = allocation {
        let policy: Policy = sqlx::query_as("SELECT * FROM mailbox_policy_versions WHERE tenant_id=$1 AND recipient_role=$2 AND policy_version=$3")
            .bind(request.tenant.to_string()).bind(request.recipient.to_string()).bind(allocation.policy_version).fetch_one(&mut *conn).await?;
        if policy.matches(&config) {
            return conclude(
                context,
                request,
                record_id,
                at,
                Change::NoOp { policy, allocation },
            )
            .await;
        }
    }
    let Some(version) = latest.unwrap_or(0).checked_add(1) else {
        return conclude(
            context,
            request,
            record_id,
            at,
            Change::Refused {
                code: AdministrativeRefusal::InvalidTransition,
                detail: "mailbox policy version space is exhausted",
            },
        )
        .await;
    };
    let conn: &mut PgConnection = context.connection(request.tenant, GuardMode::Exclusive)?;
    let policy = sqlx::query_as(
        "INSERT INTO mailbox_policy_versions(tenant_id,recipient_role,policy_version,enabled,total_dimensions,per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at)
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$10)
         RETURNING policy_version,enabled,total_dimensions,per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at",
    ).bind(request.tenant.to_string()).bind(request.recipient.to_string()).bind(version).bind(config.enabled)
        .bind(Json(config.total_dimensions)).bind(Json(config.per_attempt)).bind(Json(config.per_root))
        .bind(i64::from(config.max_reply_depth)).bind(i64::from(config.max_concurrent.get()))
        .bind(crate::db::encode_utc_timestamp(at)?).bind(expiry).bind(&record_id).fetch_one(&mut *conn).await?;
    let allocation = sqlx::query_as(
        "INSERT INTO mailbox_allocations(tenant_id,recipient_role,policy_version,created_at,updated_at) VALUES($1,$2,$3,$4,$4)
         ON CONFLICT(tenant_id,recipient_role) DO UPDATE SET policy_version=EXCLUDED.policy_version,updated_at=EXCLUDED.updated_at
         RETURNING policy_version,created_at,updated_at",
    ).bind(request.tenant.to_string()).bind(request.recipient.to_string()).bind(version).bind(crate::db::encode_utc_timestamp(at)?).fetch_one(&mut *conn).await?;
    conclude(
        context,
        request,
        record_id,
        at,
        Change::Applied { policy, allocation },
    )
    .await
}

#[cfg(test)]
pub(crate) mod tests;
