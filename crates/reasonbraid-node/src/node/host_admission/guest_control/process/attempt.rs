//! Original call controller returned before any async reservation or launch.
use super::*;

/// Read-only stage data, not a pending call, provider grant or cleanup proof.
/// Reserving after an abandoned future is uncertain and cannot be retried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GuestSourceCallPhase {
    NotStarted,
    Reserving,
    InputReady,
    ReservationFailed,
}

/// Exact original owners retained by this controller and transferable for
/// explicit recovery. Constructing phase data cannot create a controller.
#[derive(Debug)]
#[non_exhaustive]
pub enum GuestSourceCallCustody<'turn> {
    NotStarted(&'turn HostGuestWorker),
    Reserving(&'turn HostGuestWorker),
    Input(Box<GuestProducerInput<'turn>>),
    ReservationFailed(Box<GuestProducerReserveError<'turn>>),
}

/// Retain the original worker and reservation state outside an awaited future.
/// No Clone/serde or constructor from a phase, snapshot, FD or command exists.
#[must_use = "retain original source attempt through interruption and cleanup"]
pub struct GuestSourceCall<'turn> {
    worker: &'turn HostGuestWorker,
    custody: GuestSourceCallCustody<'turn>,
}
impl std::fmt::Debug for GuestSourceCall<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSourceCall { private original attempt custody }")
    }
}
impl<'turn> GuestSourceCall<'turn> {
    pub fn phase(&self) -> GuestSourceCallPhase {
        match &self.custody {
            GuestSourceCallCustody::NotStarted(_) => GuestSourceCallPhase::NotStarted,
            GuestSourceCallCustody::Reserving(_) => GuestSourceCallPhase::Reserving,
            GuestSourceCallCustody::Input(_) => GuestSourceCallPhase::InputReady,
            GuestSourceCallCustody::ReservationFailed(_) => GuestSourceCallPhase::ReservationFailed,
        }
    }

    pub fn custody(&self) -> &GuestSourceCallCustody<'turn> {
        &self.custody
    }

    /// Actual retained failure, including any original pending/endpoint owner.
    /// A journal error proves neither no hold committed nor permission to retry.
    pub fn reservation_error(&self) -> Option<&GuestProducerReserveError<'turn>> {
        match &self.custody {
            GuestSourceCallCustody::ReservationFailed(error) => Some(error),
            _ => None,
        }
    }

    /// Attempt the original no-selector factory once. The controller becomes
    /// Reserving before await; dropping that future leaves this state/worker
    /// retained. Repeated calls only report the existing phase, never retry.
    /// Success retains the actual input; failure retains its actual error owner.
    pub async fn reserve(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::NotStarted(_)) {
            return self.phase();
        }
        let worker: &'turn HostGuestWorker = self.worker;
        self.custody = GuestSourceCallCustody::Reserving(worker);
        self.custody = match worker.reserve_producer_input().await {
            Ok(input) => GuestSourceCallCustody::Input(Box::new(input)),
            Err(error) => GuestSourceCallCustody::ReservationFailed(Box::new(error)),
        };
        self.phase()
    }

    /// Transfer exact original custody, not a reconstructed capability. Pending
    /// or failed reservation observations grant no refund/retry/redelivery.
    pub fn into_custody(self) -> GuestSourceCallCustody<'turn> {
        self.custody
    }
}

impl HostGuestWorker {
    /// Create an inert original controller before async work. It reserves no
    /// hold, reads no call/profile and starts no child or execution attempt.
    /// Actual original readiness/call/source/admission checks happen in reserve.
    pub fn prepare_source_call(&self) -> GuestSourceCall<'_> {
        GuestSourceCall {
            worker: self,
            custody: GuestSourceCallCustody::NotStarted(self),
        }
    }
}
