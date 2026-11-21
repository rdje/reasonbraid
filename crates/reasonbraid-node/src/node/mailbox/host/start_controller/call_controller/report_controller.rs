//! Retain report persistence without re-entering a producer operation.
use super::*;
use crate::MailboxSavedReport;
#[cfg(test)]
mod report_retry;

/// One report operation backed by the actual bounded ordered Call owners.
/// Storage failure is retryable; producer results and the original terminal
/// choice stay with their original owners. No Clone or history constructor.
#[must_use = "retain original report persistence through cancellation and retry"]
pub struct MailboxHostReportController {
    node: Node,
    calls: Vec<Arc<ReadyMailboxHostCall>>,
    attempt: Retained<MailboxSavedReport>,
}
impl std::fmt::Debug for MailboxHostReportController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostReportController { actual original report persistence }")
    }
}
fn known_attempt(
    node: Node,
    calls: Vec<Arc<ReadyMailboxHostCall>>,
) -> Retained<MailboxSavedReport> {
    Retained::new(async move {
        let consumers: Vec<_> = calls.iter().map(|call| call.consumer()).collect();
        node.record_mailbox_host_known_calls(&consumers).await
    })
}
impl MailboxHostReportController {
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
            self.attempt = known_attempt(self.node.clone(), self.calls.clone());
        }
        self.persist().await
    }
}
impl MailboxHostStartupController {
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
        Ok(MailboxHostReportController {
            node: self._node.clone(),
            attempt: known_attempt(self._node.clone(), originals.clone()),
            calls: originals,
        })
    }
}
