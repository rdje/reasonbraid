//! Original-bound uncertainty, without a terminal report or released charge.
use chrono::{DateTime, Utc};
use reasonbraid_core::ProviderAttemptTransition;
use serde_json::json;

use super::{closure, read_scope, same_scope, HostBudgetError, HostBudgetScope, Journal};
use crate::journal::transition;

impl Journal {
    pub(crate) async fn record_bound_host_uncertainty(
        &self,
        expected: &HostBudgetScope,
        reason: &str,
        at: DateTime<Utc>,
    ) -> Result<(), HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let actual = read_scope(&mut tx, &expected.scope_id).await?;
        if !same_scope(&actual, expected) {
            return Err(HostBudgetError::Refused(
                "uncertain scope differs from original",
            ));
        }
        if closure::read_closure(&mut tx, &expected.scope_id)
            .await?
            .is_none()
        {
            return Err(HostBudgetError::Refused(
                "host admission must close before recording uncertainty",
            ));
        }
        let status: String = sqlx::query_scalar("SELECT status FROM attempts WHERE attempt_id=?")
            .bind(&expected.attempt_id)
            .fetch_one(&mut *tx)
            .await?;
        match status.as_str() {
            "dispatched" => {
                let evidence = json!({"host_scope_id":expected.scope_id,"reason":reason});
                transition::write(
                    &mut tx,
                    transition::Change {
                        attempt_id: &expected.attempt_id,
                        transition: ProviderAttemptTransition::MarkOutcomeUnknown,
                        provider_request_id: None,
                        evidence: Some(&evidence),
                        event: None,
                        at: at.into(),
                    },
                )
                .await?;
            }
            // Recovery or an uncertain commit may already have recorded it.
            // Preserve the first evidence/time and never append a second edge.
            "outcome_unknown" => {}
            _ => {
                return Err(HostBudgetError::Refused(
                    "host uncertainty requires dispatched or outcome_unknown state",
                ));
            }
        }
        tx.commit().await?;
        Ok(())
    }
}
