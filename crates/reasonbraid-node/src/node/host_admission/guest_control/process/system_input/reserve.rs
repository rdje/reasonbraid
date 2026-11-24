//! Fresh actual Node reservation while retaining the same original system slot.
use super::*;
use crate::HostBudgetError;

/// Journal errors can have uncertain committed holds. BeforeReserve and
/// Reservation retain original worker/root borrowing; AfterReserve retains the
/// known pending hold and any moved endpoint. None authorizes retry or refund.
pub enum GuestSystemProducerReserveError<'worker> {
    BeforeReserve(io::Error, &'worker HostGuestWorker),
    Reservation(HostBudgetError, &'worker HostGuestWorker),
    AfterReserve(GuestSystemProducerInputError<'worker>),
}
impl GuestSystemProducerReserveError<'_> {
    pub fn worker(&self) -> &HostGuestWorker {
        match self {
            Self::BeforeReserve(_, worker) | Self::Reservation(_, worker) => worker,
            Self::AfterReserve(error) => error.owner.worker,
        }
    }
}
impl std::fmt::Debug for GuestSystemProducerReserveError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemProducerReserveError { private original system custody }")
    }
}
impl std::fmt::Display for GuestSystemProducerReserveError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BeforeReserve(error, _) => write!(f, "system reservation refused: {error}"),
            Self::Reservation(error, _) => write!(f, "original Node reservation failed: {error}"),
            Self::AfterReserve(error) => std::fmt::Display::fmt(error, f),
        }
    }
}
impl std::error::Error for GuestSystemProducerReserveError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BeforeReserve(error, _) => Some(error),
            Self::Reservation(error, _) => Some(error),
            Self::AfterReserve(error) => Some(&error.error),
        }
    }
}

impl HostGuestWorker {
    /// Reserve the actual system policy maximum from this original Task/Node
    /// and transfer this same Call slot's sole endpoint once. Accepts no caller
    /// pending call, maximum, labels, FD/command or renewed deadline. Original
    /// Task admission is fresh before and after the journal reservation; original
    /// source/cut/slot checks surround all waits and endpoint transfer. This is
    /// no source launch, credential, Dispatch, usage or root-settlement permit.
    pub async fn reserve_system_producer_input(
        &self,
    ) -> Result<GuestSystemProducerInput<'_>, GuestSystemProducerReserveError<'_>> {
        let mut attempt = self.claim_system_producer_attempt().map_err(|error| {
            self.close_channel();
            GuestSystemProducerReserveError::BeforeReserve(error, self)
        })?;
        let offer = self
            .system_producer_call(attempt.state)
            .map_err(|error| GuestSystemProducerReserveError::BeforeReserve(error, self))?;
        self.check_task_source_start()
            .await
            .map_err(|error| GuestSystemProducerReserveError::BeforeReserve(error, self))?;
        let maximum = self
            .mode
            .system_policy()
            .ok_or_else(|| GuestSystemProducerReserveError::BeforeReserve(refused(), self))?
            .maximum();
        let pending = self
            .prepared()
            .control
            .guard_context_budget_wait(self.turn().reserve_call(maximum))
            .await
            .map_err(|error| GuestSystemProducerReserveError::Reservation(error, self))?;
        let mut owner = GuestSystemProducerInput {
            worker: self,
            custody: SystemCallCustody::Pending(pending),
            state: attempt.state,
            offer,
            endpoint: None,
            preparation_attempted: false,
        };
        let result = async {
            self.check_task_source_start().await?;
            owner.attach()
        }
        .await;
        match result {
            Ok(()) => {
                attempt.armed = false;
                Ok(owner)
            }
            Err(error) => {
                self.close_channel();
                Err(GuestSystemProducerReserveError::AfterReserve(
                    GuestSystemProducerInputError {
                        error,
                        owner: Box::new(owner),
                    },
                ))
            }
        }
    }
}
