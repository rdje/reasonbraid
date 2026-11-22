//! Explicit sequential progression over real polls and actual cycle finishing.
use super::*;
use crate::MailboxSavedReport;

/// Completed scheduling observation only; every next poll uses native gates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxWorkerProgress {
    Disabled,
    Deferred,
    Metadata,
    RecoveryRequired,
    ReportDeferred,
    Retired,
}

/// Retain one actual poll/cycle until native finishing completes. No background
/// task, history constructor, Clone/serde or ordinary-work fallback is supplied.
#[must_use = "retain actual mailbox work through original closure and retirement"]
pub struct MailboxWorkerController {
    poll: MailboxPollController,
    restart: bool,
    progress: Option<MailboxWorkerProgress>,
    first_failure: Option<Arc<MailboxHostError>>,
    last_error: Option<Arc<MailboxHostError>>,
    last_retired_report: Option<MailboxSavedReport>,
    last_retired_cause: Option<Arc<MailboxHostError>>,
}
impl std::fmt::Debug for MailboxWorkerController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxWorkerController { retained actual poll/cycle; status is DATA }")
    }
}
impl MailboxWorkerController {
    pub fn progress(&self) -> Option<MailboxWorkerProgress> {
        self.progress
    }
    /// The real current operation, including bounded metadata/recovery DATA.
    pub fn poll_controller(&self) -> &MailboxPollController {
        &self.poll
    }
    pub fn cycle(&self) -> Option<&MailboxCycleController> {
        self.poll.cycle()
    }
    pub fn cycle_mut(&mut self) -> Option<&mut MailboxCycleController> {
        self.poll.cycle_mut()
    }
    /// Historical first native cause, including conservative execution/refusal.
    pub fn failure(&self) -> Option<&MailboxHostError> {
        self.first_failure.as_deref()
    }
    #[cfg(test)]
    pub(crate) fn first_failure_for_test(&self) -> Option<Arc<MailboxHostError>> {
        self.first_failure.clone()
    }
    pub fn last_error(&self) -> Option<&MailboxHostError> {
        self.last_error.as_deref()
    }
    /// Diagnostic alias of the actual current error, without cloning custody.
    pub(crate) fn last_error_arc(&self) -> Option<Arc<MailboxHostError>> {
        self.last_error.clone()
    }
    /// Only one last retired report/cause is cached, both historical DATA.
    pub fn last_retired_report(&self) -> Option<&MailboxSavedReport> {
        self.last_retired_report.as_ref()
    }
    pub fn last_retired_cause(&self) -> Option<&MailboxHostError> {
        self.last_retired_cause.as_deref()
    }

    fn fail(&mut self, error: Arc<MailboxHostError>) -> &MailboxHostError {
        self.first_failure.get_or_insert_with(|| error.clone());
        self.last_error = Some(error);
        self.last_error.as_deref().unwrap()
    }

    /// Observe one real poll and its actual cycle through native finishing.
    /// Canceling this borrowed observer keeps all pending inner operations.
    /// Report deferral/cleanup/storage errors retain the same cycle. Only
    /// observed native retirement schedules a subsequent poll; its status/cache
    /// supplies no authority and the Node independently checks current gates.
    ///
    /// Finished Claim errors retry that original API on the next advance.
    /// Disabled/deferred/metadata also re-enter native gates, preserving an
    /// active durable key. Recovery and rejected actual input remain explicit
    /// without takeover. Changed physical settings are never silently reloaded.
    pub async fn advance(&mut self) -> Result<MailboxWorkerProgress, &MailboxHostError> {
        self.last_error = None;
        if self.restart {
            self.poll = self
                .poll
                .node
                .mailbox_poll_controller_shared(self.poll.settings.clone());
            self.restart = false;
        }
        if self.poll.poll().await.is_err() {
            let error = self
                .poll
                .result
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap_err()
                .clone();
            self.restart = matches!(&*error, MailboxHostError::Claim(_))
                && self.poll.rejected_original.is_none();
            return Err(self.fail(error));
        }
        let polled = self.poll.result().unwrap().unwrap();
        let progress = if polled == MailboxPollProgress::Cycle {
            let cycle = self.poll.cycle.as_mut().expect("actual poll handoff");
            let outcome = cycle
                .finish()
                .await
                .map(|result| result.is_some())
                .map_err(|_| ());
            let cause = cycle.first_failure_arc();
            if let Some(cause) = &cause {
                self.first_failure.get_or_insert_with(|| cause.clone());
            }
            match outcome {
                Err(()) => {
                    let error = cycle
                        .finish_error_arc()
                        .expect("actual retained finish error");
                    return Err(self.fail(error));
                }
                Ok(false) => MailboxWorkerProgress::ReportDeferred,
                Ok(true) => {
                    self.last_retired_report = cycle.result().cloned();
                    self.last_retired_cause = cause;
                    self.restart = true;
                    MailboxWorkerProgress::Retired
                }
            }
        } else {
            match polled {
                MailboxPollProgress::Disabled => {
                    self.restart = true;
                    MailboxWorkerProgress::Disabled
                }
                MailboxPollProgress::Deferred => {
                    self.restart = true;
                    MailboxWorkerProgress::Deferred
                }
                MailboxPollProgress::Metadata => {
                    self.restart = true;
                    MailboxWorkerProgress::Metadata
                }
                MailboxPollProgress::RecoveryRequired => MailboxWorkerProgress::RecoveryRequired,
                MailboxPollProgress::Cycle => unreachable!("actual cycle handled above"),
            }
        };
        self.progress = Some(progress);
        Ok(progress)
    }
}
impl Node {
    /// Explicit retained mailbox progression; normal Worker wiring is separate.
    /// Construction starts no poll/producer and keeps the same physical settings.
    pub fn mailbox_worker_controller(
        &self,
        settings: HeldMailboxWorkerConfig,
    ) -> MailboxWorkerController {
        MailboxWorkerController {
            poll: self.mailbox_poll_controller(settings),
            restart: false,
            progress: None,
            first_failure: None,
            last_error: None,
            last_retired_report: None,
            last_retired_cause: None,
        }
    }
}
