//! Prepared node admission/hold composition; no producer is launched.
use chrono::{DateTime, Utc};
use reasonbraid_core::{CacheVerdict, ProviderAttemptId, ReservationReference, UtcTimestamp};
use sqlx::SqliteConnection;

use super::{
    correction, corrupt, operation_has_scope, scope, HostBudgetError, HostBudgetLimits,
    HostBudgetScope, Journal,
};
use crate::journal::{attempt_prepare, cached_admission};
use crate::supervisor::LocalBudget;

impl Journal {
    pub(crate) async fn prepare_admitted_host_scope(
        &self,
        attempt_id: &str,
        limits: HostBudgetLimits,
        deadline: DateTime<Utc>,
        local: &LocalBudget,
    ) -> Result<(HostBudgetScope, ReservationReference, Option<String>), HostBudgetError> {
        self.prepare_host_scope_transaction(attempt_id, None, limits, deadline, local)
            .await
    }

    pub(crate) async fn prepare_admitted_host_work(
        &self,
        operation_id: &str,
        limits: HostBudgetLimits,
        deadline: DateTime<Utc>,
        local: &LocalBudget,
    ) -> Result<(HostBudgetScope, ReservationReference, Option<String>), HostBudgetError> {
        let attempt_id = ProviderAttemptId::new().to_string();
        self.prepare_host_scope_transaction(
            &attempt_id,
            Some(operation_id),
            limits,
            deadline,
            local,
        )
        .await
    }

    async fn prepare_host_scope_transaction(
        &self,
        attempt_id: &str,
        new_operation: Option<&str>,
        limits: HostBudgetLimits,
        deadline: DateTime<Utc>,
        local: &LocalBudget,
    ) -> Result<(HostBudgetScope, ReservationReference, Option<String>), HostBudgetError> {
        if !local.has_finite_ceiling() {
            return Err(HostBudgetError::Refused(
                "host local ceiling must be finite",
            ));
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let now = Utc::now();
        if let Some(operation_id) = new_operation {
            // The candidate and its scope share this transaction. A losing
            // owner, stale admission or budget refusal rolls both back.
            attempt_prepare::write(&mut tx, attempt_id, operation_id, now).await?;
        }
        let row: Option<(String, String, String, String)> = sqlx::query_as(
            "SELECT a.status,a.operation_id,c.command_id,c.tenant_id FROM attempts a \
             JOIN operations o ON o.operation_id=a.operation_id \
             JOIN commands c ON c.command_id=o.command_id WHERE a.attempt_id=?",
        )
        .bind(attempt_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((status, operation_id, command_id, tenant_id)) = row else {
            return Err(HostBudgetError::Refused("unknown prepared host attempt"));
        };
        if status != "prepared" {
            return Err(HostBudgetError::Refused(
                "host admission requires prepared attempt",
            ));
        }
        let owned = operation_has_scope(&mut tx, &operation_id).await?;
        let previous: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM attempts WHERE operation_id=? AND status<>'prepared')",
        )
        .bind(&operation_id)
        .fetch_one(&mut *tx)
        .await?;
        if owned || previous {
            return Err(HostBudgetError::Refused(
                "physical operation already has host or attempt history",
            ));
        }
        fresh_server_time(&mut tx, &command_id, &tenant_id, now).await?;
        let scope = scope::write(&mut tx, attempt_id, limits, deadline, now).await?;
        let parent: ReservationReference =
            serde_json::from_value(scope.binding["reservation"].clone()).map_err(corrupt)?;
        // The prepared issuer needs finite original root amounts, independently
        // of the smaller six-dimensional envelope validated by scope::write.
        HostBudgetLimits::new(parent.dimensions, 0, 0)?;
        let command_payload = task_payload(&mut tx, attempt_id).await?;
        local.try_reserve(&parent.dimensions).await.map_err(|_| {
            HostBudgetError::Refused("local headroom does not cover original host parent")
        })?;
        if let Err(error) = tx.commit().await {
            // No producer or dispatch boundary exists on this path. An explicit
            // commit error cannot leave the caller a launchable prepared token.
            local.release(&parent.dimensions).await;
            return Err(error.into());
        }
        // Cancellation after reservation, or dropping the returned owner, does
        // not infer unused work or silently refund the local allowance.
        Ok((scope, parent, command_payload))
    }
}

// Capture from the same original admission transaction, not a later read or a
// caller snapshot. SQLite returns no oversized string to this bounded owner.
pub(super) async fn task_payload(
    conn: &mut SqliteConnection,
    attempt_id: &str,
) -> Result<Option<String>, HostBudgetError> {
    Ok(sqlx::query_scalar(
        "SELECT CASE WHEN length(CAST(c.payload AS BLOB)) <= ? THEN c.payload ELSE NULL END \
         FROM attempts a JOIN operations o ON o.operation_id=a.operation_id \
         JOIN commands c ON c.command_id=o.command_id WHERE a.attempt_id=?",
    )
    .bind(crate::guest_task::MAX_TASK_COMMAND_BYTES as i64)
    .bind(attempt_id)
    .fetch_one(&mut *conn)
    .await?)
}

pub(super) async fn fresh_server_time(
    conn: &mut SqliteConnection,
    command_id: &str,
    tenant_id: &str,
    now: DateTime<Utc>,
) -> Result<DateTime<Utc>, HostBudgetError> {
    let decision = cached_admission::read(&mut *conn, command_id)
        .await?
        .ok_or(HostBudgetError::Refused(
            "host admission requires cached allow",
        ))?;
    let epoch: Option<i64> =
        sqlx::query_scalar("SELECT epoch FROM tenant_epochs WHERE tenant_id=?")
            .bind(tenant_id)
            .fetch_optional(&mut *conn)
            .await?;
    let epoch = epoch.ok_or(HostBudgetError::Refused(
        "host tenant has no epoch reference",
    ))?;
    let epoch = u64::try_from(epoch).map_err(|_| corrupt("host tenant epoch is negative"))?;
    let server_now = correction(&mut *conn).await?.server_time_at(now)?;
    let evaluation_time = UtcTimestamp::from(server_now);
    if decision.decided_at > evaluation_time
        || !matches!(
            decision.evaluate(evaluation_time, epoch),
            CacheVerdict::Allow
        )
    {
        return Err(HostBudgetError::Refused(
            "host cached allow is stale, future-dated or refused",
        ));
    }
    Ok(server_now)
}
