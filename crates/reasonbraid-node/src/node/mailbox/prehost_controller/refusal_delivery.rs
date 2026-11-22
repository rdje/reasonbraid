//! Frozen delivery followed by retirement of the same actual refusal owner.
use super::*;

impl MailboxCycleController {
    // Native diagnostic aliases only, never a replacement for actual custody.
    pub(in crate::node::mailbox) fn first_failure_arc(&self) -> Option<Arc<MailboxHostError>> {
        self.failure.clone().or_else(|| {
            self.hosted
                .as_ref()
                .and_then(|hosted| hosted.first_failure_arc())
        })
    }
    pub(in crate::node::mailbox) fn finish_error_arc(&self) -> Option<Arc<MailboxHostError>> {
        if let Some(hosted) = &self.hosted {
            return hosted.finish_error_arc();
        }
        self.last_error
            .clone()
            .or_else(|| self.delivery.as_ref().and_then(Retained::error_arc))
            .or_else(|| self.retirement.as_ref().and_then(Retained::error_arc))
    }

    /// Current original delivery observation; Deferred is not acceptance.
    pub fn delivery_result(
        &self,
    ) -> Option<Result<&MailboxReportDeliveryProgress, &MailboxHostError>> {
        if let Some(hosted) = &self.hosted {
            return hosted.delivery_result();
        }
        self.delivery.as_ref()?.result()
    }
    /// Cached insertion result is historical DATA, never current owner proof.
    pub fn retirement_result(&self) -> Option<Result<&MailboxRecorded, &MailboxHostError>> {
        if let Some(hosted) = &self.hosted {
            return hosted.retirement_result();
        }
        self.retirement.as_ref()?.result()
    }

    /// Close only pending transport/retirement observations and release their
    /// locks. Actual original owners/intents remain for guarded retry, including
    /// after an uncertain commit. Completed results stay unchanged. This grants
    /// no outcome, cleanup, credit or retirement proof and starts no producer.
    pub fn close_finishing_observers(&mut self) {
        if let Some(hosted) = self.hosted.as_mut() {
            hosted.close_finishing_observers();
        }
        if let Some(delivery) = self.delivery.as_mut() {
            delivery.close_pending();
        }
        if let Some(retirement) = self.retirement.as_mut() {
            retirement.close_pending();
        }
    }

    /// Finish actual setup/hosted work or local refusal, then frozen delivery and
    /// native retirement. None means delivery deferred. Canceling a borrowed
    /// observer retains each actual pending future. Only completed deferral or
    /// errors retry original APIs; no producer or first report is repeated.
    ///
    /// Retirement captures the actual closed Original/host, not report DATA.
    /// After observing its success, release setup and closure aliases so the
    /// Original may collect. Saved report and cached insertion result remain
    /// historical DATA; neither can recreate custody or authorize a new Claim.
    pub async fn finish(&mut self) -> Result<Option<&MailboxRecorded>, &MailboxHostError> {
        if self.preparation.is_some() {
            let _ = self.prepare().await;
        }
        if self.hosted.is_none() {
            return self.finish_refusal().await;
        }
        self.hosted
            .as_mut()
            .expect("prepared hosted controller")
            .finish()
            .await
    }

    async fn finish_refusal(&mut self) -> Result<Option<&MailboxRecorded>, &MailboxHostError> {
        if self.progress().await.is_err() {
            return Err(self.last_error.as_deref().expect("actual refusal error"));
        }
        let retry_delivery = self
            .delivery
            .as_ref()
            .and_then(Retained::result)
            .is_some_and(|result| {
                matches!(result, Err(_) | Ok(MailboxReportDeliveryProgress::Deferred))
            });
        if self.delivery.is_none() || retry_delivery {
            let node = self.node.clone();
            let command = self.command;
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
            let node = self.node.clone();
            let owner = self
                .refusal
                .as_ref()
                .unwrap()
                .owner
                .as_ref()
                .expect("actual refusal owner before retirement");
            self.retirement = Some(match owner {
                RefusalOwner::Closed(closed) => {
                    let closed = closed.clone();
                    Retained::new(
                        async move { node.retire_closed_mailbox_controller(&closed).await },
                    )
                }
                RefusalOwner::Host(host) => {
                    let host = host.clone();
                    Retained::new(async move { node.retire_mailbox_controller(&host).await })
                }
            });
        }
        if self.retirement.as_mut().unwrap().wait().await.is_ok() {
            self.original = None;
            self.refusal.as_mut().unwrap().owner = None;
        }
        self.retirement
            .as_ref()
            .unwrap()
            .result()
            .unwrap()
            .map(Some)
    }
}
