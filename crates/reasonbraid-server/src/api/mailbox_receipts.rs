//! Recipient-controlled read receipts, independent of message acknowledgement.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use reasonbraid_core::TenantId;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};

use crate::{
    authority::{self, transaction::GuardMode},
    messages::{self, OpenOutcome},
};

use super::{
    mailbox_owner, resolve_principal, retired_principal_error, ApiJson, ApiState, ControlApiError,
};

async fn begin_write(
    pool: &PgPool,
    tenant: &str,
    role: &str,
) -> Result<Transaction<'static, Postgres>, ControlApiError> {
    let tenant_id: TenantId = tenant.parse().map_err(|_| {
        ControlApiError::internal_with_log(format!("stored tenant id `{tenant}` is malformed"))
    })?;
    let mut transaction = crate::db::begin(pool).await?;
    authority::transaction::acquire_in_tx(&mut transaction, tenant_id, GuardMode::Shared).await?;
    if authority::role_retired(&mut transaction, role).await? {
        return Err(retired_principal_error(role));
    }
    Ok(transaction)
}

pub(super) async fn open(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    Path(message_id): Path<String>,
) -> Result<Json<Value>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let role = principal.id_string();
    let mut transaction = begin_write(&state.pool, &tenant, &role).await?;
    let outcome = messages::mark_open(&mut transaction, &tenant, &role, &message_id).await?;
    transaction.commit().await?;
    match outcome {
        OpenOutcome::Recorded {
            opened_at,
            shared,
            replayed,
        } => Ok(Json(json!({
            "message_id": message_id,
            "opened_at": opened_at.to_rfc3339(),
            "read_receipt_shared": shared,
            "replayed": replayed,
        }))),
        OpenOutcome::Expired => Err(ControlApiError::invalid_transition(format!(
            "message `{message_id}` expired before it was opened"
        ))),
        OpenOutcome::Missing => Err(ControlApiError::not_found(format!(
            "no message `{message_id}` in this mailbox"
        ))),
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preferences {
    read_receipts: bool,
}

pub(super) async fn preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Preferences>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let read_receipts = sqlx::query_scalar(
        "SELECT mailbox_read_receipts FROM agent_roles WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(tenant)
    .bind(principal.id_string())
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(Preferences { read_receipts }))
}

pub(super) async fn set_preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    ApiJson(preferences): ApiJson<Preferences>,
) -> Result<Json<Preferences>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let role = principal.id_string();
    let mut transaction = begin_write(&state.pool, &tenant, &role).await?;
    sqlx::query(
        "UPDATE agent_roles SET mailbox_read_receipts = $3 WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(tenant)
    .bind(role)
    .bind(preferences.read_receipts)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Json(preferences))
}

pub(super) async fn receives_read_receipts(
    connection: &mut PgConnection,
    tenant: &str,
    role: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT mailbox_read_receipt_events FROM agent_roles WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(tenant)
    .bind(role)
    .fetch_one(connection)
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OptionalEvents {
    read_receipt: bool,
}

fn event_settings(read_receipt: bool) -> Json<Value> {
    Json(json!({
        "required": ["ready", "mailbox_changed", "peer_name_changed", "heartbeat", "server_stopping"],
        "optional": {"read_receipt": read_receipt},
    }))
}

pub(super) async fn event_preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
) -> Result<Json<Value>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let mut connection = state.pool.acquire().await?;
    let read_receipt =
        receives_read_receipts(&mut connection, &tenant, &principal.id_string()).await?;
    Ok(event_settings(read_receipt))
}

pub(super) async fn set_event_preferences(
    State(state): State<Arc<ApiState>>,
    headers: HeaderMap,
    ApiJson(optional): ApiJson<OptionalEvents>,
) -> Result<Json<Value>, ControlApiError> {
    let principal = resolve_principal(&headers)?;
    let tenant = mailbox_owner(&state.pool, &principal).await?;
    let role = principal.id_string();
    let mut transaction = begin_write(&state.pool, &tenant, &role).await?;
    sqlx::query(
        "UPDATE agent_roles SET mailbox_read_receipt_events = $3 WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(tenant)
    .bind(role)
    .bind(optional.read_receipt)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(event_settings(optional.read_receipt))
}
