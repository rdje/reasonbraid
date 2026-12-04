//! Actual attached original with no local intent ever returned to a producer.
use super::*;
use crate::{MailboxBeforeDispatchReason, MailboxLocalHold};
use reasonbraid_core::MailboxUsage;

/// Only this original's private first unused choice can supply this borrow.
/// Fields/constructor are private; no Clone, serde or public DATA conversion.
pub(crate) struct NeverStartedMailboxHost<'a> {
    intent: &'a Intent,
    hold: &'a MailboxLocalHold,
}
impl<'a> NeverStartedMailboxHost<'a> {
    pub(super) fn retained(
        intent: &'a Intent,
        hold: &'a MailboxLocalHold,
    ) -> Result<Self, MailboxHostError> {
        if !intent.is_unused() {
            return Err(MailboxHostError::History);
        }
        Ok(Self { intent, hold })
    }
    pub(crate) fn parts(&self) -> (EventId, &MailboxReport, UtcTimestamp, &MailboxLocalHold) {
        (
            self.intent.event,
            &self.intent.report,
            self.intent.at,
            self.hold,
        )
    }
}

// Absence alone grants nothing. The caller holds the actual original mutex and
// has a private unused choice, or is checking its Prepared/unreturned-intent
// birth invariant before freezing that choice. All startup/Call factories need
// the unconstructible local-intent handle returned only after Dispatched.
pub(super) async fn check_unregistered(
    host: &MailboxHostAttachment,
) -> Result<(), MailboxHostError> {
    if host.host.startup.get().is_some() || !host.host.calls.lock().await.is_empty() {
        return Err(MailboxHostError::UnusedUnavailable);
    }
    Ok(())
}

impl Node {
    /// Freeze a named local refusal for this actual host before a dispatch
    /// intent could be returned. Phase/row/EOF/report DATA supplies no proof.
    /// This operation serializes with that original's intent/start/terminal
    /// factory and requires Prepared history plus no retained startup or Calls.
    /// Any possible dispatch remains unavailable for known-unused credit.
    ///
    /// The first reason/event/report/time is fixed before writes; cancellation
    /// or storage failure keeps it closed for exact retry, including Offline.
    /// Terminal/report/zero local settlement commit together. The full hold and
    /// cumulative admission remain history. Returned report grants no further
    /// credit, central settlement, input ACK or new execution.
    pub async fn record_mailbox_host_unused(
        &self,
        host: &MailboxHostAttachment,
        reason: MailboxBeforeDispatchReason,
    ) -> Result<MailboxSavedReport, MailboxHostError> {
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let c = &host.host.context;
        let original = c.original.upgrade().ok_or(MailboxHostError::RuntimeGone)?;
        let mut state = original.preparation.lock().await;
        check_original(host, &original, &state)?;
        let outcome = MailboxOutcome::KnownFailure {
            reason: reason.failure(),
        };
        if let Some(first) = &state.host_terminal {
            if !first.is_unused() {
                return Err(MailboxHostError::UnusedUnavailable);
            }
            if first.report.outcome != outcome {
                return Err(MailboxHostError::History);
            }
        } else {
            c.check_open()?;
            let attempt = self
                .journal
                .mailbox_attempt(c.hold.command_id)
                .await?
                .ok_or(MailboxHostError::History)?;
            if attempt.attempt_id != c.hold.attempt_id {
                return Err(MailboxHostError::History);
            }
            if attempt.status != ProviderAttemptState::Prepared {
                return Err(MailboxHostError::UnusedUnavailable);
            }
            let hold = self
                .journal
                .mailbox_local_hold(c.hold.command_id)
                .await?
                .ok_or(MailboxHostError::History)?;
            if hold != c.hold {
                return Err(MailboxHostError::History);
            }
            check_unregistered(host).await?;
            let mut phase = host.host.phase.lock().await;
            if !matches!(
                *phase,
                MailboxHostLocalPhase::Attached | MailboxHostLocalPhase::IntentClaimed
            ) {
                return Err(MailboxHostError::UnusedUnavailable);
            }
            state.host_terminal = Some(Intent {
                event: EventId::new(),
                report: MailboxReport {
                    command_id: c.hold.command_id,
                    attempt_id: c.hold.attempt_id,
                    outcome,
                    usage: Some(MailboxUsage {
                        calls: Some(0),
                        input_tokens: Some(0),
                        output_tokens: Some(0),
                        wall_clock_seconds: Some(0),
                    }),
                },
                at: UtcTimestamp::now(),
                recorded: false,
                kind: Kind::Unused,
            });
            c.closing.store(true, Ordering::Release);
            *phase = MailboxHostLocalPhase::TerminalClaimed;
        }
        persist(self, host, &mut state).await
    }
}

#[cfg(all(test, unix))]
mod tests;
