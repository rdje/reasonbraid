//! Original serial source pump. Every actual source stays outside step futures.
use super::super::{GuestExecutionObservation, GuestSerialEvent};
use super::*;

/// Observed pump position, never a spending, completion or cleanup permit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestSerialSourcePhase {
    AwaitingEvent,
    RunningSource,
    /// Original stopped source/fact passed the private known-source validator.
    /// Consumption is a separate step; this is a provider-contact observation.
    SourceReady,
    SourcePublished,
    ExecutionObserved,
    Failed,
    Cleaning,
    CleanupPending,
    Closed,
}

/// First actual failure. Source-stage causes and all owners remain in the
/// indexed original controller; this index never replaces their custody.
#[derive(Debug)]
pub enum GuestSerialSourceError {
    Receive(io::Error),
    Source {
        index: usize,
        phase: GuestSourceCallPhase,
    },
    SourceProof {
        index: usize,
        error: io::Error,
    },
    StopRequested,
}

/// Actual source controllers transferred for explicit recovery, not snapshots.
#[must_use = "retain original source parts until cleanup and facts are resolved"]
pub struct GuestSerialSourceParts<'worker> {
    sources: Vec<GuestSourceCall<'worker>>,
    error: Option<GuestSerialSourceError>,
}
impl<'worker> GuestSerialSourceParts<'worker> {
    pub fn sources(&self) -> &[GuestSourceCall<'worker>] {
        &self.sources
    }
    pub fn error(&self) -> Option<&GuestSerialSourceError> {
        self.error.as_ref()
    }
    /// Transfer actual controllers/error together. No retry or unused-work
    /// inference follows; each controller can transfer its original custody.
    pub fn into_parts(
        self,
    ) -> (
        Vec<GuestSourceCall<'worker>>,
        Option<GuestSerialSourceError>,
    ) {
        (self.sources, self.error)
    }
}

/// One original serial worker loan and every actual source through final data.
/// Blocking receipt/launch/finish belongs on its owning blocking turn thread.
/// Canceling a step/cleanup future leaves these owners here. Retain pending
/// native or metadata custody; Drop requests stop but is no cleanup receipt.
#[must_use = "retain the original serial pump and all pending source owners"]
pub struct GuestSerialSourceRun<'worker> {
    worker: &'worker HostGuestWorker,
    sources: Vec<GuestSourceCall<'worker>>,
    phase: GuestSerialSourcePhase,
    first: Option<GuestSerialSourceError>,
    observed: Option<&'worker GuestExecutionObservation>,
    known_sources: usize,
}
impl std::fmt::Debug for GuestSerialSourceRun<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestSerialSourceRun")
            .field("phase", &self.phase)
            .field("sources", &self.sources.len())
            .finish_non_exhaustive()
    }
}
impl HostGuestWorker {
    /// Claim one inert pump on this untouched original serial worker. No frame,
    /// hold, producer or dispatch starts; Ready/execution/per-call gates remain.
    pub fn prepare_serial_source_run(&self) -> io::Result<GuestSerialSourceRun<'_>> {
        if !matches!(self.mode, GuestLaunch::SerialBroker { .. })
            || self.serial_run_attempted.swap(true, Ordering::SeqCst)
            || !self
                .serial_calls
                .as_ref()
                .ok_or_else(refused)?
                .untouched()?
        {
            return Err(refused());
        }
        Ok(GuestSerialSourceRun {
            worker: self,
            sources: Vec::new(),
            phase: GuestSerialSourcePhase::AwaitingEvent,
            first: None,
            observed: None,
            known_sources: 0,
        })
    }
}
impl<'worker> GuestSerialSourceRun<'worker> {
    pub fn phase(&self) -> GuestSerialSourcePhase {
        self.phase
    }
    pub fn sources(&self) -> &[GuestSourceCall<'worker>] {
        &self.sources
    }
    // Original owning fixture entry only; no public state/owner replacement.
    pub(crate) fn sources_mut(&mut self) -> &mut [GuestSourceCall<'worker>] {
        &mut self.sources
    }
    pub fn first_error(&self) -> Option<&GuestSerialSourceError> {
        self.first.as_ref()
    }
    /// Actual validated-source observation, not a usage count or root result.
    pub fn known_sources(&self) -> usize {
        self.known_sources
    }
    pub fn observation(&self) -> Option<&GuestExecutionObservation> {
        self.observed
    }

    fn fail(&mut self, error: GuestSerialSourceError) -> GuestSerialSourcePhase {
        if self.first.is_none() {
            self.first = Some(error);
        }
        self.worker.cancel_guest();
        self.phase = GuestSerialSourcePhase::Failed;
        self.phase
    }
    fn require(
        &mut self,
        index: usize,
        actual: GuestSourceCallPhase,
        expected: GuestSourceCallPhase,
    ) -> bool {
        if actual == expected {
            true
        } else {
            self.fail(GuestSerialSourceError::Source {
                index,
                phase: actual,
            });
            false
        }
    }

    /// Drive one event/source to its original known stopped proof, or publish
    /// the current source-consumed on a separate step. SourceReady lets the SDK
    /// observe actual acceptance before publication; no event selects authority.
    /// An interrupted RunningSource is never restarted by calling step again.
    pub async fn step(&mut self) -> GuestSerialSourcePhase {
        if self.phase == GuestSerialSourcePhase::SourceReady {
            self.phase = GuestSerialSourcePhase::RunningSource;
            let index = self.sources.len() - 1;
            let actual = self.sources[index].publish_source_consumed();
            if self.require(index, actual, GuestSourceCallPhase::SourceConsumed) {
                self.phase = GuestSerialSourcePhase::SourcePublished;
            }
            return self.phase;
        }
        if !matches!(
            self.phase,
            GuestSerialSourcePhase::AwaitingEvent | GuestSerialSourcePhase::SourcePublished
        ) {
            return self.phase;
        }
        let worker: &'worker HostGuestWorker = self.worker;
        match worker.receive_serial_event() {
            Ok(GuestSerialEvent::ExecutionObserved(observed)) => {
                self.observed = Some(observed);
                self.phase = GuestSerialSourcePhase::ExecutionObserved;
                return self.phase;
            }
            Ok(GuestSerialEvent::Call(_)) => (),
            Err(error) => return self.fail(GuestSerialSourceError::Receive(error)),
        }
        let index = self.sources.len();
        self.sources.push(worker.prepare_source_call());
        self.phase = GuestSerialSourcePhase::RunningSource;
        let actual = self.sources[index].reserve().await;
        if !self.require(index, actual, GuestSourceCallPhase::InputReady) {
            return self.phase;
        }
        let actual = self.sources[index].prepare();
        if !self.require(index, actual, GuestSourceCallPhase::Prepared) {
            return self.phase;
        }
        let actual = self.sources[index].launch_checked().await;
        if !self.require(index, actual, GuestSourceCallPhase::Running) {
            return self.phase;
        }
        let actual = self.sources[index].receive_ready();
        if !self.require(index, actual, GuestSourceCallPhase::Ready) {
            return self.phase;
        }
        let actual = self.sources[index].grant().await;
        if !self.require(index, actual, GuestSourceCallPhase::Granted) {
            return self.phase;
        }
        let actual = self.sources[index].receive_completion();
        if !self.require(index, actual, GuestSourceCallPhase::CompletionReceived) {
            return self.phase;
        }
        let actual = self.sources[index].finish();
        if !self.require(index, actual, GuestSourceCallPhase::Stopped) {
            return self.phase;
        }
        let actual = self.sources[index].record_fact().await;
        if !self.require(index, actual, GuestSourceCallPhase::FactRecorded) {
            return self.phase;
        }
        if let Err(error) = KnownSource::from_controller(&self.sources[index]) {
            return self.fail(GuestSerialSourceError::SourceProof { index, error });
        }
        self.known_sources += 1;
        self.phase = GuestSerialSourcePhase::SourceReady;
        self.phase
    }

    /// Stop new work and consume only actual finish/frozen fact operations.
    /// Failed metadata/lost waits stay in their controller for explicit recovery;
    /// no spending stage or native lost wait is reset or retried here.
    pub async fn cleanup(&mut self) -> GuestSerialSourcePhase {
        self.worker.cancel_guest();
        if self.observed.is_none() && self.first.is_none() {
            self.first = Some(GuestSerialSourceError::StopRequested);
        }
        self.phase = GuestSerialSourcePhase::Cleaning;
        for source in &mut self.sources {
            source.finish();
            if matches!(
                source.phase(),
                GuestSourceCallPhase::Stopped | GuestSourceCallPhase::RecordingFact
            ) {
                source.record_fact().await;
            }
        }
        self.phase = if self.cleanup_ready() {
            GuestSerialSourcePhase::Closed
        } else {
            GuestSerialSourcePhase::CleanupPending
        };
        self.phase
    }

    /// Derived from actual controller custody, never a caller phase/snapshot.
    /// This proves no outer guest cleanup, goal, usage or root settlement.
    pub fn cleanup_ready(&self) -> bool {
        self.sources.iter().all(|source| match source.custody() {
            GuestSourceCallCustody::NotStarted(_)
            | GuestSourceCallCustody::Reserving(_)
            | GuestSourceCallCustody::Input(_)
            | GuestSourceCallCustody::ReservationFailed(_)
            | GuestSourceCallCustody::Prepared(_)
            | GuestSourceCallCustody::Launching(_)
            | GuestSourceCallCustody::PreparationFailed(_)
            | GuestSourceCallCustody::FactRecorded { .. }
            | GuestSourceCallCustody::SourceConsumptionFailed { .. } => true,
            GuestSourceCallCustody::LaunchFailed(error) => {
                matches!(error.as_ref(), GuestSourceLaunchError::BeforeLaunch(..))
            }
            _ => false,
        })
    }

    /// Transfer all actual controllers and the first error without fabricating
    /// cleanup. Pending parts must stay in their original owning execution.
    pub fn into_parts(mut self) -> GuestSerialSourceParts<'worker> {
        GuestSerialSourceParts {
            sources: std::mem::take(&mut self.sources),
            error: self.first.take(),
        }
    }
}
impl Drop for GuestSerialSourceRun<'_> {
    fn drop(&mut self) {
        // Abandonment requests stop, with conservative charge unchanged. Only
        // explicit consumed cleanup/facts can establish readiness to end loans.
        self.worker.cancel_guest();
    }
}
