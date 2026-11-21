//! Atomic terminal scheduling marker, requiring an actual joined-original borrow.
use super::*;
use reasonbraid_core::EventId;

impl Journal {
    pub(crate) async fn record_mailbox_controller_terminal(
        &self,
        original: &crate::node::JoinedMailboxControllerRetirement<'_>,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let (actual, expected) = original.parts()?;
        let request = actual.request_id();
        let command = expected.report.command_id;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let source = storage::complete_command(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if source.claim.request_id != request
            || source.claim.command_id != Some(command)
            || source.command != *actual.command()
        {
            return Err(MailboxJournalError::Conflict);
        }
        let attempt = attempt::read(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        let saved = report::load(&mut tx, &attempt)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if saved != *expected {
            return Err(MailboxJournalError::Conflict);
        }
        delivery::load(&mut tx, &saved)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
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
            if event != saved.event_id || row.is_some() {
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
            .bind(request.to_string()).bind(saved.event_id.to_string()).bind(at.to_rfc3339())
            .execute(&mut *tx).await?;
        let deleted = sqlx::query("DELETE FROM mailbox_controller_claims WHERE request_id=? AND empty_recorded_at IS NULL")
            .bind(request.to_string()).execute(&mut *tx).await?;
        if deleted.rows_affected() != 1 {
            return Err(MailboxJournalError::Incomplete);
        }
        finish(tx, MailboxRecorded::New).await
    }
}
