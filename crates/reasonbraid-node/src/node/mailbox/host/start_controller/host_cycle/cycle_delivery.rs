//! Retain actual outbox/retirement operations without restarting hosted work.
use super::*;

impl MailboxHostCycleController {
    pub(in crate::node::mailbox) fn first_failure_arc(&self) -> Option<Arc<MailboxHostError>> {
        self.failure.clone()
    }
    pub(in crate::node::mailbox) fn finish_error_arc(&self) -> Option<Arc<MailboxHostError>> {
        self.last_error
            .clone()
            .or_else(|| self.delivery.as_ref().and_then(Retained::error_arc))
            .or_else(|| self.retirement.as_ref().and_then(Retained::error_arc))
    }

    /// Release pending finishing futures and their locks. Original outbox and
    /// retirement intents remain for guarded retry; completed results stay exact.
    /// This is not report, root-join, credit or retirement proof.
    pub fn close_finishing_observers(&mut self) {
        if let Some(delivery) = self.delivery.as_mut() {
            delivery.close_pending();
        }
        if let Some(retirement) = self.retirement.as_mut() {
            retirement.close_pending();
        }
    }

    /// Current original delivery attempt. Pending and Deferred are not central
    /// acceptance; a recorded receipt is historical transport DATA only.
    pub fn delivery_result(
        &self,
    ) -> Option<Result<&MailboxReportDeliveryProgress, &MailboxHostError>> {
        self.delivery.as_ref()?.result()
    }

    /// First result of the current retirement attempt. A successful completed
    /// result stays historical DATA, not fresh proof or a new execution owner.
    pub fn retirement_result(&self) -> Option<Result<&MailboxRecorded, &MailboxHostError>> {
        self.retirement.as_ref()?.result()
    }

    /// Progress the same hosted cycle, frozen report delivery and actual joined-
    /// host retirement. None is a delivery deferral. A canceled borrowed finish
    /// retains its pending HTTP/SQL future; repeat resumes it unchanged.
    ///
    /// Only a completed delivery error/deferral or retirement error starts a new
    /// attempt through the original API, never another producer. Receipt DATA
    /// cannot replace retirement's actual host, joins, first report and durable
    /// acceptance checks. Completed success is cached historical DATA; later
    /// Claims must independently use Node's original durable controller gates.
    pub async fn finish(&mut self) -> Result<Option<&MailboxRecorded>, &MailboxHostError> {
        if self.progress().await.is_err() {
            return Err(self
                .last_error
                .as_deref()
                .expect("original local report/cleanup error"));
        }
        let command = self
            .result()
            .expect("actual local report")
            .report
            .command_id;
        let retry_delivery = self
            .delivery
            .as_ref()
            .and_then(Retained::result)
            .is_some_and(|result| {
                matches!(result, Err(_) | Ok(MailboxReportDeliveryProgress::Deferred))
            });
        if self.delivery.is_none() || retry_delivery {
            let node = self.startup._node.clone();
            self.delivery = Some(Retained::new(async move {
                node.deliver_mailbox_report(command)
                    .await
                    .map_err(|error| MailboxHostError::ReportDelivery(Box::new(error)))
            }));
        }
        if matches!(
            self.delivery.as_mut().unwrap().wait().await?,
            MailboxReportDeliveryProgress::Deferred
        ) {
            return Ok(None);
        }
        let retry_retirement = self
            .retirement
            .as_ref()
            .and_then(Retained::result)
            .is_some_and(|result| result.is_err());
        if self.retirement.is_none() || retry_retirement {
            let node = self.startup._node.clone();
            let host = self.startup.host();
            self.retirement = Some(Retained::new(async move {
                node.retire_mailbox_controller(&host).await
            }));
        }
        self.retirement.as_mut().unwrap().wait().await.map(Some)
    }
}
