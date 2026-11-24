//! Original system call controller retained outside awaited operations.
use super::*;
mod completion;
mod consumed;
mod dispatch;
mod fact;
mod grant;
mod known;
pub(super) use known::KnownSystemSource;
mod launch;
mod preparation;
mod retirement;
mod serial_run;
pub use serial_run::{
    GuestSystemSerialSourceError, GuestSystemSerialSourceParts, GuestSystemSerialSourcePhase,
    GuestSystemSerialSourceRun,
};

/// Stage DATA only. A constructed/copied phase grants no original call or work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GuestSystemSourceCallPhase {
    NotStarted,
    Reserving,
    InputReady,
    ReservationFailed,
    Transitioning,
    Preparing,
    Prepared,
    PreparationFailed,
    Launching,
    Running,
    LaunchFailed,
    Ready,
    ReadinessFailed,
    Dispatching,
    Dispatched,
    DispatchFailed,
    Granting,
    Granted,
    GrantFailed,
    CompletionReceived,
    CompletionFailed,
    Stopped,
    FinishFailed,
    RecordingFact,
    FactRecorded,
    FactRecordFailed,
    PublishingSourceConsumed,
    SourceConsumed,
    SourceConsumptionFailed,
}

/// Actual original owners, transferable for explicit recovery. Phase/labels
/// cannot construct the controller or recreate a pending call after uncertainty.
#[derive(Debug)]
#[non_exhaustive]
pub enum GuestSystemSourceCallCustody<'worker> {
    NotStarted(&'worker HostGuestWorker),
    Reserving(&'worker HostGuestWorker),
    Input(Box<GuestSystemProducerInput<'worker>>),
    ReservationFailed(Box<GuestSystemProducerReserveError<'worker>>),
    Transitioning(&'worker HostGuestWorker),
    Preparing(Box<GuestSystemProducerInput<'worker>>),
    Prepared(Box<PreparedGuestSystemSource<'worker>>),
    PreparationFailed(Box<GuestSystemProducerInputError<'worker>>),
    Launching(Box<GuestSystemSourceWorker<'worker>>),
    Running(Box<GuestSystemSourceWorker<'worker>>),
    LaunchFailed {
        error: io::Error,
        owner: Box<GuestSystemSourceWorker<'worker>>,
    },
    Ready(Box<GuestSystemSourceWorker<'worker>>),
    ReadinessFailed {
        error: io::Error,
        owner: Box<GuestSystemSourceWorker<'worker>>,
    },
    Dispatching(Box<GuestSystemSourceWorker<'worker>>),
    Dispatched(Box<GuestSystemSourceWorker<'worker>>),
    DispatchFailed {
        error: io::Error,
        owner: Box<GuestSystemSourceWorker<'worker>>,
    },
    Granting(Box<GuestSystemSourceWorker<'worker>>),
    Granted(Box<GuestSystemSourceWorker<'worker>>),
    GrantFailed {
        error: io::Error,
        owner: Box<GuestSystemSourceWorker<'worker>>,
    },
    CompletionReceived(Box<GuestSystemSourceWorker<'worker>>),
    CompletionFailed {
        error: io::Error,
        owner: Box<GuestSystemSourceWorker<'worker>>,
    },
    Stopped {
        owner: Box<StoppedGuestSystemSource<'worker>>,
        prior: Option<io::Error>,
    },
    FinishFailed {
        error: Box<GuestSystemSourceProcessError<'worker>>,
        prior: Option<io::Error>,
    },
    RecordingFact {
        owner: Box<StoppedGuestSystemSource<'worker>>,
        prior: Option<io::Error>,
    },
    FactRecorded {
        owner: Box<StoppedGuestSystemSource<'worker>>,
        prior: Option<io::Error>,
    },
    FactRecordFailed {
        error: crate::HostBudgetError,
        owner: Box<StoppedGuestSystemSource<'worker>>,
        prior: Option<io::Error>,
    },
    SourceConsumptionFailed {
        error: io::Error,
        owner: Box<StoppedGuestSystemSource<'worker>>,
        prior: Option<io::Error>,
    },
}

/// Inert original worker loan before the first await; no Clone/serde, caller
/// phase/custody constructor, scope/maximum/descriptor or fixture conversion.
#[must_use = "retain original system controller through interruption or recovery"]
pub struct GuestSystemSourceCall<'worker> {
    worker: &'worker HostGuestWorker,
    custody: GuestSystemSourceCallCustody<'worker>,
    state: Option<&'worker GuestCallState>,
    consumption: SystemSourceConsumption,
}
enum SystemSourceConsumption {
    NotAttempted,
    Publishing,
    Published,
    Failed(io::Error),
}
impl std::fmt::Debug for GuestSystemSourceCall<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemSourceCall { private original system attempt }")
    }
}
impl<'worker> GuestSystemSourceCall<'worker> {
    pub fn phase(&self) -> GuestSystemSourceCallPhase {
        match &self.consumption {
            SystemSourceConsumption::Publishing => {
                return GuestSystemSourceCallPhase::PublishingSourceConsumed
            }
            SystemSourceConsumption::Published => {
                return GuestSystemSourceCallPhase::SourceConsumed
            }
            SystemSourceConsumption::Failed(_) => {
                return GuestSystemSourceCallPhase::SourceConsumptionFailed
            }
            SystemSourceConsumption::NotAttempted => (),
        }
        match &self.custody {
            GuestSystemSourceCallCustody::NotStarted(_) => GuestSystemSourceCallPhase::NotStarted,
            GuestSystemSourceCallCustody::Reserving(_) => GuestSystemSourceCallPhase::Reserving,
            GuestSystemSourceCallCustody::Input(_) => GuestSystemSourceCallPhase::InputReady,
            GuestSystemSourceCallCustody::ReservationFailed(_) => {
                GuestSystemSourceCallPhase::ReservationFailed
            }
            GuestSystemSourceCallCustody::Transitioning(_) => {
                GuestSystemSourceCallPhase::Transitioning
            }
            GuestSystemSourceCallCustody::Preparing(_) => GuestSystemSourceCallPhase::Preparing,
            GuestSystemSourceCallCustody::Prepared(_) => GuestSystemSourceCallPhase::Prepared,
            GuestSystemSourceCallCustody::PreparationFailed(_) => {
                GuestSystemSourceCallPhase::PreparationFailed
            }
            GuestSystemSourceCallCustody::Launching(_) => GuestSystemSourceCallPhase::Launching,
            GuestSystemSourceCallCustody::Running(_) => GuestSystemSourceCallPhase::Running,
            GuestSystemSourceCallCustody::LaunchFailed { .. } => {
                GuestSystemSourceCallPhase::LaunchFailed
            }
            GuestSystemSourceCallCustody::Ready(_) => GuestSystemSourceCallPhase::Ready,
            GuestSystemSourceCallCustody::ReadinessFailed { .. } => {
                GuestSystemSourceCallPhase::ReadinessFailed
            }
            GuestSystemSourceCallCustody::Dispatching(_) => GuestSystemSourceCallPhase::Dispatching,
            GuestSystemSourceCallCustody::Dispatched(_) => GuestSystemSourceCallPhase::Dispatched,
            GuestSystemSourceCallCustody::DispatchFailed { .. } => {
                GuestSystemSourceCallPhase::DispatchFailed
            }
            GuestSystemSourceCallCustody::Granting(_) => GuestSystemSourceCallPhase::Granting,
            GuestSystemSourceCallCustody::Granted(_) => GuestSystemSourceCallPhase::Granted,
            GuestSystemSourceCallCustody::GrantFailed { .. } => {
                GuestSystemSourceCallPhase::GrantFailed
            }
            GuestSystemSourceCallCustody::CompletionReceived(_) => {
                GuestSystemSourceCallPhase::CompletionReceived
            }
            GuestSystemSourceCallCustody::CompletionFailed { .. } => {
                GuestSystemSourceCallPhase::CompletionFailed
            }
            GuestSystemSourceCallCustody::RecordingFact { .. } => {
                GuestSystemSourceCallPhase::RecordingFact
            }
            GuestSystemSourceCallCustody::FactRecorded { .. } => {
                GuestSystemSourceCallPhase::FactRecorded
            }
            GuestSystemSourceCallCustody::FactRecordFailed { .. } => {
                GuestSystemSourceCallPhase::FactRecordFailed
            }
            GuestSystemSourceCallCustody::SourceConsumptionFailed { .. } => {
                GuestSystemSourceCallPhase::SourceConsumptionFailed
            }
            GuestSystemSourceCallCustody::Stopped { .. } => GuestSystemSourceCallPhase::Stopped,
            GuestSystemSourceCallCustody::FinishFailed { .. } => {
                GuestSystemSourceCallPhase::FinishFailed
            }
        }
    }
    pub fn custody(&self) -> &GuestSystemSourceCallCustody<'worker> {
        &self.custody
    }
    pub fn reservation_error(&self) -> Option<&GuestSystemProducerReserveError<'worker>> {
        match &self.custody {
            GuestSystemSourceCallCustody::ReservationFailed(error) => Some(error),
            _ => None,
        }
    }
    pub fn preparation_error(&self) -> Option<&GuestSystemProducerInputError<'worker>> {
        match &self.custody {
            GuestSystemSourceCallCustody::PreparationFailed(error) => Some(error),
            _ => None,
        }
    }

    /// Claim the controller's reservation stage before invoking the actual
    /// original no-selector system factory. Dropping a polled future retains
    /// Reserving/worker outside it, with journal uncertainty and conservative
    /// root custody. Factory-attempt cleanup closes control; no retry/refund is
    /// inferred. Repeated calls only report the existing state and perform no I/O.
    pub async fn reserve(&mut self) -> GuestSystemSourceCallPhase {
        if !matches!(&self.custody, GuestSystemSourceCallCustody::NotStarted(_)) {
            return self.phase();
        }
        let worker: &'worker HostGuestWorker = self.worker;
        self.custody = GuestSystemSourceCallCustody::Reserving(worker);
        self.custody = match worker.reserve_system_producer_input().await {
            Ok(input) => {
                self.state = Some(input.original_state());
                GuestSystemSourceCallCustody::Input(Box::new(input))
            }
            Err(error) => GuestSystemSourceCallCustody::ReservationFailed(Box::new(error)),
        };
        self.phase()
    }

    /// Transfer only this controller's actual original owners. A Reserving
    /// variant remains uncertain and supplies no reconstructed pending/retry.
    pub fn into_custody(self) -> GuestSystemSourceCallCustody<'worker> {
        match (self.consumption, self.custody) {
            (
                SystemSourceConsumption::Failed(error),
                GuestSystemSourceCallCustody::FactRecorded { owner, prior },
            ) => GuestSystemSourceCallCustody::SourceConsumptionFailed {
                error,
                owner,
                prior,
            },
            (_, custody) => custody,
        }
    }
}
impl HostGuestWorker {
    /// Return inert system-controller custody before any async operation. The
    /// actual mode/Ready/Call/cut/admission gates remain at original reservation.
    pub fn prepare_system_source_call(&self) -> GuestSystemSourceCall<'_> {
        GuestSystemSourceCall {
            worker: self,
            custody: GuestSystemSourceCallCustody::NotStarted(self),
            state: None,
            consumption: SystemSourceConsumption::NotAttempted,
        }
    }
}
