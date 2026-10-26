//! Fresh bound outer-start marker, before any trusted producer startup.
use chrono::Utc;
use reasonbraid_core::{ProviderAttemptTransition, ReservationReference};
use serde_json::Value;
use sqlx::Row;

use super::{
    admission, closure, corrupt, read_scope, scope, HostBudgetError, HostBudgetScope, Journal,
};
use crate::journal::transition;

impl Journal {
    pub(crate) async fn start_admitted_host_turn(
        &self,
        expected: &HostBudgetScope,
    ) -> Result<(), HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let now = Utc::now();
        let scope = read_scope(&mut tx, &expected.scope_id).await?;
        if scope.attempt_id != expected.attempt_id
            || scope.binding != expected.binding
            || scope.limits != expected.limits
            || scope.deadline != expected.deadline
        {
            return Err(HostBudgetError::Refused(
                "prepared host snapshot no longer matches",
            ));
        }
        if closure::read_closure(&mut tx, &scope.scope_id)
            .await?
            .is_some()
        {
            return Err(HostBudgetError::Refused("host budget scope is closed"));
        }
        if now >= scope.deadline {
            return Err(HostBudgetError::Refused("host start deadline is closed"));
        }
        let row = scope::command_row(&mut tx, &scope.attempt_id).await?;
        if row.try_get::<&str, _>("status")? != "prepared" {
            return Err(HostBudgetError::Refused(
                "host start requires prepared outer attempt",
            ));
        }
        let payload: Value = serde_json::from_str(row.try_get("payload")?).map_err(corrupt)?;
        let parent: ReservationReference =
            serde_json::from_value(payload["reservation"].clone()).map_err(corrupt)?;
        let current = scope::command_binding(&row, &parent)?;
        if current != scope.binding {
            return Err(HostBudgetError::Refused(
                "host original physical binding changed",
            ));
        }
        let command_id: String = row.try_get("command_id")?;
        let tenant_id: String = row.try_get("tenant_id")?;
        let server_now =
            admission::fresh_server_time(&mut tx, &command_id, &tenant_id, now).await?;
        parent
            .applicable_at(server_now)
            .map_err(|_| HostBudgetError::Refused("host parent dispatch window is closed"))?;
        transition::write(
            &mut tx,
            transition::Change {
                attempt_id: &scope.attempt_id,
                transition: ProviderAttemptTransition::Dispatch,
                provider_request_id: None,
                evidence: None,
                event: None,
                at: now,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
