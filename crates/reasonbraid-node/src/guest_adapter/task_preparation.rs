//! Original task-specific fixed preparation/Ready/stop; no execution grant.
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use reasonbraid_core::UtcTimestamp;
use tokio::sync::oneshot;

mod system;
pub(super) use system::prepare_system_task_guest_owned;

use super::execution::{Control, Execution, Returned, Stop};
use crate::{
    ActiveGuestTask, GuestTaskControlCreateError, GuestWorkerPrepareError,
    HostGuestPreparationConfig, HostGuestProcessError, HostGuestWorker, StoppedHostGuest,
};

/// Readiness data only, not a provider acknowledgement or execution permit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestTaskPreparationReady {
    pub scope_id: String,
}

/// Actual original custody after the owning preparation thread returns.
#[derive(Debug)]
pub enum GuestTaskPreparationCustody {
    Active(Box<ActiveGuestTask>),
    Control(GuestTaskControlCreateError),
    Preparation(GuestWorkerPrepareError),
    Process(HostGuestProcessError),
    Stopped(Box<StoppedHostGuest>),
}

/// Original custody plus first standalone IO cause. Existing error variants
/// retain their own cause and owner; a Ready error survives a later cleanup
/// refusal rather than being replaced by that cleanup error.
#[derive(Debug)]
pub struct GuestTaskPreparationResult {
    custody: GuestTaskPreparationCustody,
    first_error: Option<io::Error>,
}
impl GuestTaskPreparationResult {
    pub fn custody(&self) -> &GuestTaskPreparationCustody {
        &self.custody
    }
    pub fn first_error(&self) -> Option<&io::Error> {
        self.first_error.as_ref()
    }
    pub fn into_parts(self) -> (GuestTaskPreparationCustody, Option<io::Error>) {
        (self.custody, self.first_error)
    }
}

struct Input {
    task: ActiveGuestTask,
    config: HostGuestPreparationConfig,
    ready: oneshot::Sender<GuestTaskPreparationReady>,
}

/// Spawn/unsupported-host refusal retains the original task and operator data.
pub struct GuestTaskPreparationError {
    error: io::Error,
    input: Box<Input>,
}
impl std::fmt::Debug for GuestTaskPreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestTaskPreparationError")
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}
impl std::fmt::Display for GuestTaskPreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fixed guest preparation thread refused: {}", self.error)
    }
}
impl std::error::Error for GuestTaskPreparationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}
impl GuestTaskPreparationError {
    pub fn into_parts(self) -> (io::Error, ActiveGuestTask, HostGuestPreparationConfig) {
        let Input { task, config, .. } = *self.input;
        (self.error, task, config)
    }
}

/// One preparation signal/stop intent on the same original execution.
#[derive(Clone)]
pub struct GuestTaskPreparationControl(Control);
impl GuestTaskPreparationControl {
    pub fn start(&self) -> io::Result<()> {
        self.0.start()
    }
    /// No confirmed cancellation or cleanup follows from this request.
    pub fn request_stop(&self) {
        self.0.request_stop();
    }
}

type PreparationThread = Execution<Input, GuestTaskPreparationResult>;

/// Fixed serial preparation on an owning thread. It never publishes a VM
/// execution grant or creates a source call. Ready is data only. Stop/receiver
/// loss ends preparation through actual original finish; failed cleanup returns
/// its actual worker owner. Drop requests stop and joins without detaching.
#[must_use = "consume actual preparation thread join and original custody"]
pub struct GuestTaskPreparationExecution {
    execution: Option<PreparationThread>,
    joined: Option<thread::Result<GuestTaskPreparationResult>>,
    ready: Option<oneshot::Receiver<GuestTaskPreparationReady>>,
}
impl std::fmt::Debug for GuestTaskPreparationExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTaskPreparationExecution { private original custody }")
    }
}
impl GuestTaskPreparationExecution {
    /// Wait for the one start signal without opening runtime inputs or a child.
    pub fn spawn(
        task: ActiveGuestTask,
        config: HostGuestPreparationConfig,
    ) -> Result<Self, GuestTaskPreparationError> {
        let (ready, receiver) = oneshot::channel();
        let input = Input {
            task,
            config,
            ready,
        };
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(GuestTaskPreparationError {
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
            Err(error) => Err(GuestTaskPreparationError {
                error: error.error,
                input: Box::new(error.owner),
            }),
        }
    }
    pub fn control(&self) -> Option<GuestTaskPreparationControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestTaskPreparationControl(execution.control()))
    }
    /// Readiness observation transfers no original execution custody.
    pub fn take_ready(&mut self) -> Option<oneshot::Receiver<GuestTaskPreparationReady>> {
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
    pub fn joined_result(&self) -> Option<&thread::Result<GuestTaskPreparationResult>> {
        self.joined.as_ref()
    }
    /// Blocking actual join; keep it off an async reactor while still pending.
    pub fn join(&mut self) -> &thread::Result<GuestTaskPreparationResult> {
        if self.joined.is_none() {
            let execution = self
                .execution
                .take()
                .expect("original preparation execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(input) => GuestTaskPreparationResult {
                    custody: GuestTaskPreparationCustody::Active(Box::new(input.task)),
                    first_error: None,
                },
                Returned::Value(result) => result,
            }));
        }
        self.joined
            .as_ref()
            .expect("actual preparation join consumed")
    }
    pub fn into_result(mut self) -> thread::Result<GuestTaskPreparationResult> {
        self.join();
        self.joined
            .take()
            .expect("actual preparation result retained")
    }
}

fn active_refusal(task: ActiveGuestTask, error: io::Error) -> GuestTaskPreparationResult {
    GuestTaskPreparationResult {
        custody: GuestTaskPreparationCustody::Active(Box::new(task)),
        first_error: Some(error),
    }
}

// Reuse only within the owning thread, before any source loans. A consuming
// VM/source entry can keep the same runtime/stack and actual returned worker.
pub(super) fn prepare_task_guest_owned(
    task: ActiveGuestTask,
    config: HostGuestPreparationConfig,
    runtime: &tokio::runtime::Runtime,
    deadline: Instant,
) -> Result<HostGuestWorker, Box<GuestTaskPreparationResult>> {
    let (guest, policy, certificate) = config.into_parts();
    let sources = match guest.prepare_task_broker_sources() {
        Ok(sources) => sources,
        Err(error) => return Err(Box::new(active_refusal(task, error))),
    };
    let control = task.prepare_guest_control().map_err(|error| {
        Box::new(GuestTaskPreparationResult {
            custody: GuestTaskPreparationCustody::Control(error),
            first_error: None,
        })
    })?;
    let prepared = control.prepare_guest_worker(sources).map_err(|error| {
        Box::new(GuestTaskPreparationResult {
            custody: GuestTaskPreparationCustody::Preparation(error),
            first_error: None,
        })
    })?;
    runtime
        .block_on(prepared.launch_serial_broker(policy, certificate, deadline))
        .map_err(|error| {
            Box::new(GuestTaskPreparationResult {
                custody: GuestTaskPreparationCustody::Process(error),
                first_error: None,
            })
        })
}

fn prepare_original(input: Input, stop: Stop) -> GuestTaskPreparationResult {
    let Input {
        task,
        config,
        ready,
    } = input;
    if stop.requested() {
        return GuestTaskPreparationResult {
            custody: GuestTaskPreparationCustody::Active(Box::new(task)),
            first_error: None,
        };
    }
    let started = Instant::now();
    let remaining = task
        .scope()
        .deadline
        .checked_duration_since(UtcTimestamp::now())
        .unwrap_or_default();
    let Some(cut) = started.checked_add(remaining) else {
        return active_refusal(
            task,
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
        Err(error) => return active_refusal(task, error),
    };
    let worker = match prepare_task_guest_owned(task, config, &runtime, startup) {
        Ok(worker) => worker,
        Err(error) => return *error,
    };
    let first_error = match worker.receive_ready() {
        Ok(observed) => {
            let delivered = ready
                .send(GuestTaskPreparationReady {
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
        Ok(stopped) => GuestTaskPreparationCustody::Stopped(Box::new(stopped)),
        Err(error) => GuestTaskPreparationCustody::Process(error),
    };
    GuestTaskPreparationResult {
        custody,
        first_error,
    }
}
