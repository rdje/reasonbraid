//! First unknown report retained on the actual original, never settlement proof.
use super::{MailboxHostAttachment, MailboxHostError, MailboxHostLocalPhase, Node};
use crate::{MailboxReportDisposition, MailboxSavedReport};
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    EventId, MailboxOutcome, MailboxReport, MailboxUnknownReason, ProviderAttemptState,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;

// Retained before the first report-write await, including on canceled writes.
// No public constructor and no conversion from journal/report/receipt DATA.
#[derive(Clone)]
pub(in crate::node::mailbox) struct Intent {
    event: EventId,
    report: MailboxReport,
    at: DateTime<Utc>,
    recorded: bool,
}
impl Intent {
    pub(in crate::node::mailbox) fn is_recorded(&self) -> bool {
        self.recorded
    }
    pub(in crate::node::mailbox) fn matches_saved(&self, saved: &MailboxSavedReport) -> bool {
        saved.event_id == self.event
            && saved.report == self.report
            && saved.disposition == MailboxReportDisposition::Ordinary
            && saved.recorded_at == self.at
    }
}

impl Node {
    /// Freeze unavailable completion for this Node's actual retained host after
    /// confirmed possible dispatch. No caller outcome, usage or receipt is used.
    /// Cancellation retains the first report and closes further startup; retry
    /// persists only that report. Original full holds and resource owners remain.
    /// Stop/join existing native work with the same host's cleanup operation.
    /// The returned report is DATA, not an ACK, release or completion authority.
    pub async fn record_mailbox_host_unknown(
        &self,
        host: &MailboxHostAttachment,
    ) -> Result<MailboxSavedReport, MailboxHostError> {
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let c = &host.host.context;
        let original = c.original.upgrade().ok_or(MailboxHostError::RuntimeGone)?;
        let mut state = original.preparation.lock().await;
        if !state
            .host
            .as_ref()
            .is_some_and(|retained| Arc::ptr_eq(retained, &host.host))
            || !Arc::ptr_eq(&original.receive, &c.receive)
            || state.hold.as_ref() != Some(&c.hold)
            || !matches!(state.binding, super::Binding::Recorded(id) if id == c.hold.attempt_id)
        {
            return Err(MailboxHostError::History);
        }
        if state.host_terminal.is_none() {
            // Start holds this same original mutex through its marker/checks.
            // A canceled claim can have committed Dispatched, or still Prepared;
            // only the actual checked Dispatched row admits an unknown report.
            let attempt = self
                .journal
                .mailbox_attempt(c.hold.command_id)
                .await?
                .ok_or(MailboxHostError::History)?;
            if attempt.attempt_id != c.hold.attempt_id
                || attempt.status != ProviderAttemptState::Dispatched
            {
                return Err(MailboxHostError::DispatchUnconfirmed);
            }
            let hold = self
                .journal
                .mailbox_local_hold(c.hold.command_id)
                .await?
                .ok_or(MailboxHostError::History)?;
            if hold != c.hold {
                return Err(MailboxHostError::History);
            }
            let mut phase = host.host.phase.lock().await;
            if !matches!(
                *phase,
                MailboxHostLocalPhase::IntentClaimed | MailboxHostLocalPhase::IntentRecorded
            ) {
                return Err(MailboxHostError::History);
            }
            state.host_terminal = Some(Intent {
                event: EventId::new(),
                report: MailboxReport {
                    command_id: c.hold.command_id,
                    attempt_id: c.hold.attempt_id,
                    outcome: MailboxOutcome::OutcomeUnknown {
                        reason: MailboxUnknownReason::CompletionUnavailable,
                    },
                    usage: None,
                },
                at: Utc::now(),
                recorded: false,
            });
            c.closing.store(true, Ordering::Release);
            *phase = MailboxHostLocalPhase::TerminalClaimed;
        }
        // The first claim is irreversible even if a poisoned registration gate
        // refuses closure. Native owners remain retained for actual stop/join.
        host.close_startup_registration()?;
        let intent = state
            .host_terminal
            .as_ref()
            .expect("first intent retained")
            .clone();
        self.journal
            .record_mailbox_report(
                intent.event,
                &intent.report,
                MailboxReportDisposition::Ordinary,
                intent.at,
            )
            .await?;
        let saved = self
            .journal
            .mailbox_report(c.hold.command_id)
            .await?
            .ok_or(MailboxHostError::History)?;
        if !intent.matches_saved(&saved) {
            return Err(MailboxHostError::History);
        }
        state
            .host_terminal
            .as_mut()
            .expect("first intent retained")
            .recorded = true;
        *host.host.phase.lock().await = MailboxHostLocalPhase::TerminalRecorded;
        Ok(saved)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(in crate::node::mailbox) use tests::assert_unknown_report;
