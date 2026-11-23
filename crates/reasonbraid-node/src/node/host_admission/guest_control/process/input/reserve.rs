//! One fresh original Node hold, without caller maxima, labels or descriptors.
use super::*;
use crate::HostBudgetError;

/// Refusal retains original worker/root borrowing. AfterReserve holds any actual
/// pending/endpoint owner. A journal error proves neither no committed hold nor
/// safe retry; the root charge stays conservative and the attempt is never reset.
pub enum GuestProducerReserveError<'turn> {
    BeforeReserve(io::Error, &'turn HostGuestWorker),
    Reservation(HostBudgetError, &'turn HostGuestWorker),
    AfterReserve(GuestProducerInputError<'turn>),
}
impl GuestProducerReserveError<'_> {
    /// Original worker view only, not retry/cleanup permission.
    pub fn worker(&self) -> &HostGuestWorker {
        match self {
            Self::BeforeReserve(_, worker) | Self::Reservation(_, worker) => worker,
            Self::AfterReserve(error) => error.owner.worker,
        }
    }
}
impl std::fmt::Debug for GuestProducerReserveError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestProducerReserveError { private original reservation custody }")
    }
}
impl std::fmt::Display for GuestProducerReserveError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BeforeReserve(error, _) => {
                write!(f, "original producer reservation refused: {error}")
            }
            Self::Reservation(error, _) => write!(f, "original Node reservation failed: {error}"),
            Self::AfterReserve(error) => std::fmt::Display::fmt(error, f),
        }
    }
}
impl std::error::Error for GuestProducerReserveError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::BeforeReserve(error, _) => Some(error),
            Self::Reservation(error, _) => Some(error),
            Self::AfterReserve(error) => Some(&error.error),
        }
    }
}

impl HostGuestWorker {
    /// Reserve the configured maximum from this worker's actual original Node,
    /// scope and received call, then retain its pending/endpoint owner. Claims
    /// before await; accepts no maximum, labels, FD/command or refreshed cut.
    /// This grants no provider work; source binding and fresh Dispatch remain
    /// mandatory. Cancellation closes control and never refunds the root.
    pub async fn reserve_producer_input(
        &self,
    ) -> Result<GuestProducerInput<'_>, GuestProducerReserveError<'_>> {
        let attempt = self.claim_producer_attempt().map_err(|error| {
            self.close_channel();
            GuestProducerReserveError::BeforeReserve(error, self)
        })?;
        self.producer_call(attempt.state)
            .map_err(|error| GuestProducerReserveError::BeforeReserve(error, self))?;
        let maximum = self
            .mode
            .broker_policy()
            .ok_or_else(|| GuestProducerReserveError::BeforeReserve(refused(), self))?
            .maximum();
        // Reuse actual Node/journal schedulability/canonical original scope,
        // binding/window/epoch/closure and durable call-maximum checks.
        let pending = self
            .prepared()
            .control
            .guard_context_budget_wait(self.turn().reserve_call(maximum))
            .await
            .map_err(|error| GuestProducerReserveError::Reservation(error, self))?;
        // The actual claim crosses await: attach never claims a second time and
        // rechecks original source/call/cut after the journal boundary.
        GuestProducerInput::new(self, pending)
            .with_attempt(attempt)
            .map_err(GuestProducerReserveError::AfterReserve)
    }
}
