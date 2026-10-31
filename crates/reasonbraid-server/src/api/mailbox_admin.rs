//! Explicit additional mandates on the ordinary development-principal surface.

use super::*;
use crate::authority::transaction::{transact_with_error, Limits};
use crate::mailbox::grants;
use reasonbraid_core::{AdministrativeReason, AdministrativeRefusal, EventId};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HandleGrantRequest {
    tenant_id: TenantId,
    recipient_role: AgentRoleId,
    request_id: EventId,
    requested_expires_at: DateTime<Utc>,
    reason: AdministrativeReason,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PolicyQuery {
    tenant_id: TenantId,
}

/// Existing direct inspection admission commits before the single-snapshot
/// DATA query. It does not retain a guard across that query or create a policy.
pub(super) async fn inspect_policy(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    path: Result<Path<AgentRoleId>, axum::extract::rejection::PathRejection>,
    query: Result<Query<PolicyQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let Path(recipient) = path.map_err(|_| {
        ControlApiError::invalid_command("the recipient path requires a strict role identifier")
    })?;
    let Query(PolicyQuery { tenant_id: tenant }) = query.map_err(|_| {
        ControlApiError::invalid_command("the policy query requires only a strict tenant_id")
    })?;
    let own = reader_tenant(&state.pool, &principal).await?;
    if own.as_deref() != Some(tenant.to_string().as_str()) {
        return Err(ControlApiError::unauthorized(
            "an enrolled principal of this tenant is required",
        ));
    }
    super::inspect_tenant_admin(
        &state,
        &principal,
        tenant,
        reasonbraid_core::TenantAdminInspection::MailboxPolicy {
            recipient_role: recipient,
        },
        move |pool| selected_policy_body(pool, tenant, recipient),
    )
    .await
}

async fn selected_policy_body(
    pool: PgPool,
    tenant: TenantId,
    recipient: AgentRoleId,
) -> Result<Json<Value>, ControlApiError> {
    use crate::mailbox::policy::Selection;
    let selected = crate::mailbox::policy::read_selected(&pool, tenant, recipient)
        .await?
        .ok_or_else(|| ControlApiError::not_found("no recipient role of this tenant"))?;
    let (policy, allocation) = match selected {
        Selection::Unconfigured => (Value::Null, Value::Null),
        Selection::Configured { policy, allocation } => (
            serde_json::to_value(policy)
                .map_err(|error| ControlApiError::internal_with_log(error.to_string()))?,
            serde_json::to_value(allocation)
                .map_err(|error| ControlApiError::internal_with_log(error.to_string()))?,
        ),
    };
    Ok(Json(
        json!({"tenant_id":tenant,"recipient_role":recipient,"policy":policy,"allocation":allocation}),
    ))
}

fn grant_error(error: grants::Error) -> ControlApiError {
    match error {
        grants::Error::Guard(error) => error.into(),
        grants::Error::Site(site::Error::Sql(error)) => error.into(),
        grants::Error::Grant(GrantCreateError::Transaction(error)) => error.into(),
        grants::Error::Grant(GrantCreateError::Storage(error)) => error.into(),
        grants::Error::UnknownIssuer => {
            ControlApiError::unauthorized("an enrolled requesting human of this tenant is required")
        }
        error => ControlApiError::internal_with_log(format!("Handle grant issuance: {error}")),
    }
}

/// POST /v1/admin/mailbox/handle-grants. The resolved human is the issuer;
/// grant fields and authority cannot be selected through request extensions.
/// Confirmed runner return precedes every response and receipt header.
pub(super) async fn issue_handle_grant(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    ApiJson(request): ApiJson<HandleGrantRequest>,
) -> Result<Response, ControlApiError> {
    let GrantSubject::Human(principal) = resolve_principal(&headers)? else {
        return Err(ControlApiError::unauthorized(
            "additional Handle issuance requires a requesting human",
        ));
    };
    let (tenant, request_id) = (request.tenant_id, request.request_id);
    // Bind the actual human's immutable enrollment before touching the body
    // tenant's guard. Otherwise its FK failure would distinguish a nonexistent
    // tenant from an existing foreign one. The writer rechecks own enrollment
    // under the actual guard; this minimal route read grants no permission.
    let own = reader_tenant(&state.pool, &GrantSubject::Human(principal)).await?;
    if own.as_deref() != Some(tenant.to_string().as_str()) {
        return Err(ControlApiError::unauthorized(
            "an enrolled requesting human of this tenant is required",
        ));
    }
    let outcome = transact_with_error(
        &state.pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                crate::mailbox::grants::issue_in_tx(
                    context,
                    &grants::Request {
                        tenant,
                        principal,
                        recipient: request.recipient_role,
                        request: request_id,
                        requested_expires_at: request.requested_expires_at,
                        reason: request.reason,
                    },
                )
                .await
            })
        },
    )
    .await
    .map_err(grant_error)?;
    let mut response = match outcome.change {
        grants::Change::Issued(grant) => (
            StatusCode::CREATED,
            Json(json!({"tenant_id":tenant,"request_id":request_id,"outcome":"issued","grant":grant})),
        )
            .into_response(),
        grants::Change::Existing(grant) => Json(json!({
            "tenant_id":tenant,"request_id":request_id,"outcome":"existing","grant":grant,
        }))
        .into_response(),
        grants::Change::Denied { .. } => {
            crate::telemetry::metrics().incr("authorization_denials");
            ControlApiError::unauthorized(
                "current tenant administration and specific site authority are required",
            )
            .into_response()
        }
        grants::Change::Refused { code, detail } => ControlApiError {
            status: match code {
                AdministrativeRefusal::InvalidCommand => StatusCode::BAD_REQUEST,
                AdministrativeRefusal::InvalidTransition => StatusCode::CONFLICT,
                AdministrativeRefusal::NotFound => StatusCode::NOT_FOUND,
                AdministrativeRefusal::Unauthorized => StatusCode::FORBIDDEN,
            },
            code: code.as_str(),
            message: detail.into(),
        }
        .into_response(),
    };
    for (name, id) in [
        (
            "x-reasonbraid-authorization",
            outcome.authorization_record_id,
        ),
        ("x-reasonbraid-site-audit", outcome.site_audit_id),
    ] {
        if let Some(id) = id {
            let value = axum::http::HeaderValue::from_str(&id).map_err(|error| {
                ControlApiError::internal_with_log(format!("Handle receipt encoding: {error}"))
            })?;
            response.headers_mut().insert(name, value);
        }
    }
    Ok(response)
}

#[cfg(test)]
pub(crate) mod tests;
