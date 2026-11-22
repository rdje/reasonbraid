//! Keep an actual poll future and its real Original-to-cycle handoff.
use super::{Node, RetainedMailboxOriginal};
use crate::{
    HeldMailboxWorkerConfig, MailboxClaimProgress, MailboxClaimSnapshot, MailboxCycleController,
    MailboxDeliveryProgress, MailboxHostError, MailboxWireMetadata,
};
use std::{future::Future, pin::Pin, sync::Arc};
mod worker_progression;
pub use worker_progression::{MailboxWorkerController, MailboxWorkerProgress};

/// First poll observation DATA, never an Original, permission or retirement proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxPollProgress {
    Disabled,
    Deferred,
    RecoveryRequired,
    Metadata,
    Cycle,
}
type Poll = Pin<Box<dyn Future<Output = Result<MailboxClaimProgress, MailboxHostError>> + Send>>;

/// One actual polling operation, retained outside canceled borrowed observers.
/// No detached task, Clone/serde or factory from rows/observations is supplied.
#[must_use = "retain actual polling/cycle custody through closure and retirement"]
pub struct MailboxPollController {
    node: Node,
    settings: Arc<HeldMailboxWorkerConfig>,
    pending: Option<Poll>,
    result: Option<Result<MailboxPollProgress, Arc<MailboxHostError>>>,
    cycle: Option<Box<MailboxCycleController>>,
    delivery: Option<MailboxDeliveryProgress>,
    metadata: Option<Box<MailboxWireMetadata>>,
    recovery: Option<Box<MailboxClaimSnapshot>>,
    rejected_original: Option<RetainedMailboxOriginal>,
}
impl std::fmt::Debug for MailboxPollController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxPollController { actual retained poll; no DATA-derived owner }")
    }
}

impl MailboxPollController {
    /// First completed observation. Pending is not Empty or continuing eligibility.
    pub fn result(&self) -> Option<Result<MailboxPollProgress, &MailboxHostError>> {
        self.result
            .as_ref()
            .map(|result| result.as_ref().copied().map_err(Arc::as_ref))
    }
    pub fn cycle(&self) -> Option<&MailboxCycleController> {
        self.cycle.as_deref()
    }
    /// Mutably borrow only the actual returned cycle, never construct one from phase.
    pub fn cycle_mut(&mut self) -> Option<&mut MailboxCycleController> {
        self.cycle.as_deref_mut()
    }
    /// First transport receipt/defer DATA; no producer or credit follows.
    pub fn delivery_result(&self) -> Option<&MailboxDeliveryProgress> {
        self.delivery.as_ref()
    }
    pub fn metadata(&self) -> Option<&MailboxWireMetadata> {
        self.metadata.as_deref()
    }
    pub fn recovery(&self) -> Option<&MailboxClaimSnapshot> {
        self.recovery.as_deref()
    }
    /// Keep actual input if another actual cycle already claimed it or current
    /// membership refuses. This observation never transfers that other custody.
    pub fn rejected_original(&self) -> Option<&RetainedMailboxOriginal> {
        self.rejected_original.as_ref()
    }

    /// Observe the same first native poll/receipt future. Losing a borrowed
    /// observer keeps it here; successful receive is handed to the real cycle
    /// synchronously, before any further wait. Changed held settings after
    /// receive yield only an already refused actual cycle for guarded closure.
    ///
    /// Repeated calls return the first outcome/cause without another network
    /// request or producer. Metadata/recovery supplies DATA only. A new poll
    /// must independently re-enter the Node's original durable gates.
    pub async fn poll(&mut self) -> Result<MailboxPollProgress, &MailboxHostError> {
        if let Some(pending) = self.pending.as_mut() {
            let result = pending.as_mut().await;
            self.pending = None;
            let result = match result {
                Err(error) => Err(error),
                Ok(MailboxClaimProgress::Disabled) => Ok(MailboxPollProgress::Disabled),
                Ok(MailboxClaimProgress::Deferred) => Ok(MailboxPollProgress::Deferred),
                Ok(MailboxClaimProgress::Metadata(metadata)) => {
                    self.metadata = Some(metadata);
                    Ok(MailboxPollProgress::Metadata)
                }
                Ok(MailboxClaimProgress::RecoveryRequired(recovery)) => {
                    self.recovery = Some(recovery);
                    Ok(MailboxPollProgress::RecoveryRequired)
                }
                Ok(MailboxClaimProgress::Original { original, delivery }) => {
                    self.delivery = Some(delivery);
                    match self
                        .node
                        .mailbox_cycle_controller_shared(original, self.settings.clone())
                    {
                        Ok(cycle) => {
                            self.cycle = Some(Box::new(cycle));
                            Ok(MailboxPollProgress::Cycle)
                        }
                        Err(rejected) => {
                            let (error, original) = *rejected;
                            self.rejected_original = Some(original);
                            Err(error)
                        }
                    }
                }
            };
            self.result = Some(result.map_err(Arc::new));
        }
        self.result()
            .expect("first native poll or retained refusal")
    }
}

impl Node {
    /// Retain actual Node and physical settings; construction starts no work.
    /// The first poll checks the same source before the native durable Claim;
    /// a source change during receive cannot authorize preparation/paid work.
    pub fn mailbox_poll_controller(
        &self,
        settings: HeldMailboxWorkerConfig,
    ) -> MailboxPollController {
        self.mailbox_poll_controller_shared(Arc::new(settings))
    }

    pub(super) fn mailbox_poll_controller_shared(
        &self,
        settings: Arc<HeldMailboxWorkerConfig>,
    ) -> MailboxPollController {
        let (node, source) = (self.clone(), settings.clone());
        let pending = Box::pin(async move {
            source.check_source().map_err(MailboxHostError::Source)?;
            node.poll_mailbox_delivery(source.config().policy())
                .await
                .map_err(|error| MailboxHostError::Claim(Box::new(error)))
        });
        MailboxPollController {
            node: self.clone(),
            settings,
            pending: Some(pending),
            result: None,
            cycle: None,
            delivery: None,
            metadata: None,
            recovery: None,
            rejected_original: None,
        }
    }
}
