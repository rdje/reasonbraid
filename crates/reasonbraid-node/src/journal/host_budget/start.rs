//! Fresh bound outer-start marker, before any trusted producer startup.
use chrono::{DateTime, Utc};
use reasonbraid_core::{ProviderAttemptState, ProviderAttemptTransition, ReservationReference};
use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use super::{
    admission, closure, corrupt, read_scope, scope, HostBudgetError, HostBudgetScope, Journal,
};
use crate::journal::transition;

impl Journal {
    /// Read-only task binding under original custody; not a start permit.
    pub(crate) async fn check_prepared_guest_task(
        &self,
        expected: &HostBudgetScope,
        original_payload: &str,
    ) -> Result<(), HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        check_task_payload(&mut tx, expected, original_payload).await?;
        checked_scope(
            &mut tx,
            expected,
            ProviderAttemptState::Prepared,
            Utc::now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Fresh original startup check only. No marker/hold/event is written and
    /// the successful return is not a reusable permit for a later boundary.
    pub(crate) async fn check_admitted_host_startup(
        &self,
        expected: &HostBudgetScope,
    ) -> Result<(), HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        checked_scope(
            &mut tx,
            expected,
            ProviderAttemptState::Dispatched,
            Utc::now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn start_admitted_host_turn(
        &self,
        expected: &HostBudgetScope,
    ) -> Result<(), HostBudgetError> {
        self.start_host_turn(expected, None).await
    }

    pub(crate) async fn start_admitted_guest_task(
        &self,
        expected: &HostBudgetScope,
        original_payload: &str,
    ) -> Result<(), HostBudgetError> {
        self.start_host_turn(expected, Some(original_payload)).await
    }

    pub(crate) async fn check_active_guest_task(
        &self,
        expected: &HostBudgetScope,
        original_payload: &str,
    ) -> Result<(), HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        check_task_payload(&mut tx, expected, original_payload).await?;
        checked_scope(
            &mut tx,
            expected,
            ProviderAttemptState::Dispatched,
            Utc::now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn start_host_turn(
        &self,
        expected: &HostBudgetScope,
        original_payload: Option<&str>,
    ) -> Result<(), HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(payload) = original_payload {
            check_task_payload(&mut tx, expected, payload).await?;
        }
        let now = Utc::now();
        let scope = checked_scope(&mut tx, expected, ProviderAttemptState::Prepared, now).await?;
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

async fn check_task_payload(
    conn: &mut SqliteConnection,
    expected: &HostBudgetScope,
    original_payload: &str,
) -> Result<(), HostBudgetError> {
    let current = admission::task_payload(conn, &expected.attempt_id).await?;
    if current.as_deref() != Some(original_payload) {
        return Err(HostBudgetError::Refused(
            "original task command payload changed",
        ));
    }
    Ok(())
}

/// Recheck the immutable original turn at each new-spend boundary. Late evidence
/// appends deliberately do not use this freshness/admission gate.
pub(super) async fn checked_scope(
    conn: &mut SqliteConnection,
    expected: &HostBudgetScope,
    required: ProviderAttemptState,
    now: DateTime<Utc>,
) -> Result<HostBudgetScope, HostBudgetError> {
    let scope = read_scope(&mut *conn, &expected.scope_id).await?;
    if !super::same_scope(&scope, expected) {
        return Err(HostBudgetError::Refused(
            "bound host snapshot no longer matches",
        ));
    }
    if closure::read_closure(&mut *conn, &scope.scope_id)
        .await?
        .is_some()
    {
        return Err(HostBudgetError::Refused("host budget scope is closed"));
    }
    if now >= scope.deadline {
        return Err(HostBudgetError::Refused("host turn deadline is closed"));
    }
    let row = scope::command_row(&mut *conn, &scope.attempt_id).await?;
    if row.try_get::<&str, _>("status")? != required.as_str() {
        return Err(HostBudgetError::Refused(
            "host outer attempt is not in required state",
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
    let server_now = admission::fresh_server_time(&mut *conn, &command_id, &tenant_id, now).await?;
    parent
        .applicable_at(server_now)
        .map_err(|_| HostBudgetError::Refused("host parent dispatch window is closed"))?;
    Ok(scope)
}
