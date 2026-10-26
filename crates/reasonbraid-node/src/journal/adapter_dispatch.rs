//! The actual SDK adapter boundary shares ownership with host preparation.
use chrono::{DateTime, Utc};
use reasonbraid_core::ProviderAttemptTransition;

use super::{attempt_prepare, host_budget, transition, Journal, JournalError};

impl Journal {
    pub(crate) async fn operation_has_host_scope(
        &self,
        operation_id: &str,
    ) -> Result<bool, JournalError> {
        let mut conn = self.pool.acquire().await?;
        host_budget::operation_has_scope(&mut conn, operation_id).await
    }

    /// True commits the prepared attempt and paid marker. False is an explicit
    /// host ownership refusal with no new attempt/history/event. IMMEDIATE
    /// serialization with host admission closes the check-then-dispatch race.
    pub(crate) async fn prepare_adapter_dispatch(
        &self,
        attempt_id: &str,
        operation_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, JournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if host_budget::operation_has_scope(&mut tx, operation_id).await? {
            tx.commit().await?;
            return Ok(false);
        }
        attempt_prepare::write(&mut tx, attempt_id, operation_id, at).await?;
        transition::write(
            &mut tx,
            transition::Change {
                attempt_id,
                transition: ProviderAttemptTransition::Dispatch,
                provider_request_id: None,
                evidence: None,
                event: None,
                at,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(true)
    }
}
