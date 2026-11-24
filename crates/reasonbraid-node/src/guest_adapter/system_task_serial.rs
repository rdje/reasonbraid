//! Original system Task/root/source composition on its owning thread.
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use tokio::sync::mpsc as observations;

use super::execution::{Control, Execution, Returned, Stop};
use super::task_preparation::prepare_system_task_guest_owned;
use crate::{GuestTaskAttachment, GuestTaskPhase, HostGuestConfig, HostGuestSystemCallPolicy};

/// Original system causes retained independently of fixture source errors.
#[derive(Debug)]
pub enum GuestSystemTaskSerialError {
    Io(io::Error),
    Budget(crate::HostBudgetError),
    Source(crate::GuestSystemSerialSourceError),
}
/// Shared returned actual root/preparation custody, never source proof.
pub use super::task_serial::GuestTaskSerialCustody as GuestSystemTaskSerialCustody;
/// Shared bounded DATA only; no system or fixture source capability follows.
pub use super::task_serial::GuestTaskSerialObservation as GuestSystemTaskSerialObservation;

#[derive(Debug)]
pub struct GuestSystemTaskSerialResult {
    custody: GuestSystemTaskSerialCustody,
    errors: Vec<GuestSystemTaskSerialError>,
    known_sources: usize,
    run: crate::GuestTaskRun,
    answer: Option<crate::GuestTaskAnswer>,
}
impl GuestSystemTaskSerialResult {
    /// Original bound task data only; copied text is never execution authority.
    pub fn run(&self) -> &crate::GuestTaskRun {
        &self.run
    }
    pub fn answer(&self) -> Option<&crate::GuestTaskAnswer> {
        self.answer.as_ref()
    }
    pub fn custody(&self) -> &GuestSystemTaskSerialCustody {
        &self.custody
    }
    pub fn errors(&self) -> &[GuestSystemTaskSerialError] {
        &self.errors
    }
    pub fn known_sources(&self) -> usize {
        self.known_sources
    }
    pub fn into_parts(
        self,
    ) -> (
        GuestSystemTaskSerialCustody,
        Vec<GuestSystemTaskSerialError>,
        Option<crate::GuestTaskAnswer>,
    ) {
        (self.custody, self.errors, self.answer)
    }
}

struct Input {
    attachment: GuestTaskAttachment,
    guest: HostGuestConfig,
    policy: HostGuestSystemCallPolicy,
    observations: observations::Sender<GuestSystemTaskSerialObservation>,
    retry: mpsc::Receiver<()>,
    pending: Arc<AtomicBool>,
}

#[derive(Debug)]
pub struct GuestSystemTaskSerialSpawnError {
    error: io::Error,
    attachment: Box<GuestTaskAttachment>,
    guest: Box<HostGuestConfig>,
    policy: Box<HostGuestSystemCallPolicy>,
}
impl GuestSystemTaskSerialSpawnError {
    pub fn into_parts(
        self,
    ) -> (
        io::Error,
        GuestTaskAttachment,
        HostGuestConfig,
        HostGuestSystemCallPolicy,
    ) {
        (self.error, *self.attachment, *self.guest, *self.policy)
    }
}
impl std::fmt::Display for GuestSystemTaskSerialSpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "system serial execution refused: {}", self.error)
    }
}
impl std::error::Error for GuestSystemTaskSerialSpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

#[derive(Clone)]
pub struct GuestSystemTaskSerialControl {
    control: Control,
    retry: mpsc::SyncSender<()>,
    pending: Arc<AtomicBool>,
}
impl GuestSystemTaskSerialControl {
    /// Original recovery observation only; neither value is cleanup proof or
    /// permission to repeat a producer/native wait.
    pub fn cleanup_pending(&self) -> bool {
        self.pending.load(Ordering::SeqCst)
    }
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

mod completion;
pub use completion::GuestSystemTaskFinishError;
mod run;
mod sources;
use run::run_original;

type SerialThread = Execution<Input, GuestSystemTaskSerialResult>;

/// Original system task only. Source loans and pending errors stay on the owning stack
/// until safe recovery. Drop requests stop and joins; pending lost native waits
/// can therefore keep Drop/join blocked. No detach or inferred cleanup exists.
#[must_use = "retain original serial execution and consume its actual join"]
pub struct GuestSystemTaskSerialExecution {
    execution: Option<SerialThread>,
    joined: Option<thread::Result<GuestSystemTaskSerialResult>>,
    observations: Option<observations::Receiver<GuestSystemTaskSerialObservation>>,
    retry: mpsc::SyncSender<()>,
    pending: Arc<AtomicBool>,
}
impl std::fmt::Debug for GuestSystemTaskSerialExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemTaskSerialExecution { private original custody }")
    }
}
impl GuestSystemTaskSerialExecution {
    /// Create one inert owning thread. Unsupported hosts retain the input before
    /// any thread/child. No runtime/credential paths enter through SDK request data.
    pub fn spawn(
        attachment: GuestTaskAttachment,
        guest: HostGuestConfig,
        policy: HostGuestSystemCallPolicy,
    ) -> Result<Self, GuestSystemTaskSerialSpawnError> {
        let (sender, receiver) = observations::channel(4);
        let (retry, commands) = mpsc::sync_channel(1);
        let pending = Arc::new(AtomicBool::new(false));
        let input = Input {
            pending: pending.clone(),
            attachment,
            guest,
            policy,
            observations: sender,
            retry: commands,
        };
        let refused = |error, input: Input| GuestSystemTaskSerialSpawnError {
            error,
            attachment: Box::new(input.attachment),
            guest: Box::new(input.guest),
            policy: Box::new(input.policy),
        };
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(refused(
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    "system guest task requires Darwin arm64",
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
    pub fn control(&self) -> Option<GuestSystemTaskSerialControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestSystemTaskSerialControl {
                control: execution.control(),
                retry: self.retry.clone(),
                pending: self.pending.clone(),
            })
    }
    pub fn take_observations(
        &mut self,
    ) -> Option<observations::Receiver<GuestSystemTaskSerialObservation>> {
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
    pub fn joined_result(&self) -> Option<&thread::Result<GuestSystemTaskSerialResult>> {
        self.joined.as_ref()
    }
    /// Blocking actual join; keep this off an async reactor while pending.
    pub fn join(&mut self) -> &thread::Result<GuestSystemTaskSerialResult> {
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
    pub fn into_result(mut self) -> thread::Result<GuestSystemTaskSerialResult> {
        self.join();
        self.joined.take().expect("original serial result retained")
    }
}

fn attachment_result(
    attachment: GuestTaskAttachment,
    error: Option<io::Error>,
) -> GuestSystemTaskSerialResult {
    let run = attachment.run().clone();
    GuestSystemTaskSerialResult {
        run,
        answer: None,
        custody: GuestSystemTaskSerialCustody::Attachment(Box::new(attachment)),
        errors: error
            .into_iter()
            .map(GuestSystemTaskSerialError::Io)
            .collect(),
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
    sender: &observations::Sender<GuestSystemTaskSerialObservation>,
    event: GuestSystemTaskSerialObservation,
    stop: &Stop,
    cut: Instant,
) -> io::Result<()> {
    tokio::select! {
        result = sender.send(event) => result.map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "original serial observer closed")),
        () = stop_or_cut(stop, cut) => Err(interrupted()),
    }
}
