//! Original hosted progression; Reported is local report plus root joins only.
use super::Retained;
use super::{
    MailboxHostCallController, MailboxHostError, MailboxHostLocalIntent, MailboxHostNextController,
    MailboxHostNextKind, MailboxHostReportController, MailboxHostStartupController, Node,
};
use crate::{
    HeldMailboxWorkerConfig, MailboxHostAttachment, MailboxRecorded, MailboxReportDeliveryProgress,
    MailboxSavedReport,
};
use std::sync::Arc;
mod cycle_delivery;

/// Scheduling observations only. No phase supplies a producer or completion grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostCyclePhase {
    Startup,
    Next,
    CallPreparation,
    Source,
    Worker,
    KnownReport,
    Cleanup,
    ConservativeReport,
    /// First report stored locally and original root joined, not delivered or retired.
    Reported,
}

/// Compose actual original controllers outside canceled borrowed observers.
/// No Clone, history constructor, detached task or producer retry is supplied.
#[must_use = "retain actual cycle owners through original cleanup and terminal handoff"]
pub struct MailboxHostCycleController {
    settings: Arc<HeldMailboxWorkerConfig>,
    startup: MailboxHostStartupController,
    next: Vec<MailboxHostNextController>,
    calls: Vec<MailboxHostCallController>,
    report: Option<MailboxHostReportController>,
    phase: MailboxHostCyclePhase,
    cleanup: Option<super::super::startup::JoinedMailboxStartup>,
    failure: Option<Arc<MailboxHostError>>,
    last_error: Option<Arc<MailboxHostError>>,
    delivery: Option<Retained<MailboxReportDeliveryProgress>>,
    retirement: Option<Retained<MailboxRecorded>>,
}

impl std::fmt::Debug for MailboxHostCycleController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostCycleController { retained original hosted operations }")
    }
}

impl MailboxHostCycleController {
    #[cfg(test)]
    pub(in crate::node::mailbox) async fn assert_late_startup_refused_for_test(
        &self,
        profile: &str,
    ) {
        assert!(matches!(
            self.startup.intent().prepare_local_startup(profile).await,
            Err(MailboxHostError::StartupClaimed)
        ));
    }

    pub fn host(&self) -> MailboxHostAttachment {
        self.startup.host()
    }
    pub fn phase(&self) -> MailboxHostCyclePhase {
        self.phase
    }
    /// Retained Call-controller count, not accepted-Call or completion evidence.
    pub fn call_count(&self) -> usize {
        self.calls.len()
    }
    /// First execution/configuration/report-choice failure, including its native
    /// cause. It stays historical after a conservative report succeeds.
    pub fn failure(&self) -> Option<&MailboxHostError> {
        self.failure.as_deref()
    }
    /// Historical native diagnostic from an actually completed cleanup walk.
    /// A cleanup error can coexist with native joins; no phase is used as proof.
    pub fn cleanup_failure(&self) -> Option<&MailboxHostError> {
        self.cleanup.as_ref()?.failure()
    }
    /// Borrow only the first locally saved report after actual root cleanup.
    /// Report DATA supplies no acceptance, retirement or continuing permission.
    pub fn result(&self) -> Option<&MailboxSavedReport> {
        if self.phase != MailboxHostCyclePhase::Reported {
            return None;
        }
        self.cleanup.as_ref()?;
        self.report.as_ref()?.result()?.ok()
    }

    fn fail(&mut self, error: Arc<MailboxHostError>) {
        self.failure.get_or_insert(error);
        self.phase = MailboxHostCyclePhase::Cleanup;
    }
    fn close_observers(&mut self) {
        // No root join may wait while another retained observer owns its lock.
        self.startup.startup.close_pending();
        for next in &mut self.next {
            next.close_observers();
        }
        for call in &mut self.calls {
            call.close_observers();
        }
        if let Some(report) = self.report.as_mut() {
            report.close_observers();
        }
        self.close_finishing_observers();
    }

    /// Explicitly stop pending observers before joining the same entire root.
    /// Cancellation/failure keeps all actual owners here for another cleanup.
    /// A completed report is unchanged; stopping grants no known-unused credit.
    pub async fn finish_root_cleanup(&mut self) -> Result<(), MailboxHostError> {
        if self.phase != MailboxHostCyclePhase::Reported {
            self.fail(Arc::new(MailboxHostError::Closing));
        }
        self.close_observers();
        self.startup.finish_cleanup().await
    }

    /// Progress the same operations until local report/root completion or a
    /// cleanup/storage failure. Losing this borrowed observer retains every
    /// pending inner future. A later call retries only cleanup or original
    /// report persistence, never a producer that already failed.
    pub async fn progress(&mut self) -> Result<&MailboxSavedReport, &MailboxHostError> {
        use MailboxHostCyclePhase::*;
        self.last_error = None;
        loop {
            if !matches!(self.phase, Cleanup | ConservativeReport | Reported) {
                if let Err(error) = self.settings.check_source() {
                    self.fail(Arc::new(MailboxHostError::Source(error)));
                }
            }
            match self.phase {
                Startup => {
                    if self.startup.start().await.is_err() {
                        self.fail(
                            self.startup
                                .startup
                                .error_arc()
                                .expect("first startup error"),
                        );
                    } else {
                        self.phase = Next;
                    }
                }
                Next => {
                    if self.next.len() == self.calls.len() {
                        match self.startup.next_step_controller() {
                            Ok(next) => self.next.push(next),
                            Err(error) => {
                                self.fail(Arc::new(error));
                                continue;
                            }
                        }
                    }
                    let family = self
                        .next
                        .last_mut()
                        .expect("actual next owner")
                        .receive()
                        .await
                        .map(|step| step.kind())
                        .ok();
                    match family {
                        Some(MailboxHostNextKind::Call) => {
                            if self.calls.len() as u64 >= self.settings.config().max_calls() {
                                self.fail(Arc::new(MailboxHostError::CallCapacity));
                                continue;
                            }
                            match self
                                .startup
                                .call_controller(self.settings.config().call_maximum())
                            {
                                Ok(call) => {
                                    self.calls.push(call);
                                    self.phase = CallPreparation;
                                }
                                Err(error) => self.fail(Arc::new(error)),
                            }
                        }
                        Some(MailboxHostNextKind::Terminal) if !self.calls.is_empty() => {
                            self.phase = Worker
                        }
                        Some(MailboxHostNextKind::Terminal) => {
                            self.fail(Arc::new(MailboxHostError::WorkerCompletionIncomplete))
                        }
                        None => self.fail(
                            self.next
                                .last()
                                .expect("actual next owner")
                                .failure()
                                .expect("first next error"),
                        ),
                    }
                }
                CallPreparation => {
                    if self
                        .calls
                        .last_mut()
                        .expect("actual Call")
                        .prepare()
                        .await
                        .is_err()
                    {
                        self.fail(
                            self.calls
                                .last()
                                .unwrap()
                                .preparation_failure()
                                .expect("first preparation error"),
                        );
                    } else {
                        self.phase = Source;
                    }
                }
                Source => {
                    if self
                        .calls
                        .last_mut()
                        .expect("actual Call")
                        .dispatch_and_complete_source()
                        .await
                        .is_err()
                    {
                        self.fail(
                            self.calls
                                .last()
                                .unwrap()
                                .source_failure()
                                .expect("first source error"),
                        );
                    } else {
                        self.phase = Next;
                    }
                }
                Worker => {
                    if self
                        .calls
                        .last_mut()
                        .expect("actual final Call")
                        .complete_worker()
                        .await
                        .is_err()
                    {
                        self.fail(
                            self.calls
                                .last()
                                .unwrap()
                                .worker_failure()
                                .expect("first worker error"),
                        );
                    } else {
                        self.phase = KnownReport;
                    }
                }
                KnownReport => {
                    if self.report.is_none() {
                        // Borrowed controller references never cross an await.
                        let report = {
                            let calls: Vec<_> = self.calls.iter().collect();
                            self.startup.known_report_controller(&calls)
                        };
                        match report {
                            Ok(report) => self.report = Some(report),
                            Err(error) => {
                                self.fail(Arc::new(error));
                                continue;
                            }
                        }
                    }
                    if self.report.as_mut().unwrap().persist().await.is_err() {
                        self.fail(
                            self.report
                                .as_ref()
                                .unwrap()
                                .failure()
                                .expect("first known report error"),
                        );
                    } else {
                        self.phase = Cleanup;
                    }
                }
                Cleanup => {
                    self.close_observers();
                    if self.cleanup.is_none() {
                        match self.startup.join_cleanup().await {
                            Ok(joined) => {
                                if let Some(error) = joined.failure_arc() {
                                    self.failure.get_or_insert(error);
                                }
                                self.cleanup = Some(joined);
                            }
                            Err(error) => {
                                self.last_error = Some(Arc::new(error));
                                return Err(self.last_error.as_deref().unwrap());
                            }
                        }
                    }
                    if self
                        .report
                        .as_ref()
                        .and_then(|report| report.result())
                        .is_some_and(|result| result.is_ok())
                    {
                        self.phase = Reported;
                    } else {
                        // The original owns its first terminal choice. The
                        // conservative entry replays that choice if already set;
                        // it cannot replace known/unused proof with report DATA.
                        self.report = None;
                        self.phase = ConservativeReport;
                    }
                }
                ConservativeReport => {
                    if self.report.is_none() {
                        self.report = Some(self.startup.unknown_report_controller());
                    }
                    if self.report.as_mut().unwrap().retry().await.is_err() {
                        self.last_error = self.report.as_ref().unwrap().failure();
                        return Err(self.last_error.as_deref().expect("first report error"));
                    }
                    self.phase = Reported;
                }
                Reported => return Ok(self.result().expect("actual saved report and joined root")),
            }
        }
    }
}

impl Node {
    /// Retain only actual local intent and the actual held settings source.
    /// Construction starts no read or producer; the original policy name must
    /// match. Progress ends at the local report/root cleanup; finish additionally
    /// delivers that frozen report and retires this actual accepted host. The
    /// pre-host known-unused path remains separate.
    pub fn mailbox_host_cycle_controller(
        &self,
        intent: MailboxHostLocalIntent,
        settings: HeldMailboxWorkerConfig,
    ) -> Result<MailboxHostCycleController, MailboxHostError> {
        self.mailbox_host_cycle_controller_shared(intent, Arc::new(settings))
    }

    pub(in crate::node::mailbox) fn mailbox_host_cycle_controller_shared(
        &self,
        intent: MailboxHostLocalIntent,
        settings: Arc<HeldMailboxWorkerConfig>,
    ) -> Result<MailboxHostCycleController, MailboxHostError> {
        let host = intent.attachment();
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        settings.check_source().map_err(MailboxHostError::Source)?;
        if settings.config().policy() != host.host.context.policy_file {
            return Err(MailboxHostError::ProfileMismatch);
        }
        let startup =
            self.mailbox_host_startup_controller(intent, settings.config().startup_profile())?;
        Ok(MailboxHostCycleController {
            settings,
            startup,
            next: Vec::new(),
            calls: Vec::new(),
            report: None,
            phase: MailboxHostCyclePhase::Startup,
            cleanup: None,
            failure: None,
            last_error: None,
            delivery: None,
            retirement: None,
        })
    }
}
