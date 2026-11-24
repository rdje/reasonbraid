//! Original producer endpoint and exact pending-call custody, no dispatch.
use super::*;
use crate::{HostCallHold, PendingHostCall};

mod reserve;
pub use reserve::GuestProducerReserveError;
mod prepared;
pub(in crate::node::host_admission) use prepared::SourceFixtureBinding;
pub use prepared::{GuestSourceLaunchError, PreparedGuestSourceFixture};

// An actual once claim. Abandoning an async reservation cancels original
// control while keeping root custody; its flag is never a spending permit.
struct ProducerAttempt<'turn> {
    worker: &'turn HostGuestWorker,
    state: &'turn GuestCallState,
    armed: bool,
}

impl HostGuestWorker {
    // Actual original task/Node only. No caller evidence, cached permit, new
    // hold or refreshed lifetime can authorize source/credential preparation.
    pub(super) async fn check_task_source_start(&self) -> io::Result<()> {
        self.check_call_sources()?;
        self.check_call_time()?;
        let turn = self.turn();
        let original = turn.task_command.as_deref().ok_or_else(refused)?;
        self.prepared()
            .control
            .guard_context_wait(async {
                let state = turn.node.state.read().await;
                if *state != crate::node::host_admission::NodeState::Schedulable {
                    return Err(refused());
                }
                turn.node
                    .journal
                    .check_admitted_host_startup(&turn.scope, Some(original))
                    .await
                    .map_err(io::Error::other)?;
                Ok(())
            })
            .await?;
        self.check_call_sources()?;
        self.check_call_time().map(|_| ())
    }
}
impl Drop for ProducerAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}

/// Actual original endpoint/worker loan and pending call retained together.
/// No Clone, serde, caller descriptor/command or standalone label constructor.
/// This starts no producer and creates no Dispatch/usage/cleanup permission.
#[must_use = "retain original producer input and pending call through its consumer"]
pub struct GuestProducerInput<'turn> {
    worker: &'turn HostGuestWorker,
    pending: PendingHostCall<'turn>,
    endpoint: Option<GuestSourceProducer>,
    state: Option<&'turn GuestCallState>,
    offer: Option<&'turn GuestCallOffer>,
    fixture_attempted: bool,
}
impl std::fmt::Debug for GuestProducerInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestProducerInput { private original call and endpoint }")
    }
}
impl<'turn> GuestProducerInput<'turn> {
    fn new(worker: &'turn HostGuestWorker, pending: PendingHostCall<'turn>) -> Self {
        Self {
            worker,
            pending,
            endpoint: None,
            state: None,
            offer: None,
            fixture_attempted: false,
        }
    }

    pub fn hold(&self) -> &HostCallHold {
        self.pending.hold()
    }
    /// Retained original labels only; absence/presence grants no live work.
    pub fn offer(&self) -> Option<&GuestCallOffer> {
        self.offer
    }

    pub(super) fn original_state(&self) -> Option<&'turn GuestCallState> {
        self.state
    }

    fn check_binding(&self) -> io::Result<&'turn GuestCallOffer> {
        let worker = self.worker;
        if !std::ptr::eq(self.pending.turn(), worker.turn()) {
            return Err(refused());
        }
        let state = self.state.ok_or_else(refused)?;
        let offer = worker.producer_call(state)?;
        let policy = worker.mode.broker_policy().ok_or_else(refused)?;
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
        endpoint.check()?;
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

    fn attach(&mut self, mut attempt: ProducerAttempt<'turn>) -> io::Result<()> {
        if !std::ptr::eq(attempt.worker, self.worker) {
            return Err(refused());
        }
        self.state = Some(attempt.state);
        self.offer = Some(self.check_binding()?);
        self.endpoint = Some(self.worker.take_producer_for_state(attempt.state)?);
        self.check()?;
        attempt.armed = false;
        Ok(())
    }

    fn finish(self, result: io::Result<()>) -> Result<Self, GuestProducerInputError<'turn>> {
        match result {
            Ok(()) => Ok(self),
            Err(error) => {
                self.worker.close_channel();
                Err(GuestProducerInputError {
                    error,
                    owner: Box::new(self),
                })
            }
        }
    }

    fn with_attempt(
        mut self,
        attempt: ProducerAttempt<'turn>,
    ) -> Result<Self, GuestProducerInputError<'turn>> {
        let result = self.attach(attempt);
        self.finish(result)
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
    fn claim_producer_attempt(&self) -> io::Result<ProducerAttempt<'_>> {
        let state = self.current_call_state()?;
        if state.producer_attempted.swap(true, Ordering::SeqCst) {
            return Err(refused());
        }
        Ok(ProducerAttempt {
            worker: self,
            state,
            armed: true,
        })
    }

    fn producer_call<'turn>(
        &'turn self,
        state: &'turn GuestCallState,
    ) -> io::Result<&'turn GuestCallOffer> {
        self.require_call_state(state)?;
        if !matches!(
            &self.mode,
            GuestLaunch::SourceBroker { .. } | GuestLaunch::SerialBroker { .. }
        ) || self.ready.get().is_none()
            || !self.execution_grant_published()
            || self.child.is_none()
            || self.wait_lost
        {
            return Err(refused());
        }
        self.check_call_sources()?;
        state.offer.get().ok_or_else(refused)
    }

    fn take_producer_for_state(&self, state: &GuestCallState) -> io::Result<GuestSourceProducer> {
        self.require_call_state(state)?;
        match &self.mode {
            GuestLaunch::SourceBroker { .. } => self
                .source_bridge
                .as_ref()
                .ok_or_else(refused)?
                .take_producer(),
            GuestLaunch::SerialBroker { .. } => match self.controller.as_ref() {
                Some(ControlChannel::Serial(control)) => control.take_producer(state.sequence),
                _ => Err(refused()),
            },
            _ => Err(refused()),
        }
    }

    /// Transfer the original producer endpoint once while keeping this worker
    /// and exact pending turn borrowed. No caller FD, command or labels enter.
    /// A foreign actual turn, missing original ready/call or policy-max mismatch
    /// refuses and cancels control while retaining every supplied owner.
    pub fn prepare_producer_input<'turn>(
        &'turn self,
        pending: PendingHostCall<'turn>,
    ) -> Result<GuestProducerInput<'turn>, GuestProducerInputError<'turn>> {
        let owner = GuestProducerInput::new(self, pending);
        match self.claim_producer_attempt() {
            Ok(attempt) => owner.with_attempt(attempt),
            Err(error) => owner.finish(Err(error)),
        }
    }
}
