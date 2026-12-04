//! Canonical one-call reservation on the caller's SQLite connection.
use reasonbraid_core::UtcTimestamp;
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::{facts, open_scope, HostBudgetError, HostBudgetLimits, HostCallHold};

pub(super) async fn write(
    conn: &mut SqliteConnection,
    scope_id: &str,
    maximum: HostBudgetLimits,
    now: UtcTimestamp,
) -> Result<HostCallHold, HostBudgetError> {
    if maximum.amounts[0] != 1 {
        return Err(HostBudgetError::Refused(
            "one host hold must cover exactly one call",
        ));
    }
    let scope = open_scope(&mut *conn, scope_id, now).await?;
    let used = facts::charged(&mut *conn, scope_id).await?;
    for index in 0..6 {
        if scope.limits.amounts[index]
            .checked_sub(used.amounts[index])
            .is_none_or(|remaining| maximum.amounts[index] > remaining)
        {
            return Err(HostBudgetError::Refused("aggregate host limit exhausted"));
        }
    }
    let call_id = format!("hcall_{}", Uuid::now_v7());
    let mut query = sqlx::query(
        "INSERT INTO host_call_holds(call_id,scope_id,calls,input_tokens,output_tokens, \
         wall_clock_seconds,request_bytes,response_bytes,recorded_at,boundary_tracked) VALUES(?,?,?,?,?,?,?,?,?,1)",
    ).bind(&call_id).bind(scope_id);
    for amount in maximum.amounts {
        query = query.bind(amount);
    }
    query.bind(now.to_rfc3339()).execute(&mut *conn).await?;
    Ok(HostCallHold {
        call_id,
        scope_id: scope_id.to_owned(),
        maximum,
    })
}
