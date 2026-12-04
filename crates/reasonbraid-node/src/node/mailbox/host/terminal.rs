//! First terminal retained on the actual original; known settlement follows joins.
use super::{MailboxHostAttachment, MailboxHostError, MailboxHostLocalPhase, Node};
use crate::{MailboxReportDisposition, MailboxSavedReport};
use reasonbraid_core::{
    EventId, MailboxOutcome, MailboxReport, MailboxUnknownReason, ProviderAttemptState,
    UtcTimestamp,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;
mod controller_retirement;
mod unused;
pub(crate) use controller_retirement::CompletedMailboxControllerRetirement;
pub(in crate::node::mailbox::host) use controller_retirement::RetiredController;
#[cfg(test)]
pub(in crate::node::mailbox) use controller_retirement::RetirementPause;
pub(crate) use unused::NeverStartedMailboxHost;

/// A borrow created only after the retained known choice's native cleanup has
/// joined. No public constructor, Clone, serde or DATA-to-proof conversion.
pub(crate) struct JoinedMailboxCompletion<'a> {
    intent: &'a Intent,
    hold: &'a crate::MailboxLocalHold,
}
impl JoinedMailboxCompletion<'_> {
    pub(crate) fn parts(
        &self,
    ) -> (
        EventId,
        &MailboxReport,
        UtcTimestamp,
        &crate::MailboxLocalHold,
    ) {
        (
            self.intent.event,
            &self.intent.report,
            self.intent.at,
            self.hold,
        )
    }
}

// Retained before the first report-write await, including on canceled writes.
// No public constructor and no conversion from journal/report/receipt DATA.
#[derive(Clone)]
pub(in crate::node::mailbox) struct Intent {
    event: EventId,
    report: MailboxReport,
    at: UtcTimestamp,
    recorded: bool,
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Unknown,
    #[cfg(unix)]
    Known,
    Unused,
}
impl Intent {
    #[cfg(unix)]
    pub(in crate::node::mailbox::host) fn known(report: MailboxReport) -> Self {
        debug_assert!(!matches!(
            report.outcome,
            MailboxOutcome::OutcomeUnknown { .. }
        ));
        Self {
            event: EventId::new(),
            report,
            at: UtcTimestamp::now(),
            recorded: false,
            kind: Kind::Known,
        }
    }
    pub(in crate::node::mailbox) fn is_recorded(&self) -> bool {
        self.recorded
    }
    pub(in crate::node::mailbox) fn is_unknown(&self) -> bool {
        matches!(self.report.outcome, MailboxOutcome::OutcomeUnknown { .. })
    }
    pub(in crate::node::mailbox) fn is_unused(&self) -> bool {
        self.kind == Kind::Unused
    }
    pub(in crate::node::mailbox) fn matches_saved(&self, saved: &MailboxSavedReport) -> bool {
        saved.event_id == self.event
            && saved.report == self.report
            && saved.disposition == MailboxReportDisposition::Ordinary
            && saved.recorded_at == self.at
    }
}

pub(in crate::node::mailbox::host) fn check_original(
    host: &MailboxHostAttachment,
    original: &super::super::Original,
    state: &super::super::preparation::State,
) -> Result<(), MailboxHostError> {
    let c = &host.host.context;
    if !state
        .host
        .as_ref()
        .is_some_and(|actual| Arc::ptr_eq(actual, &host.host))
        || !Arc::ptr_eq(&original.receive, &c.receive)
        || state.hold.as_ref() != Some(&c.hold)
        || !matches!(state.binding, super::Binding::Recorded(id) if id == c.hold.attempt_id)
    {
        return Err(MailboxHostError::History);
    }
    Ok(())
}

pub(in crate::node::mailbox::host) async fn persist(
    node: &Node,
    host: &MailboxHostAttachment,
    state: &mut super::super::preparation::State,
) -> Result<MailboxSavedReport, MailboxHostError> {
    host.close_startup_registration()?;
    let intent = state
        .host_terminal
        .as_ref()
        .expect("first intent retained")
        .clone();
    // The private unused choice requires actual unreturned-intent provenance;
    // empty registration observations alone never grant credit. A known choice
    // was derived under current completion guards and must join every root job.
    // Cancellation or the unknown retry entry cannot bypass either requirement.
    if intent.is_unused() {
        unused::check_unregistered(host).await?;
        node.journal
            .record_unused_mailbox_host_report(&NeverStartedMailboxHost::retained(
                state.host_terminal.as_ref().expect("first intent retained"),
                host.local_hold(),
            )?)
            .await?;
    } else if !intent.is_unknown() {
        host.finish_local_startup_cleanup().await?;
        node.journal
            .record_completed_mailbox_report(&JoinedMailboxCompletion {
                intent: &intent,
                hold: host.local_hold(),
            })
            .await?;
    } else {
        node.journal
            .record_mailbox_report(
                intent.event,
                &intent.report,
                MailboxReportDisposition::Ordinary,
                intent.at,
            )
            .await?;
    }
    let saved = node
        .journal
        .mailbox_report(host.local_hold().command_id)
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

impl Node {
    /// Freeze unavailable completion for this Node's actual retained host after
    /// confirmed possible dispatch. No caller outcome, usage or receipt is used.
    /// Cancellation retains the first report and closes further startup; retry
    /// persists only that report. Original full holds and resource owners remain.
    /// Stop/join existing native work with the same host's cleanup operation.
    /// An already frozen result replays only through its required original
    /// proof: native joins for known completion, never-started custody for unused.
    /// This operation cannot replace that result or bypass its evidence.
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
        check_original(host, &original, &state)?;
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
                at: UtcTimestamp::now(),
                recorded: false,
                kind: Kind::Unknown,
            });
            c.closing.store(true, Ordering::Release);
            *phase = MailboxHostLocalPhase::TerminalClaimed;
        }
        // The first claim is irreversible even if a poisoned registration gate
        // refuses closure. Native owners remain retained for actual stop/join.
        persist(self, host, &mut state).await
    }
}

#[cfg(test)]
mod tests;
#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use tests::assert_known_write_retry;
#[cfg(test)]
pub(in crate::node::mailbox) use tests::assert_unknown_report;
