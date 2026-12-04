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
    GuestTaskSerialControl, GuestTaskSerialCustody, GuestTaskSerialExecution,
    GuestTaskSerialObservation, GuestTaskSerialResult, GuestTaskSerialSpawnError,
};
use crate::{GuestTaskAttachment, GuestTaskRun, HostGuestPreparationConfig};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Completion {
    Waiting,
    Completed(crate::GuestTaskAnswer),
    Unknown,
}

/// One exact original run binding. Owns only data/control, never a turn or child.
/// Invocation/event cancellation cannot discard the supervisor's execution.
pub struct GuestTaskAdapter {
    operation: String,
    run: GuestTaskRun,
    claimed: AtomicBool,
    control: GuestTaskSerialControl,
    observations: Mutex<Option<mpsc::Receiver<GuestTaskSerialObservation>>>,
    completion: watch::Receiver<Completion>,
}

impl std::fmt::Debug for GuestTaskAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTaskAdapter { fixed original binding }")
    }
}

impl Drop for GuestTaskAdapter {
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
struct ObservationLifetime(GuestTaskSerialControl);
impl Drop for ObservationLifetime {
    fn drop(&mut self) {
        self.0.request_stop();
    }
}

/// Original supervisor owner retained separately from the SDK object/stream.
/// Its explicit blocking join publishes completion data only after actual join;
/// its result still requires independent trusted host-goal proof/finishing.
#[must_use = "retain original supervisor execution outside SDK observation futures"]
pub struct GuestTaskSdkExecution {
    execution: GuestTaskSerialExecution,
    completion: watch::Sender<Completion>,
}
impl std::fmt::Debug for GuestTaskSdkExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTaskSdkExecution { original supervisor custody }")
    }
}
impl GuestTaskSdkExecution {
    // The original host supervisor may forward stop/frozen metadata intent while
    // a separate blocking owner consumes this execution's actual join.
    pub(crate) fn control(&self) -> Option<super::GuestTaskSerialControl> {
        self.execution.control()
    }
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
    pub fn joined_result(&self) -> Option<&thread::Result<GuestTaskSerialResult>> {
        self.execution.joined_result()
    }
    /// Actual blocking join, off the reactor while pending. Completion is only
    /// the fixed task execution result; it never chooses a host root outcome.
    pub fn join(&mut self) -> &thread::Result<GuestTaskSerialResult> {
        let result = self.execution.join();
        let complete = result.as_ref().is_ok_and(|result| {
            result.errors().is_empty() && result.known_sources() > 0 && result.answer().is_some()
                && matches!(result.custody(), GuestTaskSerialCustody::Stopped(stopped)
                    if stopped.task_run() == Some(result.run())
                    && stopped.task_answer() == result.answer()
                    && stopped.exit_status().is_some_and(|status| status.success())
                    && stopped.execution_observation().is_some_and(|observed|
                        observed.child_exit() == 0 && observed.sequence() == result.known_sources() as u64))
        });
        self.completion.send_replace(if complete {
            Completion::Completed(
                result
                    .as_ref()
                    .expect("joined task result")
                    .answer()
                    .expect("complete task answer")
                    .clone(),
            )
        } else {
            Completion::Unknown
        });
        result
    }
    pub fn into_result(mut self) -> thread::Result<GuestTaskSerialResult> {
        self.join();
        self.execution.into_result()
    }
}

impl GuestTaskAdapter {
    /// Attach the fixed data bridge to a freshly created original execution.
    /// The only original owner is returned separately; SDK objects cannot settle it.
    pub fn bind(
        attachment: GuestTaskAttachment,
        config: HostGuestPreparationConfig,
    ) -> Result<(Self, GuestTaskSdkExecution), GuestTaskSerialSpawnError> {
        let operation = attachment.scope().binding["operation_id"]
            .as_str()
            .expect("original validated operation binding")
            .to_owned();
        let run = attachment.run().clone();
        let mut execution = GuestTaskSerialExecution::spawn(attachment, config)?;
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
            GuestTaskSdkExecution {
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
impl Adapter for GuestTaskAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        GuestTaskRun::capabilities()
    }
    async fn invoke(&self, request: &RunRequest, operation_id: &str) -> InvokeOutcome {
        let same_data = if self.run.is_context_data() {
            self.run.matches_context_request_data(request)
        } else {
            GuestTaskRun::try_from(request).ok().as_ref() == Some(&self.run)
        };
        if operation_id != self.operation || !same_data {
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
                GuestTaskSerialObservation::SourceReady { count: 1 }
            ) {
                return InvokeOutcome::Accepted(
                    DispatchAck {
                        provider_request_id: None,
                    },
                    AttemptHandle::new(Box::new(TaskStream {
                        observations: receiver,
                        completion: self.completion.clone(),
                        output_sent: false,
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
        GuestTaskRun::normalize_usage(raw_receipt)
    }
}

struct TaskStream {
    observations: mpsc::Receiver<GuestTaskSerialObservation>,
    completion: watch::Receiver<Completion>,
    output_sent: bool,
    ended: bool,
    _lifetime: ObservationLifetime,
}
impl AttemptStream for TaskStream {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        Box::pin(async move {
            if self.ended {
                return None;
            }
            loop {
                let completion = self.completion.borrow_and_update().clone();
                match completion {
                    Completion::Completed(answer) => {
                        if !self.output_sent {
                            self.output_sent = true;
                            return Some(AttemptEvent::OutputChunk {
                                chunk: std::str::from_utf8(answer.bytes())
                                    .expect("complete task answer UTF-8")
                                    .to_owned(),
                            });
                        }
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
                    // Drain data so the original producer can progress. These
                    // observations cannot publish answer or completion; only
                    // the independently consumed actual join can do that.
                    _event = self.observations.recv(), if !self.observations.is_closed() || !self.observations.is_empty() => {}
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
pub enum GuestTaskSdkPrepareError {
    Attachment {
        error: crate::GuestTaskPrepareError,
        config: HostGuestPreparationConfig,
    },
    Spawn(GuestTaskSerialSpawnError),
}
impl std::fmt::Display for GuestTaskSdkPrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Attachment { error, .. } => error.fmt(f),
            Self::Spawn(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for GuestTaskSdkPrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Attachment { error, .. } => Some(error),
            Self::Spawn(error) => Some(error),
        }
    }
}
