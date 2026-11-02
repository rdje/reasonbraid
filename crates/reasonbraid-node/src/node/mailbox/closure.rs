//! Local closure of the actual retained original, before any producer exists.
use super::{preparation::Binding, Node, RetainedMailboxOriginal};
use crate::{
    MailboxBudgetError, MailboxJournalError, MailboxReportDisposition, MailboxSavedReport,
};
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    EventId, MailboxFailureReason, MailboxOutcome, MailboxReport, MailboxUsage, ProviderAttemptId,
    ProviderAttemptState,
};

/// Closed vocabulary for a refusal before execution; ExecutionFailed is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxBeforeDispatchReason {
    LocalAdmissionRefused,
    InputUnsupported,
    RuntimeUnavailable,
}
impl MailboxBeforeDispatchReason {
    fn failure(self) -> MailboxFailureReason {
        match self {
            Self::LocalAdmissionRefused => MailboxFailureReason::LocalAdmissionRefused,
            Self::InputUnsupported => MailboxFailureReason::InputUnsupported,
            Self::RuntimeUnavailable => MailboxFailureReason::RuntimeUnavailable,
        }
    }
}

// Stored on the ACTUAL live slot before its first closure write. Internal copies
// are report DATA, never replacement custody, a launch permit or resource proof.
#[derive(Clone)]
pub(super) struct Intent {
    event: EventId,
    report: MailboxReport,
    at: DateTime<Utc>,
    recorded: bool,
}
impl Intent {
    pub(super) fn is_recorded(&self) -> bool {
        self.recorded
    }
    pub(super) fn matches_saved(&self, saved: &MailboxSavedReport) -> bool {
        saved.event_id == self.event
            && saved.report == self.report
            && saved.disposition == MailboxReportDisposition::Ordinary
            && saved.recorded_at == self.at
    }
}

/// Live alias after local closure. Saved report access exposes DATA only; no
/// public constructor/Clone/serde, budget release or central delivery is provided.
#[must_use = "retain the actual closed original until report delivery or handoff"]
pub struct ClosedMailboxOriginal {
    original: RetainedMailboxOriginal,
    saved: MailboxSavedReport,
}
impl ClosedMailboxOriginal {
    pub fn original(&self) -> &RetainedMailboxOriginal {
        &self.original
    }
    pub fn saved_report(&self) -> &MailboxSavedReport {
        &self.saved
    }
}
impl std::fmt::Debug for ClosedMailboxOriginal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClosedMailboxOriginal { actual live original; saved local report DATA }")
    }
}

pub enum MailboxCloseError {
    ForeignOriginal,
    HostOwned,
    ReasonChanged,
    History,
    Journal(Box<MailboxJournalError>),
    Budget(Box<MailboxBudgetError>),
}
impl From<MailboxJournalError> for MailboxCloseError {
    fn from(error: MailboxJournalError) -> Self {
        Self::Journal(Box::new(error))
    }
}
impl From<MailboxBudgetError> for MailboxCloseError {
    fn from(error: MailboxBudgetError) -> Self {
        Self::Budget(Box::new(error))
    }
}
impl std::fmt::Display for MailboxCloseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ForeignOriginal => "mailbox original belongs to another Node runtime",
            Self::HostOwned => "mailbox original is retained by its actual host owner",
            Self::ReasonChanged => "mailbox original closure reason is already fixed",
            Self::History => "mailbox original closure history is incomplete or conflicts",
            Self::Journal(_) => "mailbox original closure journal did not complete",
            Self::Budget(_) => "mailbox original retained hold history did not verify",
        })
    }
}
impl std::fmt::Debug for MailboxCloseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxCloseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(&**error),
            Self::Budget(error) => Some(&**error),
            _ => None,
        }
    }
}

impl Node {
    /// Freeze a named refusal on this Node's actual retained never-started slot.
    /// Cancellation retains the first event/report/attempt in the slot. Offline
    /// closure needs no fresh authority or receipt RPC and grants no execution.
    /// The strict journal transaction refuses any possible-dispatch history.
    /// Existing full holds stay full; actual host accounting remains separate.
    pub async fn close_mailbox_original_before_dispatch(
        &self,
        original: &RetainedMailboxOriginal,
        reason: MailboxBeforeDispatchReason,
    ) -> Result<ClosedMailboxOriginal, MailboxCloseError> {
        if !original.is_retained_by(self) {
            return Err(MailboxCloseError::ForeignOriginal);
        }
        // Preparation and future actual host startup share this original slot.
        // There is no producer-start API yet. Host integration must claim its
        // once-only phase under this same lock before a dispatch/start await.
        let mut state = original.original.preparation.lock().await;
        if state.host.is_some() {
            return Err(MailboxCloseError::HostOwned);
        }
        let attempt = match state.binding {
            Binding::Unchosen => {
                let id = ProviderAttemptId::new();
                state.binding = Binding::Chosen(id);
                id
            }
            Binding::Chosen(id) | Binding::Recorded(id) => id,
        };
        let failure = MailboxOutcome::KnownFailure {
            reason: reason.failure(),
        };
        if let Some(intent) = &state.closure {
            if intent.report.outcome != failure {
                return Err(MailboxCloseError::ReasonChanged);
            }
        } else {
            // No await between the actual closing choice and its durable intent
            // retained here. Even failure before body/attempt commit stays closed
            // to preparation; a retry can only persist this same first report.
            state.closure = Some(Intent {
                event: EventId::new(),
                report: MailboxReport {
                    command_id: original.command_id(),
                    attempt_id: attempt,
                    outcome: failure,
                    usage: Some(MailboxUsage {
                        calls: Some(0),
                        input_tokens: Some(0),
                        output_tokens: Some(0),
                        wall_clock_seconds: Some(0),
                    }),
                },
                at: Utc::now(),
                recorded: false,
            });
        }
        let intent = state
            .closure
            .as_ref()
            .expect("first closure retained")
            .clone();
        self.journal
            .record_mailbox_original(original.request_id(), original.data().command(), intent.at)
            .await?;
        if !matches!(state.binding, Binding::Recorded(_)) {
            self.journal
                .prepare_mailbox_attempt(original.command_id(), attempt, intent.at)
                .await?;
            state.binding = Binding::Recorded(attempt);
        }
        let recorded = self
            .journal
            .mailbox_attempt(original.command_id())
            .await?
            .ok_or(MailboxCloseError::History)?;
        if recorded.attempt_id != attempt
            || !matches!(
                recorded.status,
                ProviderAttemptState::Prepared | ProviderAttemptState::FailedBeforeDispatch
            )
        {
            return Err(MailboxCloseError::History);
        }
        if let Some(expected) = &state.hold {
            let hold = self
                .journal
                .mailbox_local_hold(original.command_id())
                .await?
                .ok_or(MailboxCloseError::History)?;
            if hold != *expected {
                return Err(MailboxCloseError::History);
            }
        }
        if !intent.recorded {
            self.journal
                .record_mailbox_before_dispatch_report(intent.event, &intent.report, intent.at)
                .await?;
            state
                .closure
                .as_mut()
                .expect("first closure retained")
                .recorded = true;
        }
        let saved = self
            .journal
            .mailbox_report(original.command_id())
            .await?
            .ok_or(MailboxCloseError::History)?;
        if !intent.matches_saved(&saved) {
            return Err(MailboxCloseError::History);
        }
        Ok(ClosedMailboxOriginal {
            original: RetainedMailboxOriginal {
                runtime: self.mailbox.clone(),
                original: original.original.clone(),
            },
            saved,
        })
    }
}

#[cfg(test)]
mod tests;
