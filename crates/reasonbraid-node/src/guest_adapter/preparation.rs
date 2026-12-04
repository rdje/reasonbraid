//! Original fixed serial preparation/Ready/stop, never a VM/provider grant.
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use reasonbraid_core::UtcTimestamp;
use tokio::sync::oneshot;

use super::execution::{Control, Execution, Returned, Stop};
use crate::{
    ActiveHostTurn, GuestControlCreateError, GuestWorkerPrepareError, HostGuestPreparationConfig,
    HostGuestProcessError, HostGuestWorker, StoppedHostGuest,
};

/// Readiness data only, not a provider acknowledgement or execution permit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestFixturePreparationReady {
    pub scope_id: String,
}

/// Actual original custody after the owning preparation thread returns.
#[derive(Debug)]
pub enum GuestFixturePreparationCustody {
    Active(Box<ActiveHostTurn>),
    Control(GuestControlCreateError),
    Preparation(GuestWorkerPrepareError),
    Process(HostGuestProcessError),
    Stopped(Box<StoppedHostGuest>),
}

/// Original custody plus first standalone IO cause. Existing error variants
/// retain their own cause and owner; a Ready error survives a later cleanup
/// refusal rather than being replaced by that cleanup error.
#[derive(Debug)]
pub struct GuestFixturePreparationResult {
    custody: GuestFixturePreparationCustody,
    first_error: Option<io::Error>,
}
impl GuestFixturePreparationResult {
    pub fn custody(&self) -> &GuestFixturePreparationCustody {
        &self.custody
    }
    pub fn first_error(&self) -> Option<&io::Error> {
        self.first_error.as_ref()
    }
    pub fn into_parts(self) -> (GuestFixturePreparationCustody, Option<io::Error>) {
        (self.custody, self.first_error)
    }
}

struct Input {
    turn: ActiveHostTurn,
    config: HostGuestPreparationConfig,
    ready: oneshot::Sender<GuestFixturePreparationReady>,
}

/// Spawn/unsupported-host refusal retains the original turn and operator data.
pub struct GuestFixturePreparationError {
    error: io::Error,
    input: Box<Input>,
}
impl std::fmt::Debug for GuestFixturePreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestFixturePreparationError")
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}
impl std::fmt::Display for GuestFixturePreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fixed guest preparation thread refused: {}", self.error)
    }
}
impl std::error::Error for GuestFixturePreparationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}
impl GuestFixturePreparationError {
    pub fn into_parts(self) -> (io::Error, ActiveHostTurn, HostGuestPreparationConfig) {
        let Input { turn, config, .. } = *self.input;
        (self.error, turn, config)
    }
}

/// One preparation signal/stop intent on the same original execution.
#[derive(Clone)]
pub struct GuestFixturePreparationControl(Control);
impl GuestFixturePreparationControl {
    pub fn start(&self) -> io::Result<()> {
        self.0.start()
    }
    /// No confirmed cancellation or cleanup follows from this request.
    pub fn request_stop(&self) {
        self.0.request_stop();
    }
}

type PreparationThread = Execution<Input, GuestFixturePreparationResult>;

/// Fixed serial preparation on an owning thread. It never publishes a VM
/// execution grant or creates a source call. Ready is data only. Stop/receiver
/// loss ends preparation through actual original finish; failed cleanup returns
/// its actual worker owner. Drop requests stop and joins without detaching.
#[must_use = "consume actual preparation thread join and original custody"]
pub struct GuestFixturePreparationExecution {
    execution: Option<PreparationThread>,
    joined: Option<thread::Result<GuestFixturePreparationResult>>,
    ready: Option<oneshot::Receiver<GuestFixturePreparationReady>>,
}
impl std::fmt::Debug for GuestFixturePreparationExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestFixturePreparationExecution { private original custody }")
    }
}
impl GuestFixturePreparationExecution {
    /// Wait for the one start signal without opening runtime inputs or a child.
    pub fn spawn(
        turn: ActiveHostTurn,
        config: HostGuestPreparationConfig,
    ) -> Result<Self, GuestFixturePreparationError> {
        let (ready, receiver) = oneshot::channel();
        let input = Input {
            turn,
            config,
            ready,
        };
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(GuestFixturePreparationError {
                error: io::Error::new(
                    io::ErrorKind::Unsupported,
                    "fixed guest profile requires qualified Darwin arm64 host",
                ),
                input: Box::new(input),
            });
        }
        match Execution::spawn(input, prepare_original) {
            Ok(execution) => Ok(Self {
                execution: Some(execution),
                joined: None,
                ready: Some(receiver),
            }),
            Err(error) => Err(GuestFixturePreparationError {
                error: error.error,
                input: Box::new(error.owner),
            }),
        }
    }
    pub fn control(&self) -> Option<GuestFixturePreparationControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestFixturePreparationControl(execution.control()))
    }
    /// Readiness observation transfers no original execution custody.
    pub fn take_ready(&mut self) -> Option<oneshot::Receiver<GuestFixturePreparationReady>> {
        self.ready.take()
    }
    /// Hint only; native TLS destruction may still be pending.
    pub fn body_finished(&self) -> bool {
        self.joined.is_some()
            || self
                .execution
                .as_ref()
                .is_some_and(Execution::body_finished)
    }
    pub fn joined_result(&self) -> Option<&thread::Result<GuestFixturePreparationResult>> {
        self.joined.as_ref()
    }
    /// Blocking actual join; keep it off an async reactor while still pending.
    pub fn join(&mut self) -> &thread::Result<GuestFixturePreparationResult> {
        if self.joined.is_none() {
            let execution = self
                .execution
                .take()
                .expect("original preparation execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(input) => GuestFixturePreparationResult {
                    custody: GuestFixturePreparationCustody::Active(Box::new(input.turn)),
                    first_error: None,
                },
                Returned::Value(result) => result,
            }));
        }
        self.joined
            .as_ref()
            .expect("actual preparation join consumed")
    }
    pub fn into_result(mut self) -> thread::Result<GuestFixturePreparationResult> {
        self.join();
        self.joined
            .take()
            .expect("actual preparation result retained")
    }
}

fn active_refusal(turn: ActiveHostTurn, error: io::Error) -> GuestFixturePreparationResult {
    GuestFixturePreparationResult {
        custody: GuestFixturePreparationCustody::Active(Box::new(turn)),
        first_error: Some(error),
    }
}

// Reuse only within the owning thread, before any source loans. A consuming
// VM/source entry can keep the same runtime/stack and actual returned worker.
pub(super) fn prepare_guest_owned(
    turn: ActiveHostTurn,
    config: HostGuestPreparationConfig,
    runtime: &tokio::runtime::Runtime,
    deadline: Instant,
) -> Result<HostGuestWorker, Box<GuestFixturePreparationResult>> {
    let (guest, policy, certificate) = config.into_parts();
    let sources = match guest.prepare_serial_broker_sources() {
        Ok(sources) => sources,
        Err(error) => return Err(Box::new(active_refusal(turn, error))),
    };
    let control = turn.prepare_guest_control().map_err(|error| {
        Box::new(GuestFixturePreparationResult {
            custody: GuestFixturePreparationCustody::Control(error),
            first_error: None,
        })
    })?;
    let prepared = control.prepare_guest_worker(sources).map_err(|error| {
        Box::new(GuestFixturePreparationResult {
            custody: GuestFixturePreparationCustody::Preparation(error),
            first_error: None,
        })
    })?;
    runtime
        .block_on(prepared.launch_serial_broker(policy, certificate, deadline))
        .map_err(|error| {
            Box::new(GuestFixturePreparationResult {
                custody: GuestFixturePreparationCustody::Process(error),
                first_error: None,
            })
        })
}

fn prepare_original(input: Input, stop: Stop) -> GuestFixturePreparationResult {
    let Input {
        turn,
        config,
        ready,
    } = input;
    if stop.requested() {
        return GuestFixturePreparationResult {
            custody: GuestFixturePreparationCustody::Active(Box::new(turn)),
            first_error: None,
        };
    }
    let started = Instant::now();
    let remaining = turn
        .scope()
        .deadline
        .checked_duration_since(UtcTimestamp::now())
        .unwrap_or_default();
    let Some(cut) = started.checked_add(remaining) else {
        return active_refusal(
            turn,
            io::Error::new(
                io::ErrorKind::TimedOut,
                "original preparation cut unavailable",
            ),
        );
    };
    let startup = cut.min(started + Duration::from_secs(5));
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => return active_refusal(turn, error),
    };
    let worker = match prepare_guest_owned(turn, config, &runtime, startup) {
        Ok(worker) => worker,
        Err(error) => return *error,
    };
    let first_error = match worker.receive_ready() {
        Ok(observed) => {
            let delivered = ready
                .send(GuestFixturePreparationReady {
                    scope_id: observed.scope_id().to_owned(),
                })
                .is_ok();
            if delivered {
                while !stop.requested() && Instant::now() < cut {
                    thread::sleep(Duration::from_millis(10));
                }
            }
            None
        }
        Err(error) => Some(error),
    };
    worker.cancel_guest();
    let custody = match worker.finish() {
        Ok(stopped) => GuestFixturePreparationCustody::Stopped(Box::new(stopped)),
        Err(error) => GuestFixturePreparationCustody::Process(error),
    };
    GuestFixturePreparationResult {
        custody,
        first_error,
    }
}
