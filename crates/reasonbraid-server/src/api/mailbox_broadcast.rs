//! One authorized broadcast commits ordinary mailbox deliveries and their receipt.

use std::{collections::BTreeMap, sync::Arc};

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use reasonbraid_core::{actor_handle_for_subject, GrantAction, ResourceTarget, TenantId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{
    mailbox_owner, message_send_error, message_send_refusal, resolve_principal,
    retired_principal_error, unrepresentable, ApiJson, ApiState, ControlApiError,
};
use crate::{
    authority::{self, transaction::GuardMode, AuthorizationOutcome, CommandAuthz},
    messages::{self, Draft, SendOutcome},
    quota::{self, QuotaError},
};

/// Bound the work done under a single control request and sender quota lock.
const MAX_RECIPIENTS: usize = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BroadcastRequest {
    body: String,
    idempotency_key: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preferences {
    enabled: bool,
}

pub(super) async fn preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Preferences>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let role = principal.id_string();
    let enabled = sqlx::query_scalar(
        "SELECT mailbox_broadcasts_enabled FROM agent_roles WHERE tenant_id = $1 AND role_id = $2
         AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = $2)",
    )
    .bind(tenant)
    .bind(&role)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| retired_principal_error(&role))?;
    Ok(Json(Preferences { enabled }))
}

pub(super) async fn set_preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    ApiJson(preferences): ApiJson<Preferences>,
) -> Result<Json<Preferences>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let tenant_id: TenantId = tenant.parse().map_err(|_| {
        ControlApiError::internal_with_log(format!("stored tenant id `{tenant}` is malformed"))
    })?;
    let role = principal.id_string();
    let mut tx = crate::db::begin(&state.pool).await?;
    // Order participation changes against whole broadcast transactions.
    authority::transaction::acquire_in_tx(&mut tx, tenant_id, GuardMode::Exclusive).await?;
    let enabled = sqlx::query_scalar(
        "UPDATE agent_roles SET mailbox_broadcasts_enabled = $3 WHERE tenant_id = $1 AND role_id = $2
         AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = $2)
         RETURNING mailbox_broadcasts_enabled",
    )
    .bind(tenant)
    .bind(&role)
    .bind(preferences.enabled)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| retired_principal_error(&role))?;
    tx.commit().await?;
    Ok(Json(Preferences { enabled }))
}

pub(super) async fn send(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    ApiJson(request): ApiJson<BroadcastRequest>,
) -> Result<Response, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let draft = Draft {
        recipient_role: "",
        kind: "other",
        body: &request.body,
        reply_to: None,
        idempotency_key: &request.idempotency_key,
        expires_in_seconds: None,
    };
    messages::check(&draft).map_err(|error| ControlApiError::invalid_command(error.to_string()))?;
    if draft.body.contains('\0') || draft.idempotency_key.contains('\0') {
        return Err(unrepresentable());
    }

    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let tenant_id: TenantId = tenant.parse().map_err(|_| {
        ControlApiError::internal_with_log(format!("stored tenant id `{tenant}` is malformed"))
    })?;
    let sender = principal.id_string();
    let fingerprint: [u8; 32] = Sha256::digest(request.body.as_bytes()).into();
    let mut tx = crate::db::begin(&state.pool).await?;
    authority::transaction::acquire_in_tx(&mut tx, tenant_id, GuardMode::Shared).await?;
    if authority::role_retired(&mut tx, &sender).await? {
        return Err(ControlApiError::unauthorized(
            "A retired role cannot broadcast.",
        ));
    }

    // The existing sender quota row serializes this request with other sends
    // from the same role. Read the receipt after the wait so a concurrent
    // repeat observes the original committed result instead of a new audience.
    let configured = quota::lock_sender_in_tx(&mut tx, &tenant, &sender).await?;
    let stored: Option<(Vec<u8>, Value)> = sqlx::query_as(
        "SELECT request_fingerprint, receipt FROM mailbox_broadcast_receipts
         WHERE tenant_id = $1 AND sender_role = $2 AND request_key = $3",
    )
    .bind(&tenant)
    .bind(&sender)
    .bind(&request.idempotency_key)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((original, mut receipt)) = stored {
        if original.as_slice() != fingerprint {
            return Err(ControlApiError {
                status: StatusCode::CONFLICT,
                code: "idempotency_mismatch",
                message: "This key already names a different broadcast.".into(),
            });
        }
        receipt["replayed"] = json!(true);
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(receipt)).into_response());
    }

    let at = authority::transaction::database_now_in_tx(&mut tx).await?;
    let authz = CommandAuthz {
        actor: actor_handle_for_subject(&principal),
        principal: principal.clone(),
        delegation: None,
        action: GrantAction::MessageSend,
        target: ResourceTarget::Tenant { tenant_id },
    };
    if let AuthorizationOutcome::Denied { reason, record_id } =
        authority::authorize_in_tx(&mut *tx, &authz, at.into()).await?
    {
        tx.commit().await?;
        return Err(ControlApiError::unauthorized(format!(
            "authorization denied ({record_id}): {reason}"
        )));
    }
    if !configured {
        tx.commit().await?;
        return Err(ControlApiError::quota_unconfigured(
            QuotaError::Unconfigured {
                scope_kind: quota::SCOPE_SENDER.to_owned(),
                scope_id: sender,
            }
            .to_string(),
        ));
    }

    let recipients: Vec<String> = sqlx::query_scalar(
        "SELECT peer.role_id FROM agent_roles peer
         WHERE peer.tenant_id = $1 AND peer.role_id <> $2 AND peer.mailbox_broadcasts_enabled
           AND NOT EXISTS (SELECT 1 FROM role_retirements retired WHERE retired.role_id = peer.role_id)
         ORDER BY peer.role_id LIMIT $3",
    )
    .bind(&tenant)
    .bind(&sender)
    .bind((MAX_RECIPIENTS + 1) as i64)
    .fetch_all(&mut *tx)
    .await?;
    if recipients.len() > MAX_RECIPIENTS {
        return Err(ControlApiError::invalid_command(format!(
            "A broadcast supports up to {MAX_RECIPIENTS} eligible peers. This request queued no messages."
        )));
    }

    let mut deliveries = Vec::with_capacity(recipients.len());
    let mut refusals = BTreeMap::<&'static str, usize>::new();
    for recipient in &recipients {
        // The entire broadcast and its receipt commit together. Copies use
        // ordinary fresh send keys, leaving a separate namespace for the
        // caller's broadcast key and no partial progress to recover.
        let delivery_key = uuid::Uuid::now_v7().to_string();
        let delivery = Draft {
            recipient_role: recipient,
            idempotency_key: &delivery_key,
            ..draft
        };
        match messages::send::send_in_tx(&mut tx, tenant_id, &principal, &delivery)
            .await
            .map_err(message_send_error)?
        {
            SendOutcome::Inserted { message, at, .. } => {
                deliveries.push(message.receipt(at.into()))
            }
            SendOutcome::Refused(refusal) => {
                let error = message_send_refusal(refusal, &delivery);
                if error.status.is_server_error() {
                    return Err(error);
                }
                *refusals.entry(error.code).or_default() += 1;
            }
            _ => return Err(ControlApiError::internal()),
        }
    }

    let receipt = json!({"sender_id": sender, "deliveries": deliveries, "refusals": refusals});
    sqlx::query(
        "INSERT INTO mailbox_broadcast_receipts
         (tenant_id, sender_role, request_key, request_fingerprint, receipt)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(&tenant)
    .bind(&sender)
    .bind(&request.idempotency_key)
    .bind(fingerprint.as_slice())
    .bind(&receipt)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(receipt)).into_response())
}
