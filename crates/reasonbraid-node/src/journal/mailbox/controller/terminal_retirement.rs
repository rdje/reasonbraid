//! Atomic terminal scheduling marker, requiring an actual completed-original borrow.
use super::*;
use reasonbraid_core::EventId;

// Shared byte/semantic validation, not a completion borrow or permission.
async fn check_retirement_history(
    conn: &mut SqliteConnection,
    actual: &crate::MailboxWireOriginalData,
    expected: &MailboxSavedReport,
) -> Result<(), MailboxJournalError> {
    let request = actual.request_id();
    let command = expected.report.command_id;
    let source = storage::complete_command(&mut *conn, command)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    if source.claim.request_id != request
        || source.claim.command_id != Some(command)
        || source.command != *actual.command()
    {
        return Err(MailboxJournalError::Conflict);
    }
    let attempt = attempt::read(&mut *conn, command)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    let saved = report::load(&mut *conn, &attempt)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    if saved != *expected {
        return Err(MailboxJournalError::Conflict);
    }
    delivery::load(&mut *conn, &saved)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    Ok(())
}

impl Journal {
    /// Scheduling correlation DATA for a retry queue, never native proof. The
    /// actual retirement writer revalidates complete history in its transaction.
    pub(crate) async fn has_mailbox_controller_retirement(
        &self,
        request: RequestId,
        expected: EventId,
    ) -> Result<bool, MailboxJournalError> {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
        )
        .bind(request.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some((event, at)) = row else {
            return Ok(false);
        };
        let event: EventId = parsed(&event)?;
        let _: DateTime<Utc> = parsed(&at)?;
        Ok(event == expected)
    }

    /// Checked historical DATA only. Cached replay requires the existing first
    /// marker and can never insert one or remove an active scheduling row.
    pub(crate) async fn replay_mailbox_controller_retirement(
        &self,
        actual: &crate::MailboxWireOriginalData,
        expected: &MailboxSavedReport,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        check_retirement_history(&mut tx, actual, expected).await?;
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
        )
        .bind(actual.request_id().to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let (event, at) = row.ok_or(MailboxJournalError::Incomplete)?;
        let event: EventId = parsed(&event)?;
        let _: DateTime<Utc> = parsed(&at)?;
        let active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM mailbox_controller_claims WHERE request_id=?)",
        )
        .bind(actual.request_id().to_string())
        .fetch_one(&mut *tx)
        .await?;
        if event != expected.event_id || active {
            return Err(MailboxJournalError::Incomplete);
        }
        finish(tx, MailboxRecorded::Existing).await
    }

    pub(crate) async fn record_mailbox_controller_terminal(
        &self,
        original: &crate::node::CompletedMailboxControllerRetirement<'_>,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let (actual, expected) = original.parts()?;
        let request = actual.request_id();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        check_retirement_history(&mut tx, actual, expected).await?;
        let retired: Option<(String, String)> = sqlx::query_as(
            "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
        )
        .bind(request.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let row: Option<EmptyRow> = sqlx::query_as(
            "SELECT empty_authorization_id,empty_decided_at,empty_replayed,empty_recorded_at FROM mailbox_controller_claims WHERE request_id=?")
            .bind(request.to_string()).fetch_optional(&mut *tx).await?;
        if let Some((event, retired_at)) = retired {
            let event: EventId = parsed(&event)?;
            let _: DateTime<Utc> = parsed(&retired_at)?;
            if event != expected.event_id || row.is_some() {
                return Err(MailboxJournalError::Incomplete);
            }
            return finish(tx, MailboxRecorded::Existing).await;
        }
        let row = row.ok_or(MailboxJournalError::Incomplete)?;
        if row.empty_authorization_id.is_some()
            || row.empty_decided_at.is_some()
            || row.empty_replayed.is_some()
            || row.empty_recorded_at.is_some()
        {
            return Err(MailboxJournalError::Conflict);
        }
        sqlx::query("INSERT INTO mailbox_controller_retirements(request_id,event_id,retired_at) VALUES(?,?,?)")
            .bind(request.to_string()).bind(expected.event_id.to_string()).bind(at.to_rfc3339())
            .execute(&mut *tx).await?;
        let deleted = sqlx::query("DELETE FROM mailbox_controller_claims WHERE request_id=? AND empty_recorded_at IS NULL")
            .bind(request.to_string()).execute(&mut *tx).await?;
        if deleted.rows_affected() != 1 {
            return Err(MailboxJournalError::Incomplete);
        }
        finish(tx, MailboxRecorded::New).await
    }
}
