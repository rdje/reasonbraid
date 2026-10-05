//! Open routing reads minimal IDs under A; the complete final context owns
//! fresh invitation admission, directory policy, refusals and effects together.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use reasonbraid_core::{
    actor_handle_for_subject, GrantAction, GrantSubject, ResourceTarget, TenantId, ThreadId,
};
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

use super::{ControlApiError, OpenCallRequest, StormRefusal};
use crate::authority::transaction::{
    database_now_in_tx, transact_with_error, GuardError, GuardMode, Limits, MAX_GUARDS,
};
use crate::authority::{authorize_in_tx, AuthorizationOutcome, CommandAuthz};
use crate::{recruitment, threads};

#[derive(Clone, PartialEq, Eq)]
struct PrincipalRoute {
    enrollment: Option<TenantId>,
    retirement: Option<TenantId>,
}

impl PrincipalRoute {
    fn scopes(&self, target: TenantId) -> BTreeSet<TenantId> {
        [Some(target), self.enrollment, self.retirement]
            .into_iter()
            .flatten()
            .collect()
    }
}

fn stored_tenant(value: String) -> Result<TenantId, ControlApiError> {
    value.parse().map_err(|_| {
        ControlApiError::internal_with_log("invalid stored open tenant route".to_owned())
    })
}

/// Identity/retirement tenant IDs only, without evaluating foreign policy.
async fn principal_route(
    conn: &mut PgConnection,
    principal: &GrantSubject,
) -> Result<PrincipalRoute, ControlApiError> {
    let GrantSubject::Role(role) = principal else {
        return Ok(PrincipalRoute {
            enrollment: None,
            retirement: None,
        });
    };
    let enrollment: Option<String> =
        sqlx::query_scalar("SELECT tenant_id FROM agent_roles WHERE role_id = $1")
            .bind(role.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    let retirement: Option<String> =
        sqlx::query_scalar("SELECT tenant_id FROM role_retirements WHERE role_id = $1")
            .bind(role.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    Ok(PrincipalRoute {
        enrollment: enrollment.map(stored_tenant).transpose()?,
        retirement: retirement.map(stored_tenant).transpose()?,
    })
}

/// Both contexts spend the same operation budget. The canonical owner alone
/// times each COMMIT, preserving its unconfirmed-outcome error distinction.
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

fn binding_changed() -> ControlApiError {
    ControlApiError::invalid_transition(
        "the call's tenant bindings changed; inspect the target before retrying",
    )
}

async fn partner_scopes(
    conn: &mut PgConnection,
    tenant: &str,
    federated: bool,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<BTreeSet<TenantId>, ControlApiError> {
    recruitment::potential_directory_partners(conn, tenant, federated, at)
        .await?
        .into_iter()
        .map(stored_tenant)
        .collect()
}

/// Business errors are callback values and commit their applicable admission;
/// SQL/binding errors after a write escape and roll the entire operation back.
pub(super) async fn open_call_core(
    pool: &PgPool,
    principal: GrantSubject,
    req: OpenCallRequest,
) -> Result<Value, ControlApiError> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let tenant: TenantId = req
        .tenant_id
        .parse()
        .map_err(|_| ControlApiError::invalid_command("tenant_id is malformed"))?;
    let thread: ThreadId = req
        .thread_id
        .parse()
        .map_err(|_| ControlApiError::invalid_command("thread_id is malformed"))?;
    let federated = req.expression.scope == crate::profiles::ReaderClass::Network;
    let routing_principal = principal.clone();
    let routing_tenant = tenant.to_string();
    let (initial_principal, initial_partners) = transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        remaining_limits(deadline)?,
        move |tx| {
            Box::pin(async move {
                let conn = tx.connection(tenant, GuardMode::Shared)?;
                let route = principal_route(conn, &routing_principal).await?;
                let at = database_now_in_tx(conn).await?;
                let partners = partner_scopes(conn, &routing_tenant, federated, at).await?;
                Ok::<_, ControlApiError>((route, partners))
            })
        },
    )
    .await?;
    let principal_scopes = initial_principal.scopes(tenant);
    let mut scopes = principal_scopes.clone();
    scopes.extend(initial_partners);
    if scopes.len() > MAX_GUARDS {
        // A bounded refusal context never evaluates uncovered foreign policy.
        scopes = principal_scopes;
    }
    let guards: Vec<_> = scopes.iter().map(|id| (*id, GuardMode::Shared)).collect();
    transact_with_error(pool, &guards, remaining_limits(deadline)?, move |tx| {
        Box::pin(async move {
            let conn = tx.connection(tenant, GuardMode::Shared)?;
            let tenant_wire = tenant.to_string();
            let thread_wire = thread.to_string();
            let initiator = actor_handle_for_subject(&principal).to_string();
            recruitment::serialize_opens(conn, &tenant_wire, &initiator).await?;
            let current_principal = principal_route(conn, &principal).await?;
            if current_principal.enrollment != initial_principal.enrollment
                || !current_principal.scopes(tenant).is_subset(&scopes)
            {
                return Ok(Err(binding_changed()));
            }
            if let GrantSubject::Role(role) = &principal {
                if crate::authority::role_retired(conn, &role.to_string()).await? {
                    return Ok(Err(crate::api::retired_principal_error(&role.to_string())));
                }
            }
            let authz = CommandAuthz {
                actor: actor_handle_for_subject(&principal),
                principal: principal.clone(),
                delegation: None,
                action: GrantAction::ThreadInvite,
                target: ResourceTarget::Thread {
                    tenant_id: tenant,
                    thread_id: thread,
                },
            };
            let at = database_now_in_tx(conn).await?;
            if let AuthorizationOutcome::Denied { reason, record_id } =
                authorize_in_tx(&mut *conn, &authz, at).await?
            {
                crate::telemetry::metrics().incr("authorization_denials");
                return Ok(Err(ControlApiError::unauthorized(format!(
                    "authorization denied ({record_id}): {reason}"
                ))));
            }
            crate::rls::set_tenant_claim(&mut *conn, &tenant_wire).await?;
            let row: Option<Value> = sqlx::query_scalar(
                "SELECT state FROM aggregate_state \
                 WHERE tenant_id = $1 AND aggregate_id = $2 AND aggregate_type = 'thread'",
            )
            .bind(&tenant_wire)
            .bind(&thread_wire)
            .fetch_optional(&mut *conn)
            .await?;
            let Some(state) = row else {
                return Ok(Err(ControlApiError::scope_hidden()));
            };
            let projection: threads::ThreadProjection = serde_json::from_value(state).map_err(|e| {
                ControlApiError::internal_with_log(format!("corrupt stored thread state: {e}"))
            })?;
            if let Some(grant) = &projection.initiating_grant {
                let audience: Option<Option<Value>> = sqlx::query_scalar(
                    "SELECT auto_bounds->'audience' FROM authority_grants \
                     WHERE tenant_id = $1 AND grant_id = $2",
                )
                .bind(&tenant_wire)
                .bind(grant)
                .fetch_optional(&mut *conn)
                .await?;
                let Some(audience) = audience else {
                    return Ok(Err(ControlApiError::unauthorized(
                        "the thread's initiating grant is not bound to this tenant",
                    )));
                };
                if let Some(audience) = audience {
                    let audience: reasonbraid_core::Audience =
                        serde_json::from_value(audience).map_err(|e| {
                            ControlApiError::internal_with_log(format!("stored audience unreadable: {e}"))
                        })?;
                    if !crate::api::audience_admits(audience, req.expression.scope) {
                        return Ok(Err(ControlApiError::unauthorized(format!(
                            "the initiating grant's audience bound refuses: the call's scope `{}` is wider than `{}`",
                            serde_json::to_value(req.expression.scope).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(),
                            serde_json::to_value(audience).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default(),
                        ))));
                    }
                }
            }
            if req.min_participants < 1 || req.max_participants < req.min_participants {
                return Ok(Err(ControlApiError::invalid_command(
                    "min_participants must be ≥ 1 and max_participants ≥ min_participants",
                )));
            }
            // Admission recording and target reads can wait. Scope refusal must
            // use the current routes, not the earlier authority decision time.
            let scope_at = database_now_in_tx(conn).await?;
            let mut required = current_principal.scopes(tenant);
            required.extend(partner_scopes(conn, &tenant_wire, federated, scope_at).await?);
            if required.len() > MAX_GUARDS {
                return Ok(Err(ControlApiError::invalid_command(
                    "the call requires more than eight tenant scopes",
                )));
            }
            if !required.is_subset(&scopes) {
                return Ok(Err(binding_changed()));
            }

            let refused_by = principal.id_string();
            for (own_tenant, limit, control, message) in [
                (
                    true,
                    recruitment::MAX_OPEN_CALLS_PER_TENANT,
                    "open_calls_per_tenant",
                    "the tenant's",
                ),
                (
                    false,
                    recruitment::MAX_OPEN_CALLS_PER_INITIATOR,
                    "open_calls_per_initiator",
                    "the initiator's",
                ),
            ] {
                let count = if own_tenant {
                    recruitment::open_calls_by(conn, Some(&tenant_wire), None).await?
                } else {
                    recruitment::open_calls_by(conn, None, Some(&initiator)).await?
                };
                if count >= limit {
                    return Ok(Err(crate::api::record_storm_refusal(
                        &mut *conn,
                        StormRefusal {
                            tenant_id: &tenant_wire,
                            initiator: &refused_by,
                            control,
                            limit_value: Some(limit),
                            target: Some(&thread_wire),
                        },
                        format!("{message} open-call fan-out limit ({limit}) is reached"),
                    )
                    .await?));
                }
            }
            let expression = serde_json::to_value(&req.expression)
                .map_err(|e| ControlApiError::invalid_command(format!("expression: {e}")))?;
            let call_id = recruitment::open_call(
                conn,
                recruitment::OpenCallParams {
                    tenant_id: &tenant_wire,
                    thread_id: &thread_wire,
                    initiator: &initiator,
                    expression: &expression,
                    min_participants: req.min_participants,
                    max_participants: req.max_participants,
                    recommendations_allowed: req.recommendations_allowed,
                    join_deadline: req.join_deadline,
                    expires_at: req.expires_at,
                },
            )
            .await?;
            // The INSERT can wait. Re-sample time/routes before evaluating any
            // recipient policy; a newly uncovered route rolls back all writes.
            let at = database_now_in_tx(conn).await?;
            let mut advertisement = partner_scopes(conn, &tenant_wire, federated, at).await?;
            advertisement.insert(tenant);
            if !advertisement.is_subset(&scopes) {
                return Err(binding_changed());
            }
            let allowed: Vec<_> = advertisement.iter().map(ToString::to_string).collect();
            let offered = recruitment::offer_to_scoped_subscribers(
                conn, &call_id, &tenant_wire, &req.expression.interests, &allowed, at,
            )
            .await?;
            Ok(Ok(json!({
                "call_id": call_id,
                "thread_id": thread_wire,
                "status": "open",
                "offered_to": offered,
            })))
        })
    })
    .await?
}
