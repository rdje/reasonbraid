//! Adapter SDK data bridge with original execution and result custody in the supervisor.
use std::future::{pending, Future};
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;

use reasonbraid_adapter::{
    Adapter, AdapterCapabilities, AttemptEvent, AttemptHandle, AttemptStream, CancellationOutcome,
    DispatchAck, InvokeOutcome, NormalizedUsage, RunRequest, StatusLookupOutcome,
};
use tokio::sync::{mpsc, watch};

use super::{
    GuestFixtureRun, GuestFixtureSerialControl, GuestFixtureSerialCustody,
    GuestFixtureSerialExecution, GuestFixtureSerialObservation, GuestFixtureSerialResult,
    GuestFixtureSerialSpawnError,
};
use crate::{GuestFixtureAttachment, HostGuestPreparationConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Completion {
    Waiting,
    Completed,
    Unknown,
}

/// One exact original run binding. Owns only data/control, never a turn or child.
/// Invocation/event cancellation cannot discard the supervisor's execution.
pub struct GuestFixtureAdapter {
    operation: String,
    run: GuestFixtureRun,
    claimed: AtomicBool,
    control: GuestFixtureSerialControl,
    observations: Mutex<Option<mpsc::Receiver<GuestFixtureSerialObservation>>>,
    completion: watch::Receiver<Completion>,
}

impl std::fmt::Debug for GuestFixtureAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestFixtureAdapter { fixed original binding }")
    }
}

impl Drop for GuestFixtureAdapter {
    fn drop(&mut self) {
        // An unused binding still has a thread awaiting start. Do not strand
        // an explicit supervisor join when that sole SDK binding is abandoned.
        if self
            .observations
            .get_mut()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
        {
            self.control.request_stop();
        }
    }
}

// SDK futures/stream own only stop intent. Actual execution/root stays outside.
struct ObservationLifetime(GuestFixtureSerialControl);
impl Drop for ObservationLifetime {
    fn drop(&mut self) {
        self.0.request_stop();
    }
}

/// Original supervisor owner retained separately from the SDK object/stream.
/// Its explicit blocking join publishes completion data only after actual join;
/// its result still requires independent trusted host-goal proof/finishing.
#[must_use = "retain original supervisor execution outside SDK observation futures"]
pub struct GuestFixtureSdkExecution {
    execution: GuestFixtureSerialExecution,
    completion: watch::Sender<Completion>,
}
impl std::fmt::Debug for GuestFixtureSdkExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestFixtureSdkExecution { original supervisor custody }")
    }
}
impl GuestFixtureSdkExecution {
    /// Host stop intent only; SDK cancellation remains declared unsupported.
    pub fn request_stop(&self) {
        if let Some(control) = self.execution.control() {
            control.request_stop();
        }
    }
    pub fn retry_metadata(&self) -> io::Result<()> {
        self.execution
            .control()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "original execution joined"))?
            .retry_metadata()
    }
    /// Data only, independent of SDK observation/event cancellation. This
    /// reports retained source recovery; false does not establish cleanup.
    pub fn cleanup_pending(&self) -> bool {
        self.execution.cleanup_pending()
    }
    pub fn body_finished(&self) -> bool {
        self.execution.body_finished()
    }
    pub fn joined_result(&self) -> Option<&thread::Result<GuestFixtureSerialResult>> {
        self.execution.joined_result()
    }
    /// Actual blocking join, off the reactor while pending. Completion is only
    /// the fixed fixture execution result; it never chooses a host root outcome.
    pub fn join(&mut self) -> &thread::Result<GuestFixtureSerialResult> {
        let result = self.execution.join();
        let complete = result.as_ref().is_ok_and(|result| {
            result.errors().is_empty() && result.known_sources() > 0
                && matches!(result.custody(), GuestFixtureSerialCustody::Stopped(stopped)
                    if stopped.exit_status().is_some_and(|status| status.success())
                    && stopped.execution_observation().is_some_and(|observed|
                        observed.child_exit() == 0 && observed.sequence() == result.known_sources() as u64))
        });
        self.completion.send_replace(if complete {
            Completion::Completed
        } else {
            Completion::Unknown
        });
        result
    }
    pub fn into_result(mut self) -> thread::Result<GuestFixtureSerialResult> {
        self.join();
        self.execution.into_result()
    }
}

impl GuestFixtureAdapter {
    /// Attach the fixed data bridge to a freshly created original execution.
    /// The only original owner is returned separately; SDK objects cannot settle it.
    pub fn bind(
        attachment: GuestFixtureAttachment,
        config: HostGuestPreparationConfig,
    ) -> Result<(Self, GuestFixtureSdkExecution), GuestFixtureSerialSpawnError> {
        let operation = attachment.scope().binding["operation_id"]
            .as_str()
            .expect("original validated operation binding")
            .to_owned();
        let run = attachment.run().clone();
        let mut execution = GuestFixtureSerialExecution::spawn(attachment, config)?;
        let control = execution
            .control()
            .expect("fresh original execution retained");
        let observations = execution.take_observations();
        let (completion, receiver) = watch::channel(Completion::Waiting);
        Ok((
            Self {
                operation,
                run,
                claimed: AtomicBool::new(false),
                control,
                observations: Mutex::new(observations),
                completion: receiver,
            },
            GuestFixtureSdkExecution {
                execution,
                completion,
            },
        ))
    }
}

fn refused() -> InvokeOutcome {
    InvokeOutcome::FailedBeforeDispatch {
        reason: "fixed guest request or invocation refused".into(),
        usage: None,
    }
}
impl Adapter for GuestFixtureAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        GuestFixtureRun::capabilities()
    }
    async fn invoke(&self, request: &RunRequest, operation_id: &str) -> InvokeOutcome {
        if operation_id != self.operation
            || GuestFixtureRun::try_from(request).ok().as_ref() != Some(&self.run)
        {
            return refused();
        }
        if self.claimed.swap(true, Ordering::SeqCst) {
            return refused();
        }
        let receiver = self
            .observations
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take();
        let Some(mut receiver) = receiver else {
            return refused();
        };
        let lifetime = ObservationLifetime(self.control.clone());
        if self.control.start().is_err() {
            return refused();
        }
        while let Some(observation) = receiver.recv().await {
            if matches!(
                observation,
                GuestFixtureSerialObservation::SourceReady { count: 1 }
            ) {
                return InvokeOutcome::Accepted(
                    DispatchAck {
                        provider_request_id: None,
                    },
                    AttemptHandle::new(Box::new(FixtureStream {
                        observations: receiver,
                        completion: self.completion.clone(),
                        ended: false,
                        _lifetime: lifetime,
                    })),
                );
            }
        }
        // The SDK cannot represent uncertainty before acknowledgement. Possible
        // contact must never become a safe pre-dispatch refusal. The original
        // supervisor consumes its independent actual result and cancels this
        // observation if no known-source proof arrives; no custody lives here.
        pending().await
    }
    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        CancellationOutcome::Ignored
    }
    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        StatusLookupOutcome::Unsupported
    }
    fn normalize_usage(&self, raw_receipt: &serde_json::Value) -> NormalizedUsage {
        GuestFixtureRun::normalize_usage(raw_receipt)
    }
}

struct FixtureStream {
    observations: mpsc::Receiver<GuestFixtureSerialObservation>,
    completion: watch::Receiver<Completion>,
    ended: bool,
    _lifetime: ObservationLifetime,
}
impl AttemptStream for FixtureStream {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        Box::pin(async move {
            if self.ended {
                return None;
            }
            loop {
                let completion = *self.completion.borrow_and_update();
                match completion {
                    Completion::Completed => {
                        self.ended = true;
                        return Some(AttemptEvent::Completed { usage: None });
                    }
                    Completion::Unknown => {
                        self.ended = true;
                        return None;
                    }
                    Completion::Waiting => (),
                }
                tokio::select! {
                    event = self.observations.recv(), if !self.observations.is_closed() || !self.observations.is_empty() => {
                        // Opaque bounded fixed-profile observation, no raw guest
                        // text, provider identity, normalized usage or outcome.
                        if let Some(GuestFixtureSerialObservation::ExecutionObserved { sequence, child_exit }) = event {
                            return Some(AttemptEvent::OutputChunk { chunk: format!("{{\"fixture_sources\":{sequence},\"guest_exit\":{child_exit}}}") });
                        }
                    }
                    changed = self.completion.changed() => {
                        if changed.is_err() { self.ended = true; return None; }
                    }
                }
            }
        })
    }
}

/// Preparation refusal keeps every original owner and out-of-band config.
#[derive(Debug)]
pub enum GuestFixtureSdkPrepareError {
    Attachment {
        error: crate::GuestFixtureAttachError,
        config: HostGuestPreparationConfig,
    },
    Spawn(GuestFixtureSerialSpawnError),
}
impl std::fmt::Display for GuestFixtureSdkPrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Attachment { error, .. } => error.fmt(f),
            Self::Spawn(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for GuestFixtureSdkPrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Attachment { error, .. } => Some(error),
            Self::Spawn(error) => Some(error),
        }
    }
}
