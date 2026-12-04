//! Canonical scope insertion on a caller-owned SQLite connection.
use chrono::{DateTime, Utc};
use reasonbraid_core::{ReservationReference, UtcTimestamp};
use serde_json::{json, Value};
use sqlx::{sqlite::SqliteRow, Row, SqliteConnection};
use uuid::Uuid;

use super::{correction, corrupt, HostBudgetError, HostBudgetLimits, HostBudgetScope};

pub(super) async fn write(
    conn: &mut SqliteConnection,
    attempt_id: &str,
    limits: HostBudgetLimits,
    deadline: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<HostBudgetScope, HostBudgetError> {
    let row = command_row(conn, attempt_id).await?;
    if row.try_get::<&str, _>("status")? != "prepared" {
        return Err(HostBudgetError::Refused(
            "scope requires a prepared outer attempt",
        ));
    }
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM host_budget_scopes WHERE attempt_id=?)")
            .bind(attempt_id)
            .fetch_one(&mut *conn)
            .await?;
    if exists {
        return Err(HostBudgetError::Refused(
            "outer attempt already has a frozen scope",
        ));
    }
    let payload: Value = serde_json::from_str(row.try_get("payload")?).map_err(corrupt)?;
    let reservation: ReservationReference =
        serde_json::from_value(payload["reservation"].clone()).map_err(corrupt)?;
    let clock = correction(conn).await?;
    reservation
        .applicable_at(clock.server_time_at(now.into())?)
        .map_err(|_| HostBudgetError::Refused("parent dispatch window is not applicable"))?;
    if !reservation.dimensions.covers(&limits.dimensions()) {
        return Err(HostBudgetError::Refused(
            "host limits exceed metered parent dimensions",
        ));
    }
    let lifetime = deadline - now;
    let seconds = lifetime.num_seconds();
    let exceeds_time = seconds > limits.amounts[3]
        || (seconds == limits.amounts[3] && lifetime.subsec_nanos() > 0);
    if deadline <= now
        || UtcTimestamp::from(deadline) > clock.local_time_at(reservation.expires_at)?
        || exceeds_time
    {
        return Err(HostBudgetError::Refused(
            "host deadline exceeds the parent window or time limit",
        ));
    }
    let binding = command_binding(&row, &reservation)?;
    let scope_id = format!("hscope_{}", Uuid::now_v7());
    let mut query = sqlx::query(
        "INSERT INTO host_budget_scopes(scope_id,attempt_id,binding_json,calls, \
         input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,deadline,created_at) \
         VALUES(?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&scope_id)
    .bind(attempt_id)
    .bind(binding.to_string());
    for amount in limits.amounts {
        query = query.bind(amount);
    }
    query
        .bind(deadline.to_rfc3339())
        .bind(now.to_rfc3339())
        .execute(&mut *conn)
        .await?;
    Ok(HostBudgetScope {
        scope_id,
        attempt_id: attempt_id.to_owned(),
        binding,
        limits,
        deadline,
    })
}

pub(super) async fn command_row(
    conn: &mut SqliteConnection,
    attempt_id: &str,
) -> Result<SqliteRow, HostBudgetError> {
    sqlx::query(
        "SELECT a.status, a.operation_id, c.command_id, c.tenant_id, c.thread_id, \
         c.payload, c.authz_ref, c.policy_digest, c.decided_at, c.revocation_epoch \
         FROM attempts a JOIN operations o ON o.operation_id=a.operation_id \
         JOIN commands c ON c.command_id=o.command_id WHERE a.attempt_id=?",
    )
    .bind(attempt_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(HostBudgetError::Refused("unknown outer attempt"))
}

pub(super) fn command_binding(
    row: &SqliteRow,
    reservation: &ReservationReference,
) -> Result<Value, HostBudgetError> {
    let authz_ref: Option<String> = row.try_get("authz_ref")?;
    let digest: Option<String> = row.try_get("policy_digest")?;
    let decided_at: Option<String> = row.try_get("decided_at")?;
    let epoch: Option<i64> = row.try_get("revocation_epoch")?;
    if authz_ref.as_ref().is_none_or(|s| s.is_empty())
        || digest.as_ref().is_none_or(|s| s.is_empty())
        || decided_at.as_ref().is_none_or(|s| s.is_empty())
        || epoch.is_none_or(|epoch| epoch < 0)
    {
        return Err(HostBudgetError::Refused(
            "outer command lacks authorization metadata",
        ));
    }
    let binding = json!({
        "operation_id": row.try_get::<String,_>("operation_id")?,
        "command_id": row.try_get::<String,_>("command_id")?,
        "tenant_id": row.try_get::<String,_>("tenant_id")?,
        "thread_id": row.try_get::<String,_>("thread_id")?,
        "authz_ref": authz_ref, "policy_digest": digest,
        "decided_at": decided_at, "revocation_epoch": epoch,
        "reservation": reservation,
    });
    Ok(binding)
}
