//! Hold current original marker/budgets stable across a bounded grant write.
use super::*;
use sqlx::{Sqlite, Transaction};

impl Journal {
    // Only the actual DispatchedHostCall facade opens this checked transaction.
    // It writes no fact/charge/marker. The caller retains it through publication
    // and explicitly consumes commit; DATA alone is no publication capability.
    pub(crate) async fn bound_host_dispatch_boundary(
        &self,
        expected: &HostBudgetScope,
        original: &HostCallHold,
        marker: &HostCallFact,
        original_task: Option<&str>,
    ) -> Result<Transaction<'static, Sqlite>, HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(task) = original_task {
            start::check_task_payload(&mut tx, expected, task).await?;
        }
        let scope = start::checked_scope(
            &mut tx,
            expected,
            ProviderAttemptState::Dispatched,
            UtcTimestamp::now(),
        )
        .await?;
        let row = sqlx::query("SELECT * FROM host_call_holds WHERE call_id=?")
            .bind(&original.call_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(HostBudgetError::Refused("unknown original dispatch hold"))?;
        if original.scope_id != expected.scope_id
            || row.try_get::<&str, _>("scope_id")? != expected.scope_id
            || read_limits(&row)? != original.maximum
            || row.try_get::<i64, _>("boundary_tracked")? != 1
        {
            return Err(HostBudgetError::Refused("original dispatch hold changed"));
        }
        let row = sqlx::query(
            "SELECT seq,kind,event_json,recorded_at FROM host_call_facts WHERE call_id=? ORDER BY seq DESC LIMIT 1",
        )
        .bind(&original.call_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(HostBudgetError::Refused("original dispatch marker missing"))?;
        if row.try_get::<&str, _>("kind")? != "dispatch"
            || !matches!(marker.event, HostCallEvent::Dispatch)
            || facts::fact(&row)? != *marker
        {
            return Err(HostBudgetError::Refused(
                "original dispatch marker is not current",
            ));
        }
        let charged = facts::charged(&mut tx, &expected.scope_id).await?;
        if (0..6).any(|index| charged.amounts[index] > scope.limits.amounts[index]) {
            return Err(HostBudgetError::Refused(
                "host overrun prevents grant publication",
            ));
        }
        Ok(tx)
    }
}
