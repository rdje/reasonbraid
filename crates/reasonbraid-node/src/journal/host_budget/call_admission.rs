//! Fresh original-bound call allocation/marker, separate from producer origin.
use reasonbraid_core::{ProviderAttemptState, UtcTimestamp};
use sqlx::Row;

use super::{
    facts, hold, read_limits, start, HostBudgetError, HostBudgetLimits, HostBudgetScope,
    HostCallEvent, HostCallFact, HostCallHold, Journal,
};

mod boundary;

impl Journal {
    pub(crate) async fn reserve_bound_host_call(
        &self,
        expected: &HostBudgetScope,
        maximum: HostBudgetLimits,
        original_task: Option<&str>,
    ) -> Result<HostCallHold, HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(original) = original_task {
            start::check_task_payload(&mut tx, expected, original).await?;
        }
        let now = UtcTimestamp::now();
        start::checked_scope(&mut tx, expected, ProviderAttemptState::Dispatched, now).await?;
        let hold = hold::write(&mut tx, &expected.scope_id, maximum, now).await?;
        tx.commit().await?;
        Ok(hold)
    }

    pub(crate) async fn record_bound_host_dispatch(
        &self,
        expected: &HostBudgetScope,
        original: &HostCallHold,
        original_task: Option<&str>,
    ) -> Result<HostCallFact, HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(task) = original_task {
            start::check_task_payload(&mut tx, expected, task).await?;
        }
        let now = UtcTimestamp::now();
        start::checked_scope(&mut tx, expected, ProviderAttemptState::Dispatched, now).await?;
        let row = sqlx::query("SELECT * FROM host_call_holds WHERE call_id=?")
            .bind(&original.call_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(HostBudgetError::Refused("unknown bound host call"))?;
        if original.scope_id != expected.scope_id
            || row.try_get::<&str, _>("scope_id")? != expected.scope_id
            || read_limits(&row)? != original.maximum
            || row.try_get::<i64, _>("boundary_tracked")? != 1
        {
            return Err(HostBudgetError::Refused(
                "bound host call no longer matches original hold",
            ));
        }
        let recorded = facts::write(
            &mut tx,
            &original.call_id,
            &HostCallEvent::Dispatch,
            now.into(),
        )
        .await?;
        tx.commit().await?;
        Ok(recorded)
    }
}
