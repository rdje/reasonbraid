//! Original system slot, Node call custody and sole producer endpoint.
use super::*;
use crate::{DispatchedHostCall, HostCallFact, HostCallHold, PendingHostCall};

mod custody;
use custody::SystemCallCustody;

mod reserve;
pub use reserve::GuestSystemProducerReserveError;
mod prepared;
pub use prepared::{
    GuestSystemSourceCompletion, GuestSystemSourceProcessError, GuestSystemSourceReady,
    GuestSystemSourceWorker, PreparedGuestSystemSource, StoppedGuestSystemSource,
};

struct SystemProducerAttempt<'worker> {
    worker: &'worker HostGuestWorker,
    state: &'worker GuestCallState,
    armed: bool,
}
impl Drop for SystemProducerAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}

/// The original system Call's pending hold and endpoint borrow its actual worker.
/// No caller labels, pending-turn replacement, raw descriptor or fixture input
/// conversion can construct this owner. It starts no source or provider work.
#[must_use = "retain original system input through its actual consumer or refusal"]
pub struct GuestSystemProducerInput<'worker> {
    worker: &'worker HostGuestWorker,
    custody: SystemCallCustody<'worker>,
    state: &'worker GuestCallState,
    offer: &'worker GuestSystemCallOffer,
    endpoint: Option<GuestSourceProducer>,
    preparation_attempted: bool,
}
impl std::fmt::Debug for GuestSystemProducerInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemProducerInput { private original system custody }")
    }
}
impl<'worker> GuestSystemProducerInput<'worker> {
    pub(super) fn original_state(&self) -> &'worker GuestCallState {
        self.state
    }
    pub fn hold(&self) -> &HostCallHold {
        self.custody.hold()
    }
    /// Original committed marker DATA; absence cannot resolve a canceled write.
    pub fn dispatch_fact(&self) -> Option<&HostCallFact> {
        self.custody.fact()
    }

    /// Original retained proposal DATA, independent of current live permission.
    pub fn offer(&self) -> &GuestSystemCallOffer {
        self.offer
    }

    // Original late metadata custody only. No live time, context or admission
    // predicate is relaxed for preparation, launch, marker or provider grant.
    fn check_custody(&self) -> io::Result<()> {
        self.worker.require_system_call_state(self.state)?;
        let policy = self.worker.mode.system_policy().ok_or_else(refused)?;
        if !std::ptr::eq(self.custody.turn(), self.worker.turn())
            || !self
                .state
                .system_offer
                .get()
                .is_some_and(|offer| std::ptr::eq(offer, self.offer))
            || self.worker.ready.get().is_none()
            || !self.worker.execution_grant_published()
            || self.worker.child.is_none()
            || self.worker.wait_lost
            || self.hold().scope_id != self.offer.scope_id()
            || self.hold().maximum != policy.maximum()
        {
            return Err(refused());
        }
        if let Some(endpoint) = &self.endpoint {
            endpoint.check()?;
        }
        self.worker.check_source_custody()
    }

    fn check_binding(&self) -> io::Result<()> {
        if !std::ptr::eq(self.custody.turn(), self.worker.turn()) {
            return Err(refused());
        }
        let offer = self.worker.system_producer_call(self.state)?;
        let policy = self.worker.mode.system_policy().ok_or_else(refused)?;
        if !std::ptr::eq(offer, self.offer)
            || self.hold().scope_id != offer.scope_id()
            || self.hold().maximum != policy.maximum()
        {
            return Err(refused());
        }
        Ok(())
    }

    /// Inspect original source/Call/cut/endpoint custody only. Fresh Node
    /// Dispatch and actual protected producer binding remain independent gates.
    pub fn check(&self) -> io::Result<()> {
        self.check_binding()?;
        self.endpoint.as_ref().ok_or_else(refused)?.check()?;
        self.worker.check_call_sources()
    }

    fn attach(&mut self) -> io::Result<()> {
        self.check_binding()?;
        self.endpoint = Some(self.worker.take_system_producer(self.state)?);
        self.check()
    }

    /// Recover only an actual pending call, closing its moved endpoint. An
    /// uncertain/dispatched marker returns the entire input without recreating
    /// Pending. No retry, refund or cleanup fact follows from either result.
    pub fn into_pending(self) -> Result<PendingHostCall<'worker>, Box<Self>> {
        if !matches!(&self.custody, SystemCallCustody::Pending(_)) {
            return Err(Box::new(self));
        }
        let Self {
            custody, endpoint, ..
        } = self;
        drop(endpoint);
        let SystemCallCustody::Pending(pending) = custody else {
            unreachable!("actual pending checked without await")
        };
        Ok(pending)
    }

    /// Transfer only the actual committed marker owner after source cleanup.
    /// Pending/uncertain states retain this input and create no replacement.
    pub fn into_dispatched(self) -> Result<DispatchedHostCall<'worker>, Box<Self>> {
        if !matches!(&self.custody, SystemCallCustody::Dispatched(_)) {
            return Err(Box::new(self));
        }
        let Self {
            custody, endpoint, ..
        } = self;
        drop(endpoint);
        let SystemCallCustody::Dispatched(dispatched) = custody else {
            unreachable!("actual dispatched checked without await")
        };
        Ok(*dispatched)
    }
}

/// A known pending hold, original slot and any moved endpoint survive refusal.
#[derive(Debug)]
pub struct GuestSystemProducerInputError<'worker> {
    error: io::Error,
    owner: Box<GuestSystemProducerInput<'worker>>,
}
impl<'worker> GuestSystemProducerInputError<'worker> {
    pub fn into_parts(self) -> (io::Error, GuestSystemProducerInput<'worker>) {
        (self.error, *self.owner)
    }
}
impl std::fmt::Display for GuestSystemProducerInputError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "original system input refused: {}", self.error)
    }
}
impl std::error::Error for GuestSystemProducerInputError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl HostGuestWorker {
    fn claim_system_producer_attempt(&self) -> io::Result<SystemProducerAttempt<'_>> {
        let state = self.current_system_call_state()?;
        if state.producer_attempted.swap(true, Ordering::SeqCst) {
            return Err(refused());
        }
        Ok(SystemProducerAttempt {
            worker: self,
            state,
            armed: true,
        })
    }

    fn system_producer_call<'worker>(
        &'worker self,
        state: &'worker GuestCallState,
    ) -> io::Result<&'worker GuestSystemCallOffer> {
        self.require_system_call_state(state)?;
        if self.ready.get().is_none()
            || !self.execution_grant_published()
            || self.child.is_none()
            || self.wait_lost
            || self.observation_attempted.load(Ordering::SeqCst)
        {
            return Err(refused());
        }
        self.check_call_sources()?;
        state.system_offer.get().ok_or_else(refused)
    }

    fn take_system_producer(&self, state: &GuestCallState) -> io::Result<GuestSourceProducer> {
        self.require_system_call_state(state)?;
        match self.controller.as_ref() {
            Some(ControlChannel::Serial(control)) => control.take_producer(state.sequence),
            _ => Err(refused()),
        }
    }
}
