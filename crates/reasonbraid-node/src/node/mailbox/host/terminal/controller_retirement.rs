//! Actual joined first-choice borrow for durable scheduling retirement only.
use super::*;
use crate::{MailboxJournalError, MailboxRecorded};

/// Constructed only below from the actual original's recorded choice and joined
/// root. No public constructor, Clone, serde or DATA-to-owner conversion.
pub(crate) struct JoinedMailboxControllerRetirement<'a> {
    source: &'a crate::MailboxWireOriginalData,
    first: &'a Intent,
    saved: &'a MailboxSavedReport,
}
impl JoinedMailboxControllerRetirement<'_> {
    pub(crate) fn parts(
        &self,
    ) -> Result<(&crate::MailboxWireOriginalData, &MailboxSavedReport), MailboxJournalError> {
        if !self.first.is_recorded() || !self.first.matches_saved(self.saved) {
            return Err(MailboxJournalError::Incomplete);
        }
        Ok((self.source, self.saved))
    }
}

impl Node {
    /// Retire this actual host's durable controller Claim after its fixed first
    /// report has been accepted and every original root job joined. Offline is
    /// allowed; no fresh execution or credit follows. Saved report/cleanup flags
    /// cannot construct the original borrow. Unknown holds stay unchanged.
    /// Runtime aliases remain retained until live-registry retirement integrates.
    pub async fn retire_mailbox_controller(
        &self,
        host: &MailboxHostAttachment,
    ) -> Result<MailboxRecorded, MailboxHostError> {
        let _controller = self.mailbox.controller.lock().await;
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let c = &host.host.context;
        let original = c.original.upgrade().ok_or(MailboxHostError::RuntimeGone)?;
        let state = original.preparation.lock().await;
        check_original(host, &original, &state)?;
        let first = state
            .host_terminal
            .as_ref()
            .filter(|first| first.is_recorded())
            .ok_or(MailboxHostError::TerminalReportIncomplete)?;
        if host.local_startup_cleanup_phase() != crate::MailboxHostStartupCleanupPhase::Joined {
            return Err(MailboxHostError::StartupCleanupIncomplete);
        }
        let command = c.hold.command_id;
        let saved = self
            .journal
            .mailbox_report(command)
            .await?
            .ok_or(MailboxHostError::TerminalReportIncomplete)?;
        if !first.matches_saved(&saved) {
            return Err(MailboxHostError::History);
        }
        if self
            .journal
            .mailbox_report_acceptance(command)
            .await?
            .is_none()
        {
            return Err(MailboxHostError::ReportAcceptanceIncomplete);
        }
        let request = host.original_data().request_id();
        let active = self.journal.mailbox_controller_claim().await?;
        if active
            .as_ref()
            .is_some_and(|claim| claim.request_id == request && claim.command_id != Some(command))
        {
            return Err(MailboxHostError::History);
        }
        // The journal rechecks the exact active or previously retired cycle,
        // complete immutable original/report and acceptance in its transaction.
        self.journal
            .record_mailbox_controller_terminal(
                &JoinedMailboxControllerRetirement {
                    source: host.original_data(),
                    first,
                    saved: &saved,
                },
                Utc::now(),
            )
            .await
            .map_err(Into::into)
    }
}
