//! Fixed original root/guest/source composition on one owning thread.
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use tokio::sync::mpsc as observations;

use super::execution::{Control, Execution, Returned, Stop};
use super::preparation::prepare_guest_owned;
use crate::{
    GuestFixtureAttachment, GuestFixturePhase, GuestFixturePreparationResult,
    GuestProducerReserveError, GuestSerialSourceError, GuestSerialSourcePhase,
    GuestSourceCallCustody, GuestSourceLaunchError, HostBudgetError, HostGuestPreparationConfig,
    HostGuestProcessError, HostGuestWorker, StoppedHostGuest, UncertainHostTurn,
};

/// Bounded observations only. None supplies a root outcome, usage or cleanup permit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestFixtureSerialObservation {
    Ready,
    /// Actual stopped source passed the private original known-source validator.
    /// This observation is queued before the separate consumed-publication step.
    SourceReady {
        count: usize,
    },
    ExecutionObserved {
        sequence: u64,
        child_exit: i32,
    },
    /// Original source loans remain held. Only frozen metadata may be retried.
    CleanupPending,
}

/// Actual returned original owner, never reconstructed from observation data.
#[derive(Debug)]
pub enum GuestFixtureSerialCustody {
    Attachment(Box<GuestFixtureAttachment>),
    Preparation(Box<GuestFixturePreparationResult>),
    Process(HostGuestProcessError),
    Stopped(Box<StoppedHostGuest>),
    Uncertain(Box<UncertainHostTurn>),
}

/// Original causes retained through cleanup. Source stage indices accompany the
/// actual original IO/storage errors, rather than replacing those causes.
#[derive(Debug)]
pub enum GuestFixtureSerialError {
    Io(io::Error),
    Budget(HostBudgetError),
    Source(GuestSerialSourceError),
}

#[derive(Debug)]
pub struct GuestFixtureSerialResult {
    custody: GuestFixtureSerialCustody,
    errors: Vec<GuestFixtureSerialError>,
    known_sources: usize,
}
impl GuestFixtureSerialResult {
    pub fn custody(&self) -> &GuestFixtureSerialCustody {
        &self.custody
    }
    pub fn errors(&self) -> &[GuestFixtureSerialError] {
        &self.errors
    }
    pub fn known_sources(&self) -> usize {
        self.known_sources
    }
    pub fn into_parts(self) -> (GuestFixtureSerialCustody, Vec<GuestFixtureSerialError>) {
        (self.custody, self.errors)
    }
}

struct Input {
    attachment: GuestFixtureAttachment,
    config: HostGuestPreparationConfig,
    observations: observations::Sender<GuestFixtureSerialObservation>,
    retry: mpsc::Receiver<()>,
    pending: Arc<AtomicBool>,
}

#[derive(Debug)]
pub struct GuestFixtureSerialSpawnError {
    error: io::Error,
    attachment: Box<GuestFixtureAttachment>,
    config: Box<HostGuestPreparationConfig>,
}
impl GuestFixtureSerialSpawnError {
    pub fn into_parts(
        self,
    ) -> (
        io::Error,
        GuestFixtureAttachment,
        HostGuestPreparationConfig,
    ) {
        (self.error, *self.attachment, *self.config)
    }
}
impl std::fmt::Display for GuestFixtureSerialSpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "fixed serial execution refused: {}", self.error)
    }
}
impl std::error::Error for GuestFixtureSerialSpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

#[derive(Clone)]
pub struct GuestFixtureSerialControl {
    control: Control,
    retry: mpsc::SyncSender<()>,
}
impl GuestFixtureSerialControl {
    pub fn start(&self) -> io::Result<()> {
        self.control.start()
    }
    /// Intent only, never confirmed cancellation or cleanup.
    pub fn request_stop(&self) {
        self.control.request_stop();
    }
    /// Request same-owner frozen metadata recovery only. It cannot restart a
    /// producer, grant, publication or lost native wait. One signal may queue.
    pub fn retry_metadata(&self) -> io::Result<()> {
        self.retry.try_send(()).map_err(|error| {
            io::Error::new(
                match error {
                    mpsc::TrySendError::Full(_) => io::ErrorKind::WouldBlock,
                    mpsc::TrySendError::Disconnected(_) => io::ErrorKind::BrokenPipe,
                },
                "original metadata recovery signal unavailable",
            )
        })
    }
}

pub(super) mod run;
pub(super) mod sources;
use run::run_original;

type SerialThread = Execution<Input, GuestFixtureSerialResult>;

/// Fixed fixture only. Source loans and pending errors stay on the owning stack
/// until safe recovery. Drop requests stop and joins; pending lost native waits
/// can therefore keep Drop/join blocked. No detach or inferred cleanup exists.
#[must_use = "retain original serial execution and consume its actual join"]
pub struct GuestFixtureSerialExecution {
    execution: Option<SerialThread>,
    joined: Option<thread::Result<GuestFixtureSerialResult>>,
    observations: Option<observations::Receiver<GuestFixtureSerialObservation>>,
    retry: mpsc::SyncSender<()>,
    pending: Arc<AtomicBool>,
}
impl std::fmt::Debug for GuestFixtureSerialExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestFixtureSerialExecution { private original custody }")
    }
}
impl GuestFixtureSerialExecution {
    /// Create one inert owning thread. Unsupported hosts retain the input before
    /// any thread/child. No runtime/credential paths enter through SDK request data.
    pub fn spawn(
        attachment: GuestFixtureAttachment,
        config: HostGuestPreparationConfig,
    ) -> Result<Self, GuestFixtureSerialSpawnError> {
        let (sender, receiver) = observations::channel(4);
        let (retry, commands) = mpsc::sync_channel(1);
        let pending = Arc::new(AtomicBool::new(false));
        let input = Input {
            pending: pending.clone(),
            attachment,
            config,
            observations: sender,
            retry: commands,
        };
        let refused = |error, input: Input| GuestFixtureSerialSpawnError {
            error,
            attachment: Box::new(input.attachment),
            config: Box::new(input.config),
        };
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(refused(
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    "guest fixture requires Darwin arm64",
                ),
                input,
            ));
        }
        match Execution::spawn(input, run_original) {
            Ok(execution) => Ok(Self {
                execution: Some(execution),
                joined: None,
                observations: Some(receiver),
                retry,
                pending,
            }),
            Err(error) => Err(refused(error.error, error.owner)),
        }
    }
    pub fn control(&self) -> Option<GuestFixtureSerialControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestFixtureSerialControl {
                control: execution.control(),
                retry: self.retry.clone(),
            })
    }
    pub fn take_observations(
        &mut self,
    ) -> Option<observations::Receiver<GuestFixtureSerialObservation>> {
        self.observations.take()
    }
    /// Retained source recovery observation only. False may mean queued/running;
    /// neither value proves native cleanup or authorizes a retry of work.
    pub fn cleanup_pending(&self) -> bool {
        self.pending.load(Ordering::SeqCst)
    }
    /// Hint only. This does not consume the native join or TLS destruction.
    pub fn body_finished(&self) -> bool {
        self.joined.is_some()
            || self
                .execution
                .as_ref()
                .is_some_and(Execution::body_finished)
    }
    pub fn joined_result(&self) -> Option<&thread::Result<GuestFixtureSerialResult>> {
        self.joined.as_ref()
    }
    /// Blocking actual join; keep this off an async reactor while pending.
    pub fn join(&mut self) -> &thread::Result<GuestFixtureSerialResult> {
        if self.joined.is_none() {
            let execution = self
                .execution
                .take()
                .expect("original serial execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(input) => attachment_result(input.attachment, None),
                Returned::Value(result) => result,
            }));
        }
        self.joined.as_ref().expect("actual serial join consumed")
    }
    pub fn into_result(mut self) -> thread::Result<GuestFixtureSerialResult> {
        self.join();
        self.joined.take().expect("original serial result retained")
    }
}

fn attachment_result(
    attachment: GuestFixtureAttachment,
    error: Option<io::Error>,
) -> GuestFixtureSerialResult {
    GuestFixtureSerialResult {
        custody: GuestFixtureSerialCustody::Attachment(Box::new(attachment)),
        errors: error.into_iter().map(GuestFixtureSerialError::Io).collect(),
        known_sources: 0,
    }
}
fn interrupted() -> io::Error {
    io::Error::new(
        io::ErrorKind::Interrupted,
        "original serial execution stopped or expired",
    )
}
async fn stop_or_cut(stop: &Stop, cut: Instant) {
    while !stop.requested() && Instant::now() < cut {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
async fn observe(
    sender: &observations::Sender<GuestFixtureSerialObservation>,
    event: GuestFixtureSerialObservation,
    stop: &Stop,
    cut: Instant,
) -> io::Result<()> {
    tokio::select! {
        result = sender.send(event) => result.map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "original serial observer closed")),
        () = stop_or_cut(stop, cut) => Err(interrupted()),
    }
}
