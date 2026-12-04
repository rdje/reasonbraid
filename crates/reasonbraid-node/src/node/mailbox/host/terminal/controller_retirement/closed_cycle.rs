//! Actual never-hosted first closure; no Host or native job is fabricated.
use super::*;
use crate::ClosedMailboxOriginal;

#[cfg(test)]
impl ClosedMailboxOriginal {
    pub(in crate::node::mailbox) fn pause_controller_retirement_after_commit_for_test(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        self.original()
            .original
            .pause_controller_retirement_for_test()
    }
}

impl Node {
    /// Retire an accepted first report on this Node's actual closed original
    /// which never acquired a host. Its closure already settled known-unused
    /// accounting; retirement adds no credit or native/execution authority.
    pub async fn retire_closed_mailbox_controller(
        &self,
        closed: &ClosedMailboxOriginal,
    ) -> Result<MailboxRecorded, MailboxHostError> {
        let _controller = self.mailbox.controller.lock().await;
        if !closed.original().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        self.retire_closed_mailbox_controller_locked(
            &closed.original().original,
            Some(closed.saved_report()),
        )
        .await
    }

    // Caller holds controller mutex. Reconciliation selects the same actual
    // retained Original, never constructs a ClosedMailboxOriginal from rows.
    pub(super) async fn retire_closed_mailbox_controller_locked(
        &self,
        original: &Arc<Original>,
        expected: Option<&MailboxSavedReport>,
    ) -> Result<MailboxRecorded, MailboxHostError> {
        if !original.receive.was_received_by(&self.channel) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let source = original.receive.data();
        let mut state = original.preparation.lock().await;
        // This lock is also required for every host attachment and closure.
        // A recorded closure permanently prevents a later host factory.
        if state.host.is_some() {
            return Err(MailboxHostError::History);
        }
        let first = state
            .closure
            .as_ref()
            .filter(|first| first.is_recorded())
            .ok_or(MailboxHostError::TerminalReportIncomplete)?;
        if let Some(saved) = state.closed_controller_retirement.as_ref() {
            if !first.matches_saved(saved) || expected.is_some_and(|expected| expected != saved) {
                return Err(MailboxHostError::History);
            }
            let recorded = self
                .journal
                .replay_mailbox_controller_retirement(source, saved)
                .await?;
            self.evict_retired_mailbox_original(source, Some(original))?;
            return Ok(recorded);
        }
        let command = source.command().as_parts().command_id;
        let saved = self
            .journal
            .mailbox_report(command)
            .await?
            .ok_or(MailboxHostError::TerminalReportIncomplete)?;
        if !first.matches_saved(&saved) || expected.is_some_and(|expected| *expected != saved) {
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
        self.check_mailbox_controller_retirement_cycle(source, &saved)
            .await?;
        original.retirement_requested.store(true, Ordering::Release);
        let recorded = self
            .journal
            .record_mailbox_controller_terminal(
                &CompletedMailboxControllerRetirement {
                    source,
                    first: First::Unhosted(first),
                    saved: &saved,
                },
                UtcTimestamp::now(),
            )
            .await?;
        #[cfg(test)]
        original
            .observe_controller_retirement_commit_for_test()
            .await;
        // No production await between observing durable result and exact eviction.
        state.closed_controller_retirement = Some(saved);
        self.evict_retired_mailbox_original(source, Some(original))?;
        Ok(recorded)
    }
}
