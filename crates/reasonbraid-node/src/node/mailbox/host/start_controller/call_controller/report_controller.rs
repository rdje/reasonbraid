//! Retain report persistence without re-entering a producer operation.
use super::*;
use crate::MailboxSavedReport;
#[cfg(test)]
mod report_retry;
#[cfg(test)]
mod report_unknown;

#[derive(Clone)]
enum ReportOperation {
    Known(Vec<Arc<ReadyMailboxHostCall>>),
    Unknown,
}

/// One report operation backed by the actual original host and, for known
/// completion, its bounded ordered Call owners.
/// Storage failure is retryable; producer results and the original terminal
/// choice stay with their original owners. No Clone or history constructor.
#[must_use = "retain original report persistence through cancellation and retry"]
pub struct MailboxHostReportController {
    node: Node,
    intent: Arc<MailboxHostLocalIntent>,
    operation: ReportOperation,
    attempt: Retained<MailboxSavedReport>,
}
impl std::fmt::Debug for MailboxHostReportController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostReportController { actual original report persistence }")
    }
}
fn report_attempt(
    node: Node,
    intent: Arc<MailboxHostLocalIntent>,
    operation: ReportOperation,
) -> Retained<MailboxSavedReport> {
    Retained::new(async move {
        match operation {
            ReportOperation::Known(calls) => {
                let consumers: Vec<_> = calls.iter().map(|call| call.consumer()).collect();
                node.record_mailbox_host_known_calls(&consumers).await
            }
            ReportOperation::Unknown => {
                node.record_mailbox_host_unknown(&intent.attachment()).await
            }
        }
    })
}
impl MailboxHostReportController {
    pub(in crate::node::mailbox::host::start_controller) fn failure(
        &self,
    ) -> Option<Arc<MailboxHostError>> {
        self.attempt.error_arc()
    }
    pub(in crate::node::mailbox::host::start_controller) fn close_observers(&mut self) {
        self.attempt.close_pending();
    }
    /// Result of the current persistence attempt. A failed attempt remains the
    /// same borrowed failure until explicit retry; pending is no terminal proof.
    pub fn result(&self) -> Option<Result<&MailboxSavedReport, &MailboxHostError>> {
        self.attempt.result()
    }
    /// Observe the same retained attempt. Canceling this borrowed observer does
    /// not drop its future or choose another event, report, time or usage.
    pub async fn persist(&mut self) -> Result<&MailboxSavedReport, &MailboxHostError> {
        self.attempt.wait().await
    }
    /// Retry only a finished failure through the same original report API.
    /// A pending attempt resumes unchanged; success stays cached. The original
    /// Node decides whether a first choice exists and enforces its native joins,
    /// exact persistence and once accounting. No producer operation is called.
    pub async fn retry(&mut self) -> Result<&MailboxSavedReport, &MailboxHostError> {
        if matches!(self.attempt.result(), Some(Err(_))) {
            self.attempt = report_attempt(
                self.node.clone(),
                self.intent.clone(),
                self.operation.clone(),
            );
        }
        self.persist().await
    }
    /// Drop a pending report future before joining the original root, releasing
    /// its held original locks. Completed results remain unchanged. This closes
    /// work, not report retry: an actual first choice survives and may still be
    /// persisted. Without a first choice, cleanup grants no known outcome.
    /// Stop pending startup/Call producer controllers separately before cleanup.
    pub async fn finish_root_cleanup(&mut self) -> Result<(), MailboxHostError> {
        self.close_observers();
        self.intent
            .attachment()
            .finish_local_startup_cleanup()
            .await
    }
}
impl<S> MailboxHostStartupController<S> {
    /// Retain conservative reporting on this actual host, including after a
    /// failed startup. Stop pending producer controllers first; this method
    /// starts no work and creates no completion proof. The original Node must
    /// establish possible dispatch and retains the exact first terminal choice
    /// and full unknown holds. Original cleanup remains explicit.
    pub fn unknown_report_controller(&self) -> MailboxHostReportController {
        MailboxHostReportController {
            node: self._node.clone(),
            attempt: report_attempt(
                self._node.clone(),
                self.intent.clone(),
                ReportOperation::Unknown,
            ),
            intent: self.intent.clone(),
            operation: ReportOperation::Unknown,
        }
    }
    /// Retain one to eight actual prepared Calls from this startup, in received
    /// order. This only keeps live aliases; original Node terminal guards still
    /// require the exact complete registry and current accepted worker result
    /// before the first known choice. No saved result creates that authority.
    pub fn known_report_controller(
        &self,
        calls: &[&MailboxHostCallController],
    ) -> Result<MailboxHostReportController, MailboxHostError> {
        if !(1..=8).contains(&calls.len()) {
            return Err(MailboxHostError::CallConflict);
        }
        let mut originals = Vec::with_capacity(calls.len());
        for call in calls {
            if !Arc::ptr_eq(&self.intent, &call.intent) {
                return Err(MailboxHostError::ForeignOriginal);
            }
            let ready = call
                .preparation
                .result()
                .and_then(Result::ok)
                .ok_or(MailboxHostError::CallReceiveIncomplete)?;
            originals.push(ready.clone());
        }
        let operation = ReportOperation::Known(originals);
        Ok(MailboxHostReportController {
            node: self._node.clone(),
            attempt: report_attempt(self._node.clone(), self.intent.clone(), operation.clone()),
            intent: self.intent.clone(),
            operation,
        })
    }
}
