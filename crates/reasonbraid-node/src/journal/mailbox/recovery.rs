//! One read transaction for local original/history consistency. No recovery write.
use super::*;

pub(crate) struct MailboxRecoveryRead {
    pub request_id: RequestId,
    pub command: MailboxCommandData,
    pub attempt: Option<MailboxAttemptSnapshot>,
    pub report: Option<MailboxSavedReport>,
}

impl Journal {
    pub(crate) async fn read_mailbox_recovery(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxRecoveryRead>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let original = storage::complete_command(&mut tx, command).await?;
        // Read even when the body is absent: an orphan operation/attempt or a
        // marked missing body must refuse, not become an absent fresh command.
        let attempt = attempt::read(&mut tx, command).await?;
        let report = if let Some(attempt) = &attempt {
            report::load(&mut tx, attempt).await?
        } else {
            None
        };
        let result = original.map(|original| MailboxRecoveryRead {
            request_id: original.claim.request_id,
            command: original.command,
            attempt,
            report,
        });
        tx.commit().await?;
        Ok(result)
    }
}
