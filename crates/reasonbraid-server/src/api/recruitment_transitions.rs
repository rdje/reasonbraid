//! Call transitions retain their complete tenant coordination through commit.
//! Routing probes read IDs only; policy and effects use the guarded connection.

use std::collections::{BTreeSet, HashMap};

use reasonbraid_core::{
    actor_handle_for_subject, GrantAction, GrantSubject, ResourceTarget, TenantId, UtcTimestamp,
};
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

use super::{mint_card_in_tx, respondent_candidate, role_tenant_in_tx, ControlApiError};
use crate::authority::principal::principal_route;
use crate::authority::transaction::{
    database_now_utc_in_tx, transact_with_error, GuardMode, Limits, MAX_GUARDS,
};
use crate::authority::{authorize_in_tx, AuthorizationOutcome, CommandAuthz};
use crate::recruitment::{self, CallLock, CallRow, RecruitmentResponse};

/// Identity/provenance/node routing metadata, with no profile, authority,
/// agreement status, presence or other policy decoded before guard acquisition.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
struct RoleRoute {
    role_id: String,
    tenant_id: String,
    importing_tenant: Option<String>,
    origin_tenant: Option<String>,
    executes_on: Option<String>,
    node_tenant: Option<String>,
}

impl RoleRoute {
    fn coherent(&self) -> bool {
        if self
            .importing_tenant
            .as_ref()
            .is_some_and(|tenant| tenant != &self.tenant_id)
        {
            return false;
        }
        let expected_node_tenant = if self.executes_on.is_some() {
            self.origin_tenant.as_ref()
        } else {
            Some(&self.tenant_id)
        };
        expected_node_tenant.is_some()
            && self
                .node_tenant
                .as_ref()
                .is_none_or(|tenant| Some(tenant) == expected_node_tenant)
    }

    fn add_candidate_scopes(&self, scopes: &mut BTreeSet<TenantId>) -> Result<(), ControlApiError> {
        scopes.insert(tenant(&self.tenant_id)?);
        // A local execution binding uses no origin policy. Origin execution
        // re-resolves bilateral consent and presence in the bound node's tenant.
        if self.executes_on.is_some() {
            for value in [
                self.importing_tenant.as_deref(),
                self.origin_tenant.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                scopes.insert(tenant(value)?);
            }
        }
        if let Some(value) = &self.node_tenant {
            scopes.insert(tenant(value)?);
        }
        Ok(())
    }
}

fn tenant(value: &str) -> Result<TenantId, ControlApiError> {
    value.parse().map_err(|_| {
        ControlApiError::internal_with_log("invalid stored recruitment tenant route".to_owned())
    })
}

pub(super) async fn call_tenant<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    call_id: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT tenant_id FROM recruitment_calls WHERE call_id = $1")
        .bind(call_id)
        .fetch_optional(executor)
        .await
}

async fn role_routes<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    role_ids: &[String],
) -> Result<Vec<RoleRoute>, sqlx::Error> {
    sqlx::query_as(
        "SELECT r.role_id, r.tenant_id, ci.tenant_id AS importing_tenant, \
                ci.origin_tenant_id AS origin_tenant, ci.executes_on, \
                n.tenant_id AS node_tenant \
         FROM agent_roles r LEFT JOIN card_imports ci ON ci.role_id = r.role_id \
         LEFT JOIN nodes n ON n.node_id = COALESCE(ci.executes_on, r.role_id) \
         WHERE r.role_id = ANY($1) ORDER BY r.role_id",
    )
    .bind(role_ids)
    .fetch_all(executor)
    .await
}

async fn joiner_ids<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    call_id: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT respondent FROM recruitment_responses \
         WHERE call_id = $1 AND response_kind = 'join' ORDER BY respondent",
    )
    .bind(call_id)
    .fetch_all(executor)
    .await
}

fn close_scopes(
    call_tenant: TenantId,
    routes: &[RoleRoute],
) -> Result<BTreeSet<TenantId>, ControlApiError> {
    let own = call_tenant.to_string();
    let mut scopes = BTreeSet::from([call_tenant]);
    for route in routes {
        // A historical foreign `join` is not a local seat. Current foreign
        // replies are join_request; a malformed binding cannot supply a node.
        if route.tenant_id == own && route.coherent() {
            route.add_candidate_scopes(&mut scopes)?;
        }
    }
    Ok(scopes)
}

fn binding_changed() -> ControlApiError {
    ControlApiError::invalid_transition(
        "the call's execution bindings changed; inspect the call before retrying",
    )
}

/// Bind the row read to the declared tenant before decoding its expression.
async fn locked_call(
    conn: &mut PgConnection,
    call_id: &str,
    expected_tenant: &str,
    mode: CallLock,
) -> Result<CallRow, ControlApiError> {
    if let Some(call) =
        recruitment::call_locked_in_tenant(conn, call_id, expected_tenant, mode).await?
    {
        return Ok(call);
    }
    // Minimal existence/binding probe only. No foreign policy or row lock.
    if call_tenant(conn, call_id).await?.is_some() {
        return Err(binding_changed());
    }
    Err(ControlApiError::not_found(format!("no call `{call_id}`")))
}

/// A preliminary caller refusal is independent of target existence. Writers
/// still reload liveness after waits under their retained coordination scopes.
pub(super) async fn preliminary_role_check(
    pool: &PgPool,
    principal: &GrantSubject,
) -> Result<(), ControlApiError> {
    if let GrantSubject::Role(role) = principal {
        let mut conn = pool.acquire().await?;
        if crate::authority::role_retired(&mut conn, &role.to_string()).await? {
            return Err(super::retired_principal_error(&role.to_string()));
        }
    }
    Ok(())
}

pub(crate) async fn respond_to_call_core(
    pool: &PgPool,
    principal: &GrantSubject,
    call_id: &str,
    response: &RecruitmentResponse,
) -> Result<Value, ControlApiError> {
    let GrantSubject::Role(role) = principal else {
        return Err(ControlApiError::unauthorized(
            "only an enrolled role responds to a call",
        ));
    };
    let respondent = role.to_string();
    // Caller identity refusals must not depend on whether the target exists.
    // The guarded transaction still performs the fresh lifetime recheck below.
    let ids = vec![respondent.clone()];
    let initial_role = role_routes(pool, &ids).await?.pop();
    if initial_role.is_none() {
        return Err(ControlApiError::unauthorized(
            "only a principal enrolled in the call's tenant responds to it",
        ));
    }
    preliminary_role_check(pool, principal).await?;
    let Some(call_route) = call_tenant(pool, call_id).await? else {
        return Err(ControlApiError::not_found(format!("no call `{call_id}`")));
    };
    let call_scope = tenant(&call_route)?;
    let participation = matches!(response.kind(), "join" | "conditional_join");
    let mut scopes = BTreeSet::from([call_scope]);
    if let Some(route) = &initial_role {
        scopes.insert(tenant(&route.tenant_id)?);
        if participation {
            route.add_candidate_scopes(&mut scopes)?;
        }
    }
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| (*scope, GuardMode::Shared))
        .collect();
    let call_id = call_id.to_owned();
    let response = response.clone();
    transact_with_error(pool, &guards, Limits::default(), move |tx| {
        Box::pin(async move {
            let conn = tx.connection(call_scope, GuardMode::Shared)?;
            let call = locked_call(conn, &call_id, &call_route, CallLock::Shared).await?;
            let current_tenant = role_tenant_in_tx(conn, &respondent).await?;
            // Establish visibility before candidate, retirement or response-kind
            // errors. An unoffered foreign caller receives the absent-call shape.
            if current_tenant.as_deref() != Some(call.tenant_id.as_str()) {
                let offered: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM recruitment_offers WHERE call_id = $1 AND role_id = $2)",
                )
                .bind(&call_id)
                .bind(&respondent)
                .fetch_one(&mut *conn)
                .await?;
                if !offered {
                    return Err(ControlApiError::not_found(format!("no call `{call_id}`")));
                }
            }
            if current_tenant.as_deref() != initial_role.as_ref().map(|r| r.tenant_id.as_str()) {
                return Err(binding_changed());
            }
            let Some(respondent_tenant) = current_tenant else {
                return Err(ControlApiError::unauthorized(
                    "only a principal enrolled in the call's tenant responds to it",
                ));
            };
            if crate::authority::role_retired(conn, &respondent).await? {
                return Err(super::retired_principal_error(&respondent));
            }
            if participation {
                let current_role = role_routes(&mut *conn, &ids).await?.pop();
                if current_role != initial_role {
                    return Err(binding_changed());
                }
                if current_role.as_ref().is_none_or(|route| !route.coherent()) {
                    return Err(ControlApiError::unauthorized(
                        "the respondent has no enrolled node/profile",
                    ));
                }
            }
            let foreign = respondent_tenant != call.tenant_id;
            if foreign {
                let old_answer = "only a principal enrolled in the call's tenant responds to it";
                if !matches!(response, RecruitmentResponse::Join) {
                    return Err(ControlApiError::unauthorized(old_answer));
                }
                if !crate::federation::has_effective_recruitment_agreement_in_tx(
                    conn,
                    &call.tenant_id,
                    &respondent_tenant,
                )
                .await?
                {
                    return Err(ControlApiError::unauthorized(format!(
                        "no effective recruitment agreement between the call's tenant and `{respondent_tenant}` — \
                         a join request carries the role's card, and a card crosses only under one"
                    )));
                }
            }
            if call.status != "open" {
                return Err(ControlApiError::invalid_transition(format!("the call is {}", call.status)));
            }
            let at = database_now_utc_in_tx(conn).await?;
            if at > UtcTimestamp::from(call.join_deadline) {
                return Err(ControlApiError::invalid_transition("the join deadline has passed"));
            }
            if at > UtcTimestamp::from(call.expires_at) {
                return Err(ControlApiError::invalid_transition("the call has expired"));
            }
            if response.kind() == "recommend" && !call.recommendations_allowed {
                return Err(ControlApiError::invalid_command("this call does not allow recommendations"));
            }
            let expression: crate::matching::EligibilityExpression =
                serde_json::from_value(call.expression).map_err(|e| {
                    ControlApiError::internal_with_log(format!("stored expression unreadable: {e}"))
                })?;
            if participation {
                let Some((candidate, _)) = respondent_candidate(&mut *conn, &respondent, at).await? else {
                    return Err(ControlApiError::unauthorized("the respondent has no enrolled node/profile"));
                };
                let verdict = crate::matching::eligible(&expression, &candidate, at);
                if !verdict.eligible {
                    return Err(ControlApiError::unauthorized(format!(
                        "the respondent is ineligible: {}", verdict.reasons.join("; ")
                    )));
                }
            }
            if foreign {
                let minted_at = database_now_utc_in_tx(conn).await?;
                let Some((card, digest)) = mint_card_in_tx(conn, &respondent, minted_at).await? else {
                    return Err(ControlApiError::unauthorized(
                        "the respondent has no profile to export with its request",
                    ));
                };
                recruitment::record_join_request(
                    conn,
                    &call_id,
                    &respondent,
                    &json!({ "origin_tenant_id": respondent_tenant, "card": card, "digest": digest }),
                )
                .await?;
                return Ok(json!({ "call_id": call_id, "respondent": respondent, "response": "join_request" }));
            }
            recruitment::record_response(conn, &call_id, &respondent, &response).await?;
            Ok(json!({ "call_id": call_id, "respondent": respondent, "response": response.kind() }))
        })
    })
    .await
}

/// Both admission records remain on a business refusal, including the minimum.
/// A storage error propagates so an incomplete audit cannot accompany a panel.
async fn admit_close(
    conn: &mut PgConnection,
    principal: &GrantSubject,
    call: &CallRow,
    call_scope: TenantId,
    at: UtcTimestamp,
) -> Result<bool, ControlApiError> {
    let actor = actor_handle_for_subject(principal);
    let named = call.initiator == actor.to_string();
    let is_initiator = if named {
        let thread_id = call.thread_id.parse().map_err(|_| {
            ControlApiError::internal_with_log("invalid stored call thread route".to_owned())
        })?;
        let authz = CommandAuthz {
            actor,
            principal: principal.clone(),
            delegation: None,
            action: GrantAction::ThreadInvite,
            target: ResourceTarget::Thread {
                tenant_id: call_scope,
                thread_id,
            },
        };
        matches!(
            authorize_in_tx(&mut *conn, &authz, at).await?,
            AuthorizationOutcome::Allowed { .. }
        )
    } else {
        false
    };
    let authz = CommandAuthz {
        actor,
        principal: principal.clone(),
        delegation: None,
        action: GrantAction::TenantAdmin,
        target: ResourceTarget::Tenant {
            tenant_id: call_scope,
        },
    };
    let is_owner = match authorize_in_tx(&mut *conn, &authz, at).await? {
        AuthorizationOutcome::Allowed { .. } => true,
        AuthorizationOutcome::Denied { .. } => {
            crate::telemetry::metrics().incr("authorization_denials");
            false
        }
    };
    Ok(is_initiator || is_owner)
}

pub(super) async fn close_call_core(
    pool: &PgPool,
    principal: &GrantSubject,
    call_id: &str,
) -> Result<Value, ControlApiError> {
    preliminary_role_check(pool, principal).await?;
    let Some(call_route) = call_tenant(pool, call_id).await? else {
        return Err(ControlApiError::not_found(format!("no call `{call_id}`")));
    };
    let call_scope = tenant(&call_route)?;
    let initial_joiners = joiner_ids(pool, call_id).await?;
    let initial_routes = role_routes(pool, &initial_joiners).await?;
    let initial_principal = {
        let mut conn = pool.acquire().await?;
        principal_route(&mut conn, principal).await?
    };
    let principal_scopes = initial_principal.scopes(call_scope);
    let mut scopes = close_scopes(call_scope, &initial_routes)?;
    scopes.extend(&principal_scopes);
    if scopes.len() > MAX_GUARDS {
        // This context only admits a bounded refusal. It never evaluates
        // foreign candidates or writes a panel under an incomplete guard set.
        scopes = principal_scopes;
    }
    let guards: Vec<_> = scopes
        .iter()
        .map(|scope| {
            (
                *scope,
                if *scope == call_scope {
                    GuardMode::Exclusive
                } else {
                    GuardMode::Shared
                },
            )
        })
        .collect();
    let call_id = call_id.to_owned();
    let principal = principal.clone();
    // The inner Result deliberately commits authority/domain refusals and
    // their admissions. SQL/guard/commit failures remain outer errors.
    let outcome: Result<Value, ControlApiError> =
        transact_with_error(pool, &guards, Limits::default(), move |tx| {
            Box::pin(async move {
                let conn = tx.connection(call_scope, GuardMode::Exclusive)?;
                let call = locked_call(conn, &call_id, &call_route, CallLock::Exclusive).await?;
                let current_principal = principal_route(conn, &principal).await?;
                let caller_tenant: Option<String> = match &principal {
                    GrantSubject::Role(_) => current_principal.enrollment.map(|id| id.to_string()),
                    GrantSubject::Human(human) => sqlx::query_scalar(
                        "SELECT tenant_id FROM human_principals WHERE principal_id = $1",
                    )
                    .bind(human.to_string())
                    .fetch_optional(&mut *conn)
                    .await?,
                };
                let mut visible = call.initiator == actor_handle_for_subject(&principal).to_string()
                    || caller_tenant.as_deref() == Some(call.tenant_id.as_str());
                if !visible {
                    if let GrantSubject::Role(role) = &principal {
                        visible = sqlx::query_scalar(
                            "SELECT EXISTS (SELECT 1 FROM recruitment_offers WHERE call_id = $1 AND role_id = $2)",
                        )
                        .bind(&call_id)
                        .bind(role.to_string())
                        .fetch_one(&mut *conn)
                        .await?;
                    }
                }
                if current_principal.enrollment != initial_principal.enrollment
                    || !current_principal.scopes(call_scope).is_subset(&scopes)
                {
                    return Err(if visible {
                        ControlApiError::invalid_transition(
                            "the calling principal's tenant bindings changed; inspect the call before retrying",
                        )
                    } else {
                        ControlApiError::not_found(format!("no call `{call_id}`"))
                    });
                }
                if let GrantSubject::Role(role) = &principal {
                    if crate::authority::role_retired(conn, &role.to_string()).await? {
                        return Err(if visible {
                            super::retired_principal_error(&role.to_string())
                        } else {
                            ControlApiError::not_found(format!("no call `{call_id}`"))
                        });
                    }
                }
                // Visibility selects the refusal shape; only actual close
                // authority permits disclosure of the call's current state.
                let at = database_now_utc_in_tx(conn).await?;
                if !admit_close(conn, &principal, &call, call_scope, at).await? {
                    return Ok(Err(if visible {
                        ControlApiError::unauthorized(
                            "only the initiator or the tenant owner closes the call",
                        )
                    } else {
                        ControlApiError::not_found(format!("no call `{call_id}`"))
                    }));
                }
                if call.status != "open" {
                    // Preserve the authorized closed-call no-admission outcome:
                    // tentative admissions roll back with this outer error.
                    return Err(ControlApiError::invalid_transition(format!("the call is {}", call.status)));
                }
                let joiners = joiner_ids(&mut *conn, &call_id).await?;
                let routes = role_routes(&mut *conn, &joiners).await?;
                let mut current_scopes = close_scopes(call_scope, &routes)?;
                current_scopes.extend(current_principal.scopes(call_scope));
                if current_scopes.len() > MAX_GUARDS {
                    return Ok(Err(ControlApiError::invalid_command(format!(
                        "the call requires {} tenant scopes; one close supports at most {MAX_GUARDS}",
                        current_scopes.len()
                    ))));
                }
                if !current_scopes.is_subset(&scopes) {
                    return Ok(Err(binding_changed()));
                }
                let expression: crate::matching::EligibilityExpression =
                    serde_json::from_value(call.expression.clone()).map_err(|e| {
                        ControlApiError::internal_with_log(format!("stored expression unreadable: {e}"))
                    })?;
                let at = database_now_utc_in_tx(conn).await?;
                let mut candidates = Vec::new();
                let mut facts = HashMap::new();
                for route in routes {
                    if route.tenant_id != call_route || !route.coherent() {
                        continue;
                    }
                    if let Some((candidate, _)) = respondent_candidate(&mut *conn, &route.role_id, at).await? {
                        let verdict = crate::matching::eligible(&expression, &candidate, at);
                        candidates.push((candidate, verdict));
                    }
                    let lineage: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
                        "SELECT provider, model, harness FROM incarnations \
                         WHERE node_id = (SELECT node_id FROM role_execution WHERE role_id = $1) \
                         ORDER BY valid_from DESC LIMIT 1",
                    )
                    .bind(&route.role_id)
                    .fetch_optional(&mut *conn)
                    .await?;
                    let (provider, model_family, harness) = lineage.unwrap_or((None, None, None));
                    facts.insert(route.role_id.clone(), crate::dependence::MemberFacts {
                        role_id: route.role_id,
                        provider,
                        model_family,
                        harness,
                        lineage: None,
                        owner: Some(call.tenant_id.clone()),
                    });
                }
                let mut ranked = crate::matching::rank_with_dependence(
                    &expression, &candidates, &Default::default(), Some(&facts),
                );
                if (ranked.len() as i32) < call.min_participants {
                    return Ok(Err(ControlApiError::invalid_transition(format!(
                        "the panel needs at least {} eligible joiners: {} remain eligible of {} who joined",
                        call.min_participants, ranked.len(), joiners.len()
                    ))));
                }
                ranked.truncate(call.max_participants as usize);
                let indicators = crate::dependence::dependence_indicators(
                    &ranked.iter().filter_map(|r| facts.get(&r.role_id).cloned()).collect::<Vec<_>>(),
                );
                recruitment::snapshot_panel(conn, &call_id, &ranked, &indicators).await?;
                Ok(Ok(json!({
                    "call_id": call_id,
                    "status": "closed",
                    "panel": ranked.iter().map(|r| r.role_id.clone()).collect::<Vec<_>>(),
                })))
            })
        })
        .await?;
    outcome
}
