//! Original call controller returned before any async reservation or launch.
use super::*;
use crate::node::host_admission::control::{
    HostControlReady, HostFixtureCompletion, HostFixtureProcessError, HostFixtureWorker,
    StoppedHostFixture,
};
mod completion;
mod consumed;
mod fact;
mod grant;
mod launch;
mod serial_run;
use crate::{HostBudgetError, HostCallFact};
pub use serial_run::{
    GuestSerialSourceError, GuestSerialSourceParts, GuestSerialSourcePhase, GuestSerialSourceRun,
};

/// Read-only stage data, not a pending call, provider grant or cleanup proof.
/// Reserving after an abandoned future is uncertain and cannot be retried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum GuestSourceCallPhase {
    NotStarted,
    Reserving,
    InputReady,
    ReservationFailed,
    Transitioning,
    Prepared,
    /// Original task admission is pending; actual preparation stays retained.
    Launching,
    PreparationFailed,
    Running,
    LaunchFailed,
    Ready,
    ReadinessFailed,
    Dispatching,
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

/// Exact original owners retained by this controller and transferable for
/// explicit recovery. Constructing phase data cannot create a controller.
#[derive(Debug)]
#[non_exhaustive]
pub enum GuestSourceCallCustody<'turn> {
    NotStarted(&'turn HostGuestWorker),
    Reserving(&'turn HostGuestWorker),
    Input(Box<GuestProducerInput<'turn>>),
    ReservationFailed(Box<GuestProducerReserveError<'turn>>),
    Transitioning(&'turn HostGuestWorker),
    Prepared(Box<PreparedGuestSourceFixture<'turn>>),
    /// Actual preparation retained while the original task gate awaits SQL.
    /// A canceled gate keeps this owner/claim; no native child was transferred.
    Launching(Box<PreparedGuestSourceFixture<'turn>>),
    PreparationFailed(Box<GuestProducerInputError<'turn>>),
    Running(Box<HostFixtureWorker<'turn>>),
    LaunchFailed(Box<GuestSourceLaunchError<'turn>>),
    Ready(Box<HostFixtureWorker<'turn>>),
    ReadinessFailed {
        error: io::Error,
        owner: Box<HostFixtureWorker<'turn>>,
    },
    Dispatching(Box<HostFixtureWorker<'turn>>),
    Granted(Box<HostFixtureWorker<'turn>>),
    GrantFailed {
        error: io::Error,
        owner: Box<HostFixtureWorker<'turn>>,
    },
    CompletionReceived(Box<HostFixtureWorker<'turn>>),
    CompletionFailed {
        error: io::Error,
        owner: Box<HostFixtureWorker<'turn>>,
    },
    Stopped {
        owner: Box<StoppedHostFixture<'turn>>,
        prior: Option<io::Error>,
    },
    FinishFailed {
        error: Box<HostFixtureProcessError<'turn>>,
        prior: Option<io::Error>,
    },
    RecordingFact {
        owner: Box<StoppedHostFixture<'turn>>,
        prior: Option<io::Error>,
    },
    FactRecorded {
        owner: Box<StoppedHostFixture<'turn>>,
        prior: Option<io::Error>,
    },
    FactRecordFailed {
        error: HostBudgetError,
        owner: Box<StoppedHostFixture<'turn>>,
        prior: Option<io::Error>,
    },
    SourceConsumptionFailed {
        error: io::Error,
        owner: Box<StoppedHostFixture<'turn>>,
        prior: Option<io::Error>,
    },
}

/// Retain the original worker and reservation state outside an awaited future.
/// No Clone/serde or constructor from a phase, snapshot, FD or command exists.
#[must_use = "retain original source attempt through interruption and cleanup"]
pub struct GuestSourceCall<'turn> {
    worker: &'turn HostGuestWorker,
    custody: GuestSourceCallCustody<'turn>,
    state: Option<&'turn GuestCallState>,
    consumption: SourceConsumption,
}

enum SourceConsumption {
    NotAttempted,
    Publishing,
    Published,
    Failed(io::Error),
}

/// Borrowed only from an actual controller's stopped, resolved owner. No
/// constructor from fact/phase/labels exists outside this module's workflow.
pub(super) struct KnownSource<'a, 'turn> {
    controller: &'a GuestSourceCall<'turn>,
    stopped: &'a StoppedHostFixture<'turn>,
    state: &'turn GuestCallState,
}
impl<'turn> KnownSource<'_, 'turn> {
    pub(super) fn worker(&self) -> &'turn HostGuestWorker {
        self.controller.worker
    }
    pub(super) fn state(&self) -> &'turn GuestCallState {
        self.state
    }
    pub(super) fn check(&self) -> io::Result<()> {
        self.worker().require_call_state(self.state)?;
        let offer = self.state.offer.get().ok_or_else(refused)?;
        self.stopped.check_guest_source(self.worker(), offer)
    }
}
impl std::fmt::Debug for GuestSourceCall<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSourceCall { private original attempt custody }")
    }
}
impl<'turn> GuestSourceCall<'turn> {
    pub fn phase(&self) -> GuestSourceCallPhase {
        match &self.consumption {
            SourceConsumption::Publishing => return GuestSourceCallPhase::PublishingSourceConsumed,
            SourceConsumption::Published => return GuestSourceCallPhase::SourceConsumed,
            SourceConsumption::Failed(_) => return GuestSourceCallPhase::SourceConsumptionFailed,
            SourceConsumption::NotAttempted => (),
        }
        match &self.custody {
            GuestSourceCallCustody::NotStarted(_) => GuestSourceCallPhase::NotStarted,
            GuestSourceCallCustody::Reserving(_) => GuestSourceCallPhase::Reserving,
            GuestSourceCallCustody::Input(_) => GuestSourceCallPhase::InputReady,
            GuestSourceCallCustody::ReservationFailed(_) => GuestSourceCallPhase::ReservationFailed,
            GuestSourceCallCustody::Transitioning(_) => GuestSourceCallPhase::Transitioning,
            GuestSourceCallCustody::Prepared(_) => GuestSourceCallPhase::Prepared,
            GuestSourceCallCustody::Launching(_) => GuestSourceCallPhase::Launching,
            GuestSourceCallCustody::PreparationFailed(_) => GuestSourceCallPhase::PreparationFailed,
            GuestSourceCallCustody::Running(_) => GuestSourceCallPhase::Running,
            GuestSourceCallCustody::LaunchFailed(_) => GuestSourceCallPhase::LaunchFailed,
            GuestSourceCallCustody::Ready(_) => GuestSourceCallPhase::Ready,
            GuestSourceCallCustody::ReadinessFailed { .. } => GuestSourceCallPhase::ReadinessFailed,
            GuestSourceCallCustody::Dispatching(_) => GuestSourceCallPhase::Dispatching,
            GuestSourceCallCustody::Granted(_) => GuestSourceCallPhase::Granted,
            GuestSourceCallCustody::GrantFailed { .. } => GuestSourceCallPhase::GrantFailed,
            GuestSourceCallCustody::CompletionReceived(_) => {
                GuestSourceCallPhase::CompletionReceived
            }
            GuestSourceCallCustody::CompletionFailed { .. } => {
                GuestSourceCallPhase::CompletionFailed
            }
            GuestSourceCallCustody::Stopped { .. } => GuestSourceCallPhase::Stopped,
            GuestSourceCallCustody::FinishFailed { .. } => GuestSourceCallPhase::FinishFailed,
            GuestSourceCallCustody::RecordingFact { .. } => GuestSourceCallPhase::RecordingFact,
            GuestSourceCallCustody::FactRecorded { .. } => GuestSourceCallPhase::FactRecorded,
            GuestSourceCallCustody::FactRecordFailed { .. } => {
                GuestSourceCallPhase::FactRecordFailed
            }
            GuestSourceCallCustody::SourceConsumptionFailed { .. } => {
                GuestSourceCallPhase::SourceConsumptionFailed
            }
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

    /// Original readiness data only; no repeated read or permission is created.
    pub fn readiness(&self) -> Option<&HostControlReady> {
        match &self.custody {
            GuestSourceCallCustody::Running(owner)
            | GuestSourceCallCustody::Ready(owner)
            | GuestSourceCallCustody::Dispatching(owner)
            | GuestSourceCallCustody::Granted(owner)
            | GuestSourceCallCustody::CompletionReceived(owner)
            | GuestSourceCallCustody::GrantFailed { owner, .. }
            | GuestSourceCallCustody::CompletionFailed { owner, .. }
            | GuestSourceCallCustody::ReadinessFailed { owner, .. } => owner.readiness(),
            GuestSourceCallCustody::Stopped { owner, .. }
            | GuestSourceCallCustody::RecordingFact { owner, .. }
            | GuestSourceCallCustody::FactRecorded { owner, .. }
            | GuestSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSourceCallCustody::SourceConsumptionFailed { owner, .. } => owner.readiness(),
            _ => None,
        }
    }

    /// Original collected metadata only; no new receive or usage authority.
    pub fn completion(&self) -> Option<&HostFixtureCompletion> {
        match &self.custody {
            GuestSourceCallCustody::CompletionReceived(owner) => owner.completion(),
            GuestSourceCallCustody::Stopped { owner, .. }
            | GuestSourceCallCustody::RecordingFact { owner, .. }
            | GuestSourceCallCustody::FactRecorded { owner, .. }
            | GuestSourceCallCustody::FactRecordFailed { owner, .. }
            | GuestSourceCallCustody::SourceConsumptionFailed { owner, .. } => owner.completion(),
            _ => None,
        }
    }

    /// Actual canonical per-call record, possibly Unknown; no root settlement,
    /// known outcome or permission follows from a copied fact or phase.
    pub fn recorded_fact(&self) -> Option<&HostCallFact> {
        match &self.custody {
            GuestSourceCallCustody::FactRecorded { owner, .. }
            | GuestSourceCallCustody::SourceConsumptionFailed { owner, .. } => {
                owner.resolved_fact()
            }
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
            Ok(input) => {
                self.state = input.original_state();
                GuestSourceCallCustody::Input(Box::new(input))
            }
            Err(error) => GuestSourceCallCustody::ReservationFailed(Box::new(error)),
        };
        self.phase()
    }

    /// Consume only this controller's actual input into fixed preparation.
    /// Wrong-order/repeated calls preserve custody and perform no setup retry.
    pub fn prepare(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::Input(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Input(input) = prior else {
            unreachable!("input checked without an intervening await")
        };
        self.custody = match (*input).prepare_fixture() {
            Ok(prepared) => GuestSourceCallCustody::Prepared(Box::new(prepared)),
            Err(error) => GuestSourceCallCustody::PreparationFailed(Box::new(error)),
        };
        self.phase()
    }

    /// Launch only the retained fixed preparation; accepts no command, FD,
    /// labels or renewed deadline. Both pre-start and actual process failures
    /// retain their original owners in LaunchFailed for explicit recovery.
    pub fn launch(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::Prepared(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Prepared(prepared) = prior else {
            unreachable!("preparation checked without an intervening await")
        };
        self.custody = match (*prepared).launch() {
            Ok(owner) => GuestSourceCallCustody::Running(Box::new(owner)),
            Err(error) => GuestSourceCallCustody::LaunchFailed(Box::new(error)),
        };
        self.phase()
    }

    /// Read readiness once under the original launch cut. This is blocking IO,
    /// not an async temporary; caller retains the whole controller on its
    /// blocking turn thread. Failure retains actual child/control/error custody.
    pub fn receive_ready(&mut self) -> GuestSourceCallPhase {
        if !matches!(&self.custody, GuestSourceCallCustody::Running(_)) {
            return self.phase();
        }
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Running(mut owner) = prior else {
            unreachable!("running owner checked without an intervening await")
        };
        self.custody = match owner.receive_ready().map(|_| ()) {
            Ok(()) => GuestSourceCallCustody::Ready(owner),
            Err(error) => GuestSourceCallCustody::ReadinessFailed { error, owner },
        };
        self.phase()
    }

    /// Transfer exact original custody, not a reconstructed capability. Pending
    /// or failed reservation observations grant no refund/retry/redelivery.
    pub fn into_custody(self) -> GuestSourceCallCustody<'turn> {
        match (self.consumption, self.custody) {
            (
                SourceConsumption::Failed(error),
                GuestSourceCallCustody::FactRecorded { owner, prior },
            ) => GuestSourceCallCustody::SourceConsumptionFailed {
                error,
                owner,
                prior,
            },
            (_, custody) => custody,
        }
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
            state: None,
            consumption: SourceConsumption::NotAttempted,
        }
    }
}
