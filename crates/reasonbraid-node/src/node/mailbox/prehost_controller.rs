//! Retain actual preparation owners; setup starts no guest or source producer.
use super::{host::Retained, Node, RetainedMailboxOriginal};
use crate::{
    ClosedMailboxOriginal, HeldMailboxWorkerConfig, MailboxHostAttachment,
    MailboxHostCycleController, MailboxHostError, MailboxRecorded, MailboxReportDeliveryProgress,
    MailboxSavedReport,
};
mod refusal_cycle;
mod refusal_delivery;
use reasonbraid_core::{MailboxCommandId, RequestId};
use std::{
    future::Future,
    pin::Pin,
    sync::{atomic::Ordering, Arc},
};

/// Scheduling DATA, never a producer grant or known-unused proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxCyclePhase {
    Preparing,
    Hosted,
    Refused,
    /// First local report and actual closure/root cleanup, not delivery or retirement.
    Reported,
}

/// Refusal retains both actual rejected inputs for the caller to recover.
pub struct MailboxCycleBuildError {
    error: MailboxHostError,
    original: RetainedMailboxOriginal,
    settings: Box<HeldMailboxWorkerConfig>,
}
impl MailboxCycleBuildError {
    pub fn error(&self) -> &MailboxHostError {
        &self.error
    }
    pub fn into_parts(
        self,
    ) -> (
        MailboxHostError,
        RetainedMailboxOriginal,
        HeldMailboxWorkerConfig,
    ) {
        (self.error, self.original, *self.settings)
    }
}
impl std::fmt::Display for MailboxCycleBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("mailbox cycle construction refused; actual inputs retained")
    }
}
impl std::fmt::Debug for MailboxCycleBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxCycleBuildError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

enum Prepared {
    Hosted(Box<MailboxHostCycleController>),
    Refused {
        error: MailboxHostError,
        host: Option<MailboxHostAttachment>,
    },
}
type Preparation = Pin<Box<dyn Future<Output = Prepared> + Send>>;
enum RefusalOwner {
    Closed(Arc<ClosedMailboxOriginal>),
    Host(Arc<MailboxHostAttachment>),
}
struct Refusal {
    owner: Option<RefusalOwner>,
    saved: MailboxSavedReport,
}
type RefusalFuture = Pin<Box<dyn Future<Output = Result<Refusal, MailboxHostError>> + Send>>;

/// Actual retained setup, not a journal/ID/phase reconstruction. Keep this owner
/// through hosted handoff or separately guarded refusal closure. No Clone/serde.
#[must_use = "retain actual preparation and refusal owners through their lifecycle"]
pub struct MailboxCycleController {
    node: Node,
    _settings: Arc<HeldMailboxWorkerConfig>,
    original: Option<Arc<RetainedMailboxOriginal>>,
    request: RequestId,
    command: MailboxCommandId,
    preparation: Option<Preparation>,
    hosted: Option<Box<MailboxHostCycleController>>,
    failure: Option<Arc<MailboxHostError>>,
    refused_host: Option<MailboxHostAttachment>,
    refusal_pending: Option<RefusalFuture>,
    refusal: Option<Refusal>,
    refusal_joined: bool,
    last_error: Option<Arc<MailboxHostError>>,
    delivery: Option<Retained<MailboxReportDeliveryProgress>>,
    retirement: Option<Retained<MailboxRecorded>>,
}
impl std::fmt::Debug for MailboxCycleController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxCycleController { retained actual setup; no phase-derived permission }")
    }
}

fn source(settings: &HeldMailboxWorkerConfig) -> Result<(), MailboxHostError> {
    settings.check_source().map_err(MailboxHostError::Source)
}
fn refused(error: MailboxHostError, host: Option<MailboxHostAttachment>) -> Prepared {
    Prepared::Refused { error, host }
}
async fn prepare_actual(
    node: Node,
    original: Arc<RetainedMailboxOriginal>,
    settings: Arc<HeldMailboxWorkerConfig>,
) -> Prepared {
    if let Err(error) = source(&settings) {
        return refused(error, None);
    }
    let prepared = match node
        .prepare_mailbox_original(&original, settings.config().policy())
        .await
    {
        Ok(prepared) => prepared,
        Err(error) => return refused(MailboxHostError::Preparation(Box::new(error)), None),
    };
    if let Err(error) = source(&settings) {
        return refused(error, None);
    }
    let host = match node
        .attach_mailbox_host(prepared, settings.config().policy())
        .await
    {
        Ok(host) => host,
        Err(error) => {
            let (error, _prepared) = error.into_parts();
            // The outer owner and this future retain the same actual Original.
            return refused(error, None);
        }
    };
    if let Err(error) = source(&settings) {
        return refused(error, Some(host));
    }
    let intent = match host.record_local_start_intent().await {
        Ok(intent) => intent,
        Err(error) => return refused(error, Some(host)),
    };
    match node.mailbox_host_cycle_controller_shared(intent, settings) {
        Ok(hosted) => Prepared::Hosted(Box::new(hosted)),
        Err(error) => refused(error, Some(host)),
    }
}

impl MailboxCycleController {
    pub fn request_id(&self) -> RequestId {
        self.request
    }
    pub fn command_id(&self) -> MailboxCommandId {
        self.command
    }
    pub fn phase(&self) -> MailboxCyclePhase {
        if self.refusal_joined {
            MailboxCyclePhase::Reported
        } else if self.hosted.is_some() {
            MailboxCyclePhase::Hosted
        } else if self.preparation.is_some() {
            MailboxCyclePhase::Preparing
        } else {
            MailboxCyclePhase::Refused
        }
    }
    pub fn setup_failure(&self) -> Option<&MailboxHostError> {
        self.failure.as_deref()
    }
    pub fn hosted(&self) -> Option<&MailboxHostCycleController> {
        self.hosted.as_deref()
    }
    pub fn hosted_mut(&mut self) -> Option<&mut MailboxHostCycleController> {
        self.hosted.as_deref_mut()
    }

    /// Observe the same actual prepare/attach/local-intent future. Canceling this
    /// borrowed observation retains it. A first refusal is stable, with actual
    /// inputs still held for guarded closure; preparation is never replayed.
    /// Successful handoff starts no guest/read/source operation by itself.
    pub async fn prepare(&mut self) -> Result<&mut MailboxHostCycleController, &MailboxHostError> {
        if let Some(preparation) = self.preparation.as_mut() {
            let result = preparation.as_mut().await;
            self.preparation = None;
            match result {
                Prepared::Hosted(hosted) => {
                    self.hosted = Some(hosted);
                    // No setup alias may keep the Original alive after actual
                    // hosted retirement. The real host keeps its own custody.
                    self.original = None;
                }
                Prepared::Refused { error, host } => {
                    self.failure = Some(Arc::new(error));
                    self.refused_host = host;
                }
            }
        }
        match self.hosted.as_deref_mut() {
            Some(hosted) => Ok(hosted),
            None => Err(self
                .failure
                .as_deref()
                .expect("first setup refusal or explicit stop")),
        }
    }

    /// Stop only unfinished setup, releasing its pending SQL/operation guards.
    /// Actual original/hold/attached host remain on the retained Node. True is
    /// scheduling DATA, never proof that dispatch was absent or credit is due.
    /// A completed hosted handoff or first refusal remains unchanged.
    pub fn stop_preparation(&mut self) -> bool {
        let Some(preparation) = self.preparation.take() else {
            return false;
        };
        drop(preparation);
        self.failure = Some(Arc::new(MailboxHostError::Closing));
        true
    }
}

impl Node {
    /// Claim one driver on this Node's actual current registered Original before
    /// any wait. Rejected inputs are returned intact. The claim is not current
    /// admission, physical producer custody or unused/completion proof, and never
    /// resets to authorize another producer. Journal/reopen DATA cannot mint it.
    pub fn mailbox_cycle_controller(
        &self,
        original: RetainedMailboxOriginal,
        settings: HeldMailboxWorkerConfig,
    ) -> Result<MailboxCycleController, MailboxCycleBuildError> {
        let check = if !original.is_retained_by(self) {
            Err(MailboxHostError::ForeignOriginal)
        } else {
            source(&settings).and_then(|()| self.claim_cycle_driver(&original))
        };
        if let Err(error) = check {
            return Err(MailboxCycleBuildError {
                error,
                original,
                settings: Box::new(settings),
            });
        }
        Ok(self.new_mailbox_cycle(original, Arc::new(settings), None))
    }

    fn claim_cycle_driver(
        &self,
        original: &RetainedMailboxOriginal,
    ) -> Result<(), MailboxHostError> {
        if !original.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let entries = self
            .mailbox
            .entries
            .lock()
            .map_err(|_| MailboxHostError::History)?;
        if !entries
            .commands
            .get(&original.command_id())
            .is_some_and(|actual| Arc::ptr_eq(actual, &original.original))
        {
            return Err(MailboxHostError::History);
        }
        original
            .original
            .cycle_controller_claimed
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| MailboxHostError::CycleControllerClaimed)?;
        Ok(())
    }

    // The poll owner already retains this physical settings source. A source
    // change after receive must retain an actual refused cycle for closure,
    // never grant preparation from stale settings or discard the Original.
    pub(super) fn mailbox_cycle_controller_shared(
        &self,
        original: RetainedMailboxOriginal,
        settings: Arc<HeldMailboxWorkerConfig>,
    ) -> Result<MailboxCycleController, Box<(MailboxHostError, RetainedMailboxOriginal)>> {
        if !original.is_retained_by(self) {
            return Err(Box::new((MailboxHostError::ForeignOriginal, original)));
        }
        let failure = source(&settings).err();
        if let Err(error) = self.claim_cycle_driver(&original) {
            return Err(Box::new((error, original)));
        }
        Ok(self.new_mailbox_cycle(original, settings, failure))
    }

    fn new_mailbox_cycle(
        &self,
        original: RetainedMailboxOriginal,
        settings: Arc<HeldMailboxWorkerConfig>,
        failure: Option<MailboxHostError>,
    ) -> MailboxCycleController {
        let request = original.request_id();
        let command = original.command_id();
        let original = Arc::new(original);
        let preparation = if failure.is_none() {
            Some(Box::pin(prepare_actual(
                self.clone(),
                original.clone(),
                settings.clone(),
            )) as Preparation)
        } else {
            None
        };
        MailboxCycleController {
            node: self.clone(),
            _settings: settings,
            original: Some(original),
            request,
            command,
            preparation,
            hosted: None,
            failure: failure.map(Arc::new),
            refused_host: None,
            refusal_pending: None,
            refusal: None,
            refusal_joined: false,
            last_error: None,
            delivery: None,
            retirement: None,
        }
    }
}
