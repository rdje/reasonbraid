//! Original producer endpoint and exact pending-call custody, no dispatch.
use super::*;
use crate::{HostCallHold, PendingHostCall};
use rustix::io::{fcntl_getfd, FdFlags};

/// Actual original endpoint/worker loan and pending call retained together.
/// No Clone, serde, caller descriptor/command or standalone label constructor.
/// This starts no producer and creates no Dispatch/usage/cleanup permission.
#[must_use = "retain original producer input and pending call through its consumer"]
pub struct GuestProducerInput<'turn> {
    worker: &'turn HostGuestWorker,
    pending: PendingHostCall<'turn>,
    endpoint: Option<UnixStream>,
    offer: Option<&'turn GuestCallOffer>,
}
impl std::fmt::Debug for GuestProducerInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestProducerInput { private original call and endpoint }")
    }
}
impl<'turn> GuestProducerInput<'turn> {
    pub fn hold(&self) -> &HostCallHold {
        self.pending.hold()
    }
    /// Retained original labels only; absence/presence grants no live work.
    pub fn offer(&self) -> Option<&GuestCallOffer> {
        self.offer
    }

    fn check_binding(&self) -> io::Result<&'turn GuestCallOffer> {
        let worker = self.worker;
        if !std::ptr::eq(self.pending.turn(), worker.turn())
            || !matches!(&worker.mode, GuestLaunch::SourceBroker { .. })
            || worker.ready.get().is_none()
            || worker.child.is_none()
            || worker.wait_lost
        {
            return Err(refused());
        }
        worker.check_call_sources()?;
        let policy = worker.mode.broker_policy().ok_or_else(refused)?;
        let offer = worker.call.get().ok_or_else(refused)?;
        if self.hold().scope_id != offer.scope_id() || self.hold().maximum != policy.maximum() {
            return Err(refused());
        }
        Ok(offer)
    }

    /// Original source/call/time inspection only; actual fixed producer binding
    /// and fresh Node Dispatch are still required before provider transport.
    pub fn check(&self) -> io::Result<()> {
        let offer = self.check_binding()?;
        if !self.offer.is_some_and(|stored| std::ptr::eq(stored, offer)) {
            return Err(refused());
        }
        let endpoint = self.endpoint.as_ref().ok_or_else(refused)?;
        if !fcntl_getfd(endpoint)?.contains(FdFlags::CLOEXEC) {
            return Err(refused());
        }
        self.worker.check_call_sources()
    }

    /// Abandon this unlaunched input, closing any moved endpoint and returning
    /// the exact pending call. This grants no retry/refund or cleanup fact.
    pub fn into_pending(self) -> PendingHostCall<'turn> {
        let Self {
            pending, endpoint, ..
        } = self;
        drop(endpoint);
        pending
    }

    fn attach(&mut self) -> io::Result<()> {
        if self.worker.producer_attempted.swap(true, Ordering::SeqCst) {
            return Err(refused());
        }
        self.offer = Some(self.check_binding()?);
        self.endpoint = Some(
            self.worker
                .source_bridge
                .as_ref()
                .ok_or_else(refused)?
                .take_producer()?,
        );
        self.check()
    }
}

/// Every refusal retains actual pending/endpoint custody, never a retry permit.
#[derive(Debug)]
pub struct GuestProducerInputError<'turn> {
    error: io::Error,
    owner: Box<GuestProducerInput<'turn>>,
}
impl<'turn> GuestProducerInputError<'turn> {
    pub fn into_parts(self) -> (io::Error, GuestProducerInput<'turn>) {
        (self.error, *self.owner)
    }
}
impl std::fmt::Display for GuestProducerInputError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "original producer input refused: {}", self.error)
    }
}
impl std::error::Error for GuestProducerInputError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl HostGuestWorker {
    /// Transfer the original producer endpoint once while keeping this worker
    /// and exact pending turn borrowed. No caller FD, command or labels enter.
    /// A foreign actual turn, missing original ready/call or policy-max mismatch
    /// refuses and cancels control while retaining every supplied owner.
    pub fn prepare_producer_input<'turn>(
        &'turn self,
        pending: PendingHostCall<'turn>,
    ) -> Result<GuestProducerInput<'turn>, GuestProducerInputError<'turn>> {
        let mut owner = GuestProducerInput {
            worker: self,
            pending,
            endpoint: None,
            offer: None,
        };
        match owner.attach() {
            Ok(()) => Ok(owner),
            Err(error) => {
                self.close_channel();
                Err(GuestProducerInputError {
                    error,
                    owner: Box::new(owner),
                })
            }
        }
    }
}
