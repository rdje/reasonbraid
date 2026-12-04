//! Actual completed first-choice borrow for durable scheduling retirement only.
use super::*;
use crate::node::mailbox::{closure, Original};
use crate::{MailboxJournalError, MailboxRecorded};
use chrono::Utc;
mod closed_cycle;

// Both variants borrow the ACTUAL recorded choice under its original mutex.
// Unhosted is minted only with host absent; Hosted requires actual root joins.
enum First<'a> {
    Hosted(&'a Intent),
    Unhosted(&'a closure::Intent),
}
/// No public constructor, Clone, serde or DATA-to-owner conversion.
pub(crate) struct CompletedMailboxControllerRetirement<'a> {
    source: &'a crate::MailboxWireOriginalData,
    first: First<'a>,
    saved: &'a MailboxSavedReport,
}
impl CompletedMailboxControllerRetirement<'_> {
    pub(crate) fn parts(
        &self,
    ) -> Result<(&crate::MailboxWireOriginalData, &MailboxSavedReport), MailboxJournalError> {
        let exact = match self.first {
            First::Hosted(first) => first.is_recorded() && first.matches_saved(self.saved),
            First::Unhosted(first) => first.is_recorded() && first.matches_saved(self.saved),
        };
        if !exact {
            return Err(MailboxJournalError::Incomplete);
        }
        Ok((self.source, self.saved))
    }
}

// Historical first-choice DATA retained on this ACTUAL closed host only after
// durable retirement. It creates no original, native job, grant or fresh choice.
pub(in crate::node::mailbox::host) struct RetiredController {
    saved: MailboxSavedReport,
}
#[cfg(test)]
pub(in crate::node::mailbox) struct RetirementPause {
    arrived: tokio::sync::oneshot::Sender<()>,
    release: tokio::sync::oneshot::Receiver<()>,
}
#[cfg(test)]
impl Original {
    pub(in crate::node::mailbox) fn pause_controller_retirement_for_test(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        let (arrived, observed) = tokio::sync::oneshot::channel();
        let (release, waiting) = tokio::sync::oneshot::channel();
        let mut slot = self.retirement_pause.lock().unwrap();
        assert!(slot.is_none());
        *slot = Some(RetirementPause {
            arrived,
            release: waiting,
        });
        (observed, release)
    }
    async fn observe_controller_retirement_commit_for_test(&self) {
        let pause = { self.retirement_pause.lock().unwrap().take() };
        if let Some(pause) = pause {
            let _ = pause.arrived.send(());
            let _ = pause.release.await;
        }
    }
}
#[cfg(test)]
impl MailboxHostAttachment {
    pub(in crate::node::mailbox) fn pause_controller_retirement_after_commit_for_test(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        self.host
            .context
            .original
            .upgrade()
            .unwrap()
            .pause_controller_retirement_for_test()
    }
}

impl Node {
    /// Retire this actual host's accepted first report and joined root, then
    /// remove only its registry aliases. Offline/replay is allowed; historical
    /// retirement data on the same closed host creates no execution authority.
    pub async fn retire_mailbox_controller(
        &self,
        host: &MailboxHostAttachment,
    ) -> Result<MailboxRecorded, MailboxHostError> {
        let _controller = self.mailbox.controller.lock().await;
        self.retire_mailbox_controller_locked(host).await
    }

    // Caller holds the controller mutex; all attempts, including reconciliation,
    // re-enter original proof checks rather than trusting the pending signal.
    async fn retire_mailbox_controller_locked(
        &self,
        host: &MailboxHostAttachment,
    ) -> Result<MailboxRecorded, MailboxHostError> {
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if let Some(retired) = host.host.controller_retirement.get() {
            if host.local_startup_cleanup_phase() != crate::MailboxHostStartupCleanupPhase::Joined {
                return Err(MailboxHostError::StartupCleanupIncomplete);
            }
            let recorded = self
                .journal
                .replay_mailbox_controller_retirement(host.original_data(), &retired.saved)
                .await?;
            self.evict_retired_mailbox_original(
                host.original_data(),
                host.host.context.original.upgrade().as_ref(),
            )?;
            return Ok(recorded);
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
        self.check_mailbox_controller_retirement_cycle(host.original_data(), &saved)
            .await?;
        original.retirement_requested.store(true, Ordering::Release);
        let recorded = self
            .journal
            .record_mailbox_controller_terminal(
                &CompletedMailboxControllerRetirement {
                    source: host.original_data(),
                    first: First::Hosted(first),
                    saved: &saved,
                },
                Utc::now(),
            )
            .await?;
        #[cfg(test)]
        original
            .observe_controller_retirement_commit_for_test()
            .await;
        host.host
            .controller_retirement
            .set(RetiredController { saved })
            .map_err(|_| MailboxHostError::History)?;
        // No production await separates the durable result, retained first
        // choice and exact removal. Cancellation before return is reconciled
        // from the still-retained actual original, never reconstructed history.
        self.evict_retired_mailbox_original(host.original_data(), Some(&original))?;
        Ok(recorded)
    }

    async fn check_mailbox_controller_retirement_cycle(
        &self,
        source: &crate::MailboxWireOriginalData,
        saved: &MailboxSavedReport,
    ) -> Result<(), MailboxHostError> {
        let request = source.request_id();
        let command = saved.report.command_id;
        let active = self.journal.mailbox_controller_claim().await?;
        let is_active = active
            .as_ref()
            .is_some_and(|claim| claim.request_id == request && claim.command_id == Some(command));
        if !is_active
            && !self
                .journal
                .has_mailbox_controller_retirement(request, saved.event_id)
                .await?
        {
            return Err(MailboxHostError::ControllerCycleIncomplete);
        }
        Ok(())
    }

    fn evict_retired_mailbox_original(
        &self,
        source: &crate::MailboxWireOriginalData,
        actual: Option<&Arc<Original>>,
    ) -> Result<(), MailboxHostError> {
        let command = source.command().as_parts().command_id;
        let request = source.request_id();
        let mut entries = self
            .mailbox
            .entries
            .lock()
            .map_err(|_| MailboxHostError::History)?;
        let owner = entries.commands.get(&command).cloned();
        let mapped = entries.requests.get(&request).copied();
        if entries
            .requests
            .iter()
            .any(|(key, value)| *value == command && *key != request)
        {
            return Err(MailboxHostError::History);
        }
        match (owner, mapped) {
            (None, None) => Ok(()),
            (Some(owner), Some(mapped)) if mapped == command => {
                let actual = actual.ok_or(MailboxHostError::History)?;
                if !Arc::ptr_eq(&owner, actual) {
                    return Err(MailboxHostError::ForeignOriginal);
                }
                entries.commands.remove(&command);
                entries.requests.remove(&request);
                Ok(())
            }
            _ => Err(MailboxHostError::History),
        }
    }

    pub(in crate::node::mailbox) async fn reconcile_mailbox_controller_retirements(
        &self,
    ) -> Result<(), MailboxHostError> {
        let originals = {
            let entries = self
                .mailbox
                .entries
                .lock()
                .map_err(|_| MailboxHostError::History)?;
            entries
                .commands
                .values()
                .filter(|original| original.retirement_requested.load(Ordering::Acquire))
                .cloned()
                .collect::<Vec<_>>()
        };
        for original in originals {
            let host = {
                let state = original.preparation.lock().await;
                state.host.clone()
            };
            if let Some(host) = host {
                self.retire_mailbox_controller_locked(&MailboxHostAttachment { host })
                    .await?;
            } else {
                self.retire_closed_mailbox_controller_locked(&original, None)
                    .await?;
            }
        }
        Ok(())
    }
}
