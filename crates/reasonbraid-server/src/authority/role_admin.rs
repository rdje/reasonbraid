//! Role retirement (`PARTICIPATION.3.2.1`, REASONBRAID-DOC-0257,
//! `docs/decisions/2026-10-02_gone-is-a-retired-role-declared-by-its-tenant.md`):
//! a role that is GONE, not away, declared by its tenant's administrator.
//!
//! # Why the exclusive guard
//!
//! Retirement revokes the role's grants in the administered tenant and its
//! tenant-bound node certificates, then bumps that tenant's revocation epoch.
//! The target Exclusive guard fences that tenant's authority users. The writer
//! also retains the caller's identity/retirement scopes and freshly checks its
//! liveness before admission (`PEER-COLLAB.4.3.2.2.2.3.20.2`).
//!
//! # Why it cannot be undone
//!
//! Nothing deletes from `role_retirements`. Thread settlement can remove the
//! role's seats irreversibly; restoring the role would not restore those seats.
//! A new role starts clean. Later settlement's principal lifetime is separately
//! qualified from the administrative commit (`PEER-COLLAB.4.3.2.2.2.3.20.4`).

use std::time::{Duration, Instant};

use reasonbraid_core::{
    actor_handle_for_subject, AdministrativeEffectRecord, AdministrativeOperation,
    AdministrativeOutcome, AdministrativeReason, AdministrativeRefusal, AgentRoleId, GrantAction,
    GrantSubject, ResourceTarget, TenantId, UtcTimestamp,
};

use super::effects::{bounded_detail, record_administrative_effect_in_tx};
use super::principal::{principal_route, PrincipalRoute};
use super::transaction::{
    transact_with_error, transact_with_limits, GuardError, GuardMode, Limits,
};
use super::{authorize_in_tx, AuthorityTransactionError, CommandAuthz};

/// Pre-admission refusals abort the transaction and carry no authorization receipt.
#[derive(Debug)]
pub(crate) enum RoleRetireError {
    Transaction(AuthorityTransactionError),
    Retired(AgentRoleId),
    BindingChanged,
}

impl From<GuardError> for RoleRetireError {
    fn from(error: GuardError) -> Self {
        Self::Transaction(error)
    }
}

impl From<sqlx::Error> for RoleRetireError {
    fn from(error: sqlx::Error) -> Self {
        Self::Transaction(GuardError::Storage(error))
    }
}

/// Both contexts spend one bounded operation budget, including their commits.
fn remaining_limits(deadline: Instant) -> Result<Limits, GuardError> {
    let millis = deadline
        .saturating_duration_since(Instant::now())
        .as_millis();
    if millis == 0 {
        return Err(GuardError::Deadline);
    }
    let total = Duration::from_millis(millis.min(15_000) as u64);
    Limits::shortened(
        total.min(Duration::from_secs(5)),
        total.min(Duration::from_secs(10)),
        total,
    )
}

/// What the one transaction decided. Every variant COMMITTED.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoleRetireResult {
    /// The role is now retired: this many tenant-bound active grants and node certificates
    /// were revoked, this many waiting commands of its node were set aside
    /// (`PARTICIPATION.3.3`), and the tenant's epoch advanced once.
    Retired {
        grants: i64,
        certificates: i64,
        quarantined: i64,
    },
    /// The role was already retired. Its retirement state and the tenant epoch
    /// are unchanged; the admission and no-op effect still commit.
    AlreadyRetired,
    /// No such role in the admitted tenant — missing and foreign are one answer.
    NotFound,
    /// The caller was refused by the authority evaluated inside the guard.
    Denied { reason: String },
    /// The submitted reason is outside its documented bounds.
    InvalidReason(String),
}

/// One admitted retirement and what it did.
#[derive(Debug, Clone)]
pub struct RoleRetirement {
    pub record_id: String,
    /// Database time sampled inside the transaction, after the guard wait — the
    /// instant the decision, the revocations and the record share.
    pub effected_at: UtcTimestamp,
    pub result: RoleRetireResult,
}

/// Route minimal principal IDs, then admit, select, retire, revoke and record in
/// ONE transaction retaining the target Exclusive and principal Shared guards.
pub(crate) async fn retire_role_in_one_transaction(
    pool: &sqlx::PgPool,
    principal: &GrantSubject,
    tenant_id: TenantId,
    role_id: AgentRoleId,
    submitted_reason: &str,
) -> Result<RoleRetirement, RoleRetireError> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let initial_principal = match principal {
        // A human has no role route to discover. Preserve the original writer's
        // direct Exclusive wait, which excludes later Shared authority users.
        GrantSubject::Human(_) => PrincipalRoute::default(),
        GrantSubject::Role(_) => {
            let routing_principal = principal.clone();
            transact_with_limits(
                pool,
                &[(tenant_id, GuardMode::Shared)],
                remaining_limits(deadline)?,
                move |tx| {
                    Box::pin(async move {
                        principal_route(
                            tx.connection(tenant_id, GuardMode::Shared)?,
                            &routing_principal,
                        )
                        .await
                    })
                },
            )
            .await?
        }
    };
    let scopes = initial_principal.scopes(tenant_id);
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| {
            (
                *scope,
                if *scope == tenant_id {
                    GuardMode::Exclusive
                } else {
                    GuardMode::Shared
                },
            )
        })
        .collect();
    let principal = principal.clone();
    let submitted_reason = submitted_reason.to_owned();
    transact_with_error(pool, &guards, remaining_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant_id).is_subset(&scopes)
            {
                return Err(RoleRetireError::BindingChanged);
            }
            if let GrantSubject::Role(role) = &principal {
                if role_retired(conn, &role.to_string()).await? {
                    return Err(RoleRetireError::Retired(*role));
                }
            }
            // Database time AFTER the guard wait: authority that ended while this
            // retirement queued must be evaluated as ended.
            let at = tx.database_now_utc().await?;
            let conn = tx.connection(tenant_id, GuardMode::Exclusive)?;
            let authz = CommandAuthz {
                actor: actor_handle_for_subject(&principal),
                principal: principal.clone(),
                delegation: None,
                action: GrantAction::TenantAdmin,
                target: ResourceTarget::Tenant { tenant_id },
            };
            let record_id = match authorize_in_tx(&mut *conn, &authz, at).await? {
                super::AuthorizationOutcome::Allowed { record_id, .. } => record_id,
                super::AuthorizationOutcome::Denied { record_id, reason } => {
                    return Ok(RoleRetirement {
                        record_id,
                        effected_at: at,
                        result: RoleRetireResult::Denied { reason },
                    });
                }
            };

            // The reason is checked AFTER admission, so a malformed request
            // still leaves its audit record (`node_admin`'s order).
            let reason = match AdministrativeReason::new(submitted_reason.clone()) {
                Ok(reason) => reason,
                Err(error) => {
                    return Ok(RoleRetirement {
                        record_id,
                        effected_at: at,
                        result: RoleRetireResult::InvalidReason(error.to_string()),
                    })
                }
            };
            let role = role_id.to_string();
            let tenant = tenant_id.to_string();

            // Tenant-bound selection inside the guard, locked before the change.
            let found: Option<(String,)> = sqlx::query_as(
                "SELECT role_id FROM agent_roles WHERE role_id = $1 AND tenant_id = $2 FOR UPDATE",
            )
            .bind(&role)
            .bind(&tenant)
            .fetch_optional(&mut *conn)
            .await?;
            let retired_before: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = $1)",
            )
            .bind(&role)
            .fetch_one(&mut *conn)
            .await?;

            let (result, effect) = if found.is_none() {
                (
                    RoleRetireResult::NotFound,
                    AdministrativeOutcome::Refused {
                        code: AdministrativeRefusal::NotFound,
                        detail: bounded_detail("no enrolled role with that id in this tenant".into()),
                    },
                )
            } else if retired_before {
                (
                    RoleRetireResult::AlreadyRetired,
                    AdministrativeOutcome::NoOp {
                        detail: bounded_detail("the role was already retired".into()),
                    },
                )
            } else {
                sqlx::query(
                    "INSERT INTO role_retirements (role_id, tenant_id, retired_at, reason, record_id) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(&role)
                .bind(&tenant)
                .bind(crate::db::encode_utc_timestamp(at)?)
                .bind(reason.as_str())
                .bind(&record_id)
                .execute(&mut *conn)
                .await?;
                // Its authority in this tenant: active grants naming the role.
                // Foreign grants remain stored there; retirement is also a
                // principal-liveness fence, not a cross-tenant grant rewrite.
                let grants = sqlx::query(
                    "UPDATE authority_grants SET status = 'revoked', revoked_at = $3 \
                     WHERE tenant_id = $1 AND subject_kind = 'role' AND subject_id = $2 \
                       AND status = 'active'",
                )
                .bind(&tenant)
                .bind(&role)
                .bind(crate::db::encode_utc_timestamp(at)?)
                .execute(&mut *conn)
                .await?
                .rows_affected() as i64;
                // Its machine: every active certificate of the node that runs
                // its work (`role_execution`), bound to this tenant's nodes.
                let certificates = sqlx::query(
                    "UPDATE node_certificates c SET revoked_at = $3 \
                     WHERE c.revoked_at IS NULL \
                       AND c.node_id IN (SELECT e.node_id FROM role_execution e WHERE e.role_id = $2) \
                       AND EXISTS (SELECT 1 FROM nodes n \
                                   WHERE n.node_id = c.node_id AND n.tenant_id = $1)",
                )
                .bind(&tenant)
                .bind(&role)
                .bind(crate::db::encode_utc_timestamp(at)?)
                .execute(&mut *conn)
                .await?
                .rows_affected() as i64;
                // `PARTICIPATION.3.3` (DOC-0257 §7): the work its node still
                // waits for or holds is set aside, `role_retired`, so it leaves
                // the backlog instead of waiting for ever — its own contribute
                // work and revise work alike, the latter carrying a challenger's
                // admission no revocation of the role terminates. A consumed or
                // already dead-lettered row is left as it is.
                let quarantined = sqlx::query(
                    "UPDATE node_inbox i SET quarantined_at = $3, quarantine_reason = 'role_retired' \
                     WHERE i.tenant_id = $1 AND i.quarantined_at IS NULL \
                       AND (i.node_id = $2 OR i.node_id IN \
                            (SELECT e.node_id FROM role_execution e WHERE e.role_id = $2)) \
                       AND EXISTS (SELECT 1 FROM node_inbox_state s \
                                   WHERE s.node_id = i.node_id AND s.command_id = i.command_id \
                                     AND s.delivery_state NOT IN ('consumed', 'dead_lettered'))",
                )
                .bind(&tenant)
                .bind(&role)
                .bind(crate::db::encode_utc_timestamp(at)?)
                .execute(&mut *conn)
                .await?
                .rows_affected() as i64;
                // Once, even when nothing was active: a retired role's cached
                // node-side decisions must go stale with it.
                super::bump_revocation_epoch(&mut *conn, &tenant).await?;
                (
                    RoleRetireResult::Retired {
                        grants,
                        certificates,
                        quarantined,
                    },
                    AdministrativeOutcome::Applied {},
                )
            };

            record_administrative_effect_in_tx(
                &mut *conn,
                &AdministrativeEffectRecord {
                    record_id: record_id.parse().map_err(|_| {
                        GuardError::Storage(sqlx::Error::Protocol(
                            "the admission this effect names is not a record id".into(),
                        ))
                    })?,
                    tenant_id,
                    operation: AdministrativeOperation::RoleRetire { role_id },
                    submitted_reason: Some(reason),
                    outcome: effect,
                    effected_at: at,
                },
            )
            .await?;

            Ok(RoleRetirement {
                record_id,
                effected_at: at,
                result,
            })
        })
    })
    .await
}

/// Whether `role_id` is retired. The one question every refusal of a retired
/// role asks (`PARTICIPATION.3.2.1`).
pub(crate) async fn role_retired(
    connection: &mut sqlx::PgConnection,
    role_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = $1)")
        .bind(role_id)
        .fetch_one(connection)
        .await
}
