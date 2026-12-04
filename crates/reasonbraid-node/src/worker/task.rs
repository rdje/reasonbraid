//! Original per-operation custody; no root belongs to a cancelable Worker poll.
mod system;
pub(super) use system::SystemTaskRuntime;

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;

use reasonbraid_core::UtcTimestamp;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::{JoinError, JoinHandle};

use super::WorkerError;
use crate::{
    GuestContextTaskWorkCustody, GuestContextTaskWorkExecution, GuestContextTaskWorkResult,
    GuestContextTaskWorkerConfig, GuestTaskFinishError, GuestTaskRun, GuestTaskWorkControl,
    GuestTaskWorkCustody, GuestTaskWorkError, GuestTaskWorkExecution, GuestTaskWorkResult,
    GuestTaskWorkerConfig, LocalBudget, Node,
};

// These variants own actual returned jobs, never serialized/phase-derived state.
enum OriginalResult {
    Legacy(Box<GuestTaskWorkResult>),
    Context(Box<GuestContextTaskWorkResult>),
}
impl OriginalResult {
    fn errors(&self) -> &[GuestTaskWorkError] {
        match self {
            Self::Legacy(result) => result.errors(),
            Self::Context(result) => result.errors(),
        }
    }
    fn work_custody(&self) -> Option<&GuestTaskWorkCustody> {
        match self {
            Self::Legacy(result) => Some(result.custody()),
            Self::Context(result) => match result.custody() {
                GuestContextTaskWorkCustody::Work(custody) => Some(custody),
                _ => None,
            },
        }
    }
    fn early_reason(&self) -> String {
        let Self::Context(result) = self else {
            return "original task has no verified terminal".into();
        };
        match result.custody() {
            GuestContextTaskWorkCustody::Prepared(_) => {
                "original prepared context task retained after stop".into()
            }
            GuestContextTaskWorkCustody::Context(_) => {
                "original context capture custody retained".into()
            }
            GuestContextTaskWorkCustody::Attachment(attachment) => attachment
                .start_error()
                .map(ToString::to_string)
                .unwrap_or_else(|| "original context start custody retained".into()),
            GuestContextTaskWorkCustody::Active(_) => {
                "original active context task retained after stop".into()
            }
            _ => "original context task has no verified terminal".into(),
        }
    }
}
type Joined = Result<thread::Result<OriginalResult>, JoinError>;
enum State {
    Running(JoinHandle<thread::Result<OriginalResult>>),
    Joined(Joined),
}

fn work_error(error: &GuestTaskWorkError) -> String {
    match error {
        GuestTaskWorkError::Io(error) => error.to_string(),
        GuestTaskWorkError::Admission(error) | GuestTaskWorkError::Terminal(error) => {
            error.to_string()
        }
        GuestTaskWorkError::Join(error) => error.to_string(),
        GuestTaskWorkError::NativeJoin(_) => "original native task join failed".into(),
    }
}

fn unverified_reason(original: &crate::GuestTaskSerialResult) -> String {
    if !original.errors().is_empty() {
        return format!(
            "original task completion unverified: {:?}",
            original.errors()
        );
    }
    let cause = match original.custody() {
        crate::GuestTaskSerialCustody::Preparation(preparation) => {
            // A preparation IO cause precedes any later cleanup refusal.
            // Borrow the retained owner; formatting grants no retry right.
            if let Some(error) = preparation.first_error() {
                Some(error.to_string())
            } else {
                match preparation.custody() {
                    crate::GuestTaskPreparationCustody::Control(error) => Some(error.to_string()),
                    crate::GuestTaskPreparationCustody::Preparation(error) => {
                        Some(error.to_string())
                    }
                    crate::GuestTaskPreparationCustody::Process(error) => Some(error.to_string()),
                    _ => None,
                }
            }
        }
        crate::GuestTaskSerialCustody::Process(error) => Some(error.to_string()),
        _ => None,
    };
    format!(
        "original task completion unverified: {}",
        cause
            .as_deref()
            .unwrap_or("original custody retained without a verified terminal")
    )
}

fn retained_reason(result: &OriginalResult) -> String {
    let reason = if let Some(error) = result.errors().first() {
        work_error(error)
    } else {
        match result.work_custody() {
            Some(GuestTaskWorkCustody::Binding(error)) => error.to_string(),
            Some(GuestTaskWorkCustody::Completion(error)) => match &**error {
                GuestTaskFinishError::Unverified(original) => unverified_reason(original),
                GuestTaskFinishError::Finisher { error, .. } => error.to_string(),
            },
            Some(GuestTaskWorkCustody::Prepared(_)) => {
                "original prepared task retained after stop".into()
            }
            _ => result.early_reason(),
        }
    };
    // Operator diagnostics only. Do not emit an unverified work report or let a
    // diagnostic string stand for the original root/result/first cause.
    reason
        .chars()
        .take(1024)
        .map(|ch| if ch == '\0' { '\u{fffd}' } else { ch })
        .collect()
}

struct Slot {
    control: GuestTaskWorkControl,
    state: AsyncMutex<State>,
}

// JoinHandle completion only needs its registered waker; polling here needs no
// reactor or nested runtime. The fixed owning scope has its own live runtime.
// Keeping this independent also permits Drop inside a current-thread runtime.
struct JoinWake(thread::Thread);
impl Wake for JoinWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}
fn consume_join(handle: &mut JoinHandle<thread::Result<OriginalResult>>) -> Joined {
    let waker = Waker::from(Arc::new(JoinWake(thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        match Pin::new(&mut *handle).poll(&mut context) {
            Poll::Ready(result) => return result,
            Poll::Pending => thread::park(),
        }
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        self.control.request_stop();
        let state = self.state.get_mut();
        if let State::Running(handle) = state {
            let result = consume_join(handle);
            *state = State::Joined(result);
        }
        // Dropping returned uncertainty retains its conservative journal/local
        // charge. No unfinished native owner is detached to make Drop return.
    }
}

pub(super) struct TaskRuntime {
    config: GuestTaskWorkerConfig,
    context: bool,
    slots: Mutex<BTreeMap<String, Arc<Slot>>>,
}
impl TaskRuntime {
    pub(super) fn new(config: GuestTaskWorkerConfig) -> Self {
        Self {
            config,
            context: false,
            slots: Mutex::new(BTreeMap::new()),
        }
    }
    pub(super) fn new_context(config: GuestContextTaskWorkerConfig) -> Self {
        Self {
            config: config.work_config().clone(),
            context: true,
            slots: Mutex::new(BTreeMap::new()),
        }
    }
    pub(super) fn context_enabled(&self) -> bool {
        self.context
    }
    pub(super) fn config(&self) -> &GuestTaskWorkerConfig {
        &self.config
    }
    pub(super) fn phase(&self, operation: &str) -> Option<crate::GuestTaskWorkPhase> {
        self.slot(operation).map(|slot| slot.control.phase())
    }
    pub(super) fn recovery_pending(&self, operation: &str) -> Option<bool> {
        self.slot(operation)
            .map(|slot| slot.control.recovery_pending())
    }
    fn slot(&self, operation: &str) -> Option<Arc<Slot>> {
        self.slots
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(operation)
            .cloned()
    }
    pub(super) fn start(
        &self,
        node: &Node,
        operation: &str,
        run: GuestTaskRun,
        local: Arc<LocalBudget>,
    ) -> Result<(), WorkerError> {
        let mut slots = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        // Preserve the ordinary Worker's serial execution policy. Retained
        // uncertainty occupies this slot; a phase/hint cannot release it.
        if !slots.is_empty() {
            return Ok(());
        }
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| WorkerError::GuestTask(io::Error::other("task runtime unavailable")))?;
        let execution =
            GuestTaskWorkExecution::spawn(node.clone(), operation, run, self.config.clone(), local)
                .map_err(WorkerError::GuestTask)?;
        let control = execution
            .control()
            .expect("fresh original work execution retained");
        let handle = runtime.spawn_blocking(move || {
            execution
                .into_result()
                .map(|result| OriginalResult::Legacy(Box::new(result)))
        });
        let slot = Arc::new(Slot {
            control,
            state: AsyncMutex::new(State::Running(handle)),
        });
        slots.insert(operation.into(), slot.clone());
        // No await separates creation, registration and once-only start. A
        // canceled poll therefore never owns the only execution/join handle.
        slot.control.start().map_err(WorkerError::GuestTask)
    }

    pub(super) fn start_context(
        &self,
        node: &Node,
        operation: &str,
        deadline: UtcTimestamp,
        local: Arc<LocalBudget>,
    ) -> Result<(), WorkerError> {
        // Private mode consistency, never original Node/context permission.
        if !self.context {
            return Err(WorkerError::GuestTask(io::Error::other(
                "context task mode required",
            )));
        }
        let mut slots = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        if !slots.is_empty() {
            return Ok(());
        }
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| WorkerError::GuestTask(io::Error::other("task runtime unavailable")))?;
        let execution = GuestContextTaskWorkExecution::spawn(
            node.clone(),
            operation,
            deadline,
            self.config.clone(),
            local,
        )
        .map_err(WorkerError::GuestTask)?;
        let control = execution
            .control()
            .expect("fresh original context work execution retained");
        let handle = runtime.spawn_blocking(move || {
            execution
                .into_result()
                .map(|result| OriginalResult::Context(Box::new(result)))
        });
        let slot = Arc::new(Slot {
            control,
            state: AsyncMutex::new(State::Running(handle)),
        });
        slots.insert(operation.into(), slot.clone());
        // Actual job is registered before its sole start, without any await.
        slot.control.start().map_err(WorkerError::GuestTask)
    }

    pub(super) async fn progress(&self, node: &Node) -> Result<(), WorkerError> {
        let operations: Vec<_> = self
            .slots
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .keys()
            .cloned()
            .collect();
        for operation in operations {
            self.process_existing(node, &operation).await?;
        }
        Ok(())
    }

    pub(super) async fn process_existing(
        &self,
        node: &Node,
        operation: &str,
    ) -> Result<bool, WorkerError> {
        let Some(slot) = self.slot(operation) else {
            return Ok(false);
        };
        let mut state = slot.state.lock().await;
        if let State::Running(handle) = &mut *state {
            if slot.control.recovery_pending() {
                let _ = slot.control.retry_recovery();
            }
            if !handle.is_finished() {
                return Ok(true);
            }
            let joined = handle.await;
            if let Ok(Ok(result)) = &joined {
                if !result.errors().is_empty() {
                    eprintln!(
                        "worker: original task {operation} retained first cause: {}",
                        retained_reason(result)
                    );
                }
            }
            // Store actual returned custody before the next possible await.
            // Cancellation can release this guard, never the sole result.
            *state = State::Joined(joined);
        }
        let receipt = match &*state {
            State::Joined(Ok(Ok(result))) => {
                if let Some(GuestTaskWorkCustody::Finished(finisher)) = result.work_custody() {
                    finisher
                        .receipt()
                        .filter(|_| finisher.locally_settled())
                        .cloned()
                } else {
                    None
                }
            }
            _ => None,
        };
        let Some(receipt) = receipt else {
            // Keep the actual result/first errors/owner in this registry. In
            // particular, no-turn storage failure is not unused-work proof.
            let reason = match &*state {
                State::Joined(Ok(Ok(result))) => retained_reason(result),
                _ => "original task owning join failed; custody remains retained".into(),
            };
            return Err(WorkerError::GuestTask(io::Error::other(reason)));
        };
        node.deliver_journaled_event(
            operation,
            &receipt.event().event_id,
            &receipt.event().payload,
        )
        .await?;
        // Native join, durable terminal and local settlement were all consumed.
        // Delivery/reconcile now owns its original durable event, even when it
        // was queued rather than acknowledged by this channel call.
        let mut slots = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        if slots
            .get(operation)
            .is_some_and(|held| Arc::ptr_eq(held, &slot))
        {
            slots.remove(operation);
        }
        Ok(true)
    }
}
