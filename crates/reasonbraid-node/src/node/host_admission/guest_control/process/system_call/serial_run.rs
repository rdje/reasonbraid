//! Original system-only serial pump retains every source outside step futures.
use super::super::{GuestExecutionObservation, GuestSystemSerialEvent};
use super::*;

/// Observed pump position, never a spending, completion or cleanup permit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestSystemSerialSourcePhase {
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

/// First actual failure. System source-stage causes and all owners remain in the
/// indexed original controller; this index never replaces their custody.
#[derive(Debug)]
pub enum GuestSystemSerialSourceError {
    Receive(io::Error),
    Source {
        index: usize,
        phase: GuestSystemSourceCallPhase,
    },
    SourceProof {
        index: usize,
        error: io::Error,
    },
    StopRequested,
}

/// Actual source controllers transferred for explicit recovery, not snapshots.
#[must_use = "retain original source parts until cleanup and facts are resolved"]
pub struct GuestSystemSerialSourceParts<'worker> {
    sources: Vec<GuestSystemSourceCall<'worker>>,
    error: Option<GuestSystemSerialSourceError>,
}
impl<'worker> GuestSystemSerialSourceParts<'worker> {
    pub fn sources(&self) -> &[GuestSystemSourceCall<'worker>] {
        &self.sources
    }
    pub fn error(&self) -> Option<&GuestSystemSerialSourceError> {
        self.error.as_ref()
    }
    /// Transfer actual controllers/error together. No retry or unused-work
    /// inference follows; each controller can transfer its original custody.
    pub fn into_parts(
        self,
    ) -> (
        Vec<GuestSystemSourceCall<'worker>>,
        Option<GuestSystemSerialSourceError>,
    ) {
        (self.sources, self.error)
    }
}

/// One original serial worker loan and every actual source through final data.
/// Blocking receipt/launch/finish belongs on its owning blocking turn thread.
/// Canceling a step/cleanup future leaves these owners here. Retain pending
/// native or metadata custody; Drop requests stop but is no cleanup receipt.
#[must_use = "retain the original serial pump and all pending source owners"]
pub struct GuestSystemSerialSourceRun<'worker> {
    worker: &'worker HostGuestWorker,
    sources: Vec<GuestSystemSourceCall<'worker>>,
    phase: GuestSystemSerialSourcePhase,
    first: Option<GuestSystemSerialSourceError>,
    observed: Option<&'worker GuestExecutionObservation>,
    known_sources: usize,
}
impl std::fmt::Debug for GuestSystemSerialSourceRun<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestSystemSerialSourceRun")
            .field("phase", &self.phase)
            .field("sources", &self.sources.len())
            .finish_non_exhaustive()
    }
}
impl HostGuestWorker {
    /// Claim one inert pump on this untouched original system worker. No frame,
    /// hold, producer or dispatch starts; Ready/execution/per-call gates remain.
    pub fn prepare_system_serial_source_run(&self) -> io::Result<GuestSystemSerialSourceRun<'_>> {
        if !matches!(self.mode, GuestLaunch::SystemTaskBroker { .. })
            || self.serial_run_attempted.swap(true, Ordering::SeqCst)
            || !self
                .serial_calls
                .as_ref()
                .ok_or_else(refused)?
                .untouched()?
        {
            return Err(refused());
        }
        Ok(GuestSystemSerialSourceRun {
            worker: self,
            sources: Vec::new(),
            phase: GuestSystemSerialSourcePhase::AwaitingEvent,
            first: None,
            observed: None,
            known_sources: 0,
        })
    }
}
impl<'worker> GuestSystemSerialSourceRun<'worker> {
    pub fn phase(&self) -> GuestSystemSerialSourcePhase {
        self.phase
    }
    pub fn sources(&self) -> &[GuestSystemSourceCall<'worker>] {
        &self.sources
    }
    // Original owning system execution only; no public controller replacement.
    pub(crate) fn sources_mut(&mut self) -> &mut [GuestSystemSourceCall<'worker>] {
        &mut self.sources
    }
    pub fn first_error(&self) -> Option<&GuestSystemSerialSourceError> {
        self.first.as_ref()
    }
    /// Actual validated-source observation, not a usage count or root result.
    pub fn known_sources(&self) -> usize {
        self.known_sources
    }
    pub fn observation(&self) -> Option<&GuestExecutionObservation> {
        self.observed
    }

    fn fail(&mut self, error: GuestSystemSerialSourceError) -> GuestSystemSerialSourcePhase {
        if self.first.is_none() {
            self.first = Some(error);
        }
        self.worker.cancel_guest();
        self.phase = GuestSystemSerialSourcePhase::Failed;
        self.phase
    }
    fn require(
        &mut self,
        index: usize,
        actual: GuestSystemSourceCallPhase,
        expected: GuestSystemSourceCallPhase,
    ) -> bool {
        if actual == expected {
            true
        } else {
            self.fail(GuestSystemSerialSourceError::Source {
                index,
                phase: actual,
            });
            false
        }
    }

    /// Drive one system event/source to its original known retired proof, or publish
    /// the current source-consumed on a separate step. SourceReady lets the SDK
    /// observe actual acceptance before publication; no event selects authority.
    /// An interrupted RunningSource is never restarted by calling step again.
    pub async fn step(&mut self) -> GuestSystemSerialSourcePhase {
        if self.phase == GuestSystemSerialSourcePhase::SourceReady {
            self.phase = GuestSystemSerialSourcePhase::RunningSource;
            let index = self.sources.len() - 1;
            let actual = self.sources[index].publish_source_consumed();
            if self.require(index, actual, GuestSystemSourceCallPhase::SourceConsumed) {
                self.phase = GuestSystemSerialSourcePhase::SourcePublished;
            }
            return self.phase;
        }
        if !matches!(
            self.phase,
            GuestSystemSerialSourcePhase::AwaitingEvent
                | GuestSystemSerialSourcePhase::SourcePublished
        ) {
            return self.phase;
        }
        let worker: &'worker HostGuestWorker = self.worker;
        match worker.receive_system_serial_event() {
            Ok(GuestSystemSerialEvent::ExecutionObserved(observed)) => {
                self.observed = Some(observed);
                self.phase = GuestSystemSerialSourcePhase::ExecutionObserved;
                return self.phase;
            }
            Ok(GuestSystemSerialEvent::Call(_)) => (),
            Err(error) => return self.fail(GuestSystemSerialSourceError::Receive(error)),
        }
        let index = self.sources.len();
        self.sources.push(worker.prepare_system_source_call());
        self.phase = GuestSystemSerialSourcePhase::RunningSource;
        let actual = self.sources[index].reserve().await;
        if !self.require(index, actual, GuestSystemSourceCallPhase::InputReady) {
            return self.phase;
        }
        let actual = self.sources[index].prepare_checked().await;
        if !self.require(index, actual, GuestSystemSourceCallPhase::Prepared) {
            return self.phase;
        }
        let actual = self.sources[index].launch_checked().await;
        if !self.require(index, actual, GuestSystemSourceCallPhase::Running) {
            return self.phase;
        }
        let actual = self.sources[index].receive_ready();
        if !self.require(index, actual, GuestSystemSourceCallPhase::Ready) {
            return self.phase;
        }
        let actual = self.sources[index].record_dispatch_checked().await;
        if !self.require(index, actual, GuestSystemSourceCallPhase::Dispatched) {
            return self.phase;
        }
        let actual = self.sources[index].grant_checked().await;
        if !self.require(index, actual, GuestSystemSourceCallPhase::Granted) {
            return self.phase;
        }
        let actual = self.sources[index].receive_completion();
        if !self.require(
            index,
            actual,
            GuestSystemSourceCallPhase::CompletionReceived,
        ) {
            return self.phase;
        }
        let actual = self.sources[index].retire_checked();
        if !self.require(index, actual, GuestSystemSourceCallPhase::Stopped) {
            return self.phase;
        }
        let actual = self.sources[index].record_fact().await;
        if !self.require(index, actual, GuestSystemSourceCallPhase::FactRecorded) {
            return self.phase;
        }
        if let Err(error) = KnownSystemSource::from_controller(&self.sources[index]) {
            return self.fail(GuestSystemSerialSourceError::SourceProof { index, error });
        }
        self.known_sources += 1;
        self.phase = GuestSystemSerialSourcePhase::SourceReady;
        self.phase
    }

    /// Stop new work and consume only actual finish/frozen fact operations.
    /// Failed metadata/lost waits stay in their controller for explicit recovery;
    /// no spending stage or native lost wait is reset or retried here.
    pub async fn cleanup(&mut self) -> GuestSystemSerialSourcePhase {
        self.worker.cancel_guest();
        if self.observed.is_none() && self.first.is_none() {
            self.first = Some(GuestSystemSerialSourceError::StopRequested);
        }
        self.phase = GuestSystemSerialSourcePhase::Cleaning;
        for source in &mut self.sources {
            source.finish();
            if matches!(
                source.phase(),
                GuestSystemSourceCallPhase::Stopped | GuestSystemSourceCallPhase::RecordingFact
            ) {
                source.record_fact().await;
            }
        }
        self.phase = if self.cleanup_ready() {
            GuestSystemSerialSourcePhase::Closed
        } else {
            GuestSystemSerialSourcePhase::CleanupPending
        };
        self.phase
    }

    /// Derived from actual controller custody, never a caller phase/snapshot.
    /// This proves no outer guest cleanup, goal, usage or root settlement.
    pub fn cleanup_ready(&self) -> bool {
        self.sources.iter().all(|source| {
            matches!(
                source.custody(),
                GuestSystemSourceCallCustody::NotStarted(_)
                    | GuestSystemSourceCallCustody::Reserving(_)
                    | GuestSystemSourceCallCustody::Input(_)
                    | GuestSystemSourceCallCustody::ReservationFailed(_)
                    | GuestSystemSourceCallCustody::Preparing(_)
                    | GuestSystemSourceCallCustody::Prepared(_)
                    | GuestSystemSourceCallCustody::PreparationFailed(_)
                    | GuestSystemSourceCallCustody::FactRecorded { .. }
                    | GuestSystemSourceCallCustody::SourceConsumptionFailed { .. }
            )
        })
    }

    /// Transfer all actual controllers and the first error without fabricating
    /// cleanup. Pending parts must stay in their original owning execution.
    pub fn into_parts(mut self) -> GuestSystemSerialSourceParts<'worker> {
        GuestSystemSerialSourceParts {
            sources: std::mem::take(&mut self.sources),
            error: self.first.take(),
        }
    }
}
impl Drop for GuestSystemSerialSourceRun<'_> {
    fn drop(&mut self) {
        // Abandonment requests stop, with conservative charge unchanged. Only
        // explicit consumed cleanup/facts can establish readiness to end loans.
        self.worker.cancel_guest();
    }
}
