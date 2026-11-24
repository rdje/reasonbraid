//! Original system slot, Node pending hold and sole producer endpoint, no Dispatch.
use super::*;
use crate::{HostCallHold, PendingHostCall};

mod reserve;
pub use reserve::GuestSystemProducerReserveError;
mod prepared;
pub use prepared::{
    GuestSystemSourceProcessError, GuestSystemSourceReady, GuestSystemSourceWorker,
    PreparedGuestSystemSource, StoppedGuestSystemSource,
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
    pending: PendingHostCall<'worker>,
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
    pub fn hold(&self) -> &HostCallHold {
        self.pending.hold()
    }

    /// Original retained proposal DATA, independent of current live permission.
    pub fn offer(&self) -> &GuestSystemCallOffer {
        self.offer
    }

    fn check_binding(&self) -> io::Result<()> {
        if !std::ptr::eq(self.pending.turn(), self.worker.turn()) {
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

    /// Abandon this unlaunched input, closing its moved endpoint and returning
    /// the exact pending hold. This grants no retry, refund or cleanup fact.
    pub fn into_pending(self) -> PendingHostCall<'worker> {
        let Self {
            pending, endpoint, ..
        } = self;
        drop(endpoint);
        pending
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
