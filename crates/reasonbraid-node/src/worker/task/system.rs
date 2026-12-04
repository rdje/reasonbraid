//! Actual system Task work stays outside cancelable Worker observations.
use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;

use reasonbraid_core::UtcTimestamp;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::{JoinError, JoinHandle};

use super::{work_error, JoinWake};
use crate::{
    GuestSystemContextTaskWorkCustody, GuestSystemContextTaskWorkExecution,
    GuestSystemContextTaskWorkResult, GuestSystemContextTaskWorkerConfig,
    GuestSystemTaskFinishError, GuestSystemTaskSerialCustody, GuestSystemTaskSerialResult,
    GuestSystemTaskWorkCustody, GuestSystemTaskWorkExecution, GuestSystemTaskWorkResult,
    GuestSystemTaskWorkerConfig, GuestTaskRun, GuestTaskWorkControl, LocalBudget, Node,
    WorkerError,
};

// Actual original owners stay distinct from run/phase DATA and from the
// legacy/context fixture registry.
enum OriginalResult {
    Task(Box<GuestSystemTaskWorkResult>),
    Context(Box<GuestSystemContextTaskWorkResult>),
}
impl OriginalResult {
    fn errors(&self) -> &[crate::GuestTaskWorkError] {
        match self {
            Self::Task(result) => result.errors(),
            Self::Context(result) => result.errors(),
        }
    }
    fn work_custody(&self) -> Option<&GuestSystemTaskWorkCustody> {
        match self {
            Self::Task(result) => Some(result.custody()),
            Self::Context(result) => match result.custody() {
                GuestSystemContextTaskWorkCustody::Work(custody) => Some(custody),
                _ => None,
            },
        }
    }
    fn early_reason(&self) -> String {
        let Self::Context(result) = self else {
            return "original system task has no verified terminal".into();
        };
        match result.custody() {
            GuestSystemContextTaskWorkCustody::Prepared(_) => {
                "original prepared system context task retained after stop".into()
            }
            GuestSystemContextTaskWorkCustody::Context(_) => {
                "original system context capture custody retained".into()
            }
            GuestSystemContextTaskWorkCustody::Attachment(attachment) => attachment
                .start_error()
                .map(ToString::to_string)
                .unwrap_or_else(|| "original system context start custody retained".into()),
            GuestSystemContextTaskWorkCustody::Active(_) => {
                "original active system context task retained after stop".into()
            }
            _ => "original system context task has no verified terminal".into(),
        }
    }
}

enum SystemConfig {
    Task(GuestSystemTaskWorkerConfig),
    Context(GuestSystemContextTaskWorkerConfig),
}

type Joined = Result<thread::Result<OriginalResult>, JoinError>;
enum State {
    Running(JoinHandle<thread::Result<OriginalResult>>),
    Joined(Joined),
}

fn unverified_reason(original: &GuestSystemTaskSerialResult) -> String {
    if !original.errors().is_empty() {
        return format!(
            "original system task completion unverified: {:?}",
            original.errors()
        );
    }
    let cause = match original.custody() {
        GuestSystemTaskSerialCustody::Preparation(preparation) => {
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
        GuestSystemTaskSerialCustody::Process(error) => Some(error.to_string()),
        _ => None,
    };
    format!(
        "original system task completion unverified: {}",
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
            Some(GuestSystemTaskWorkCustody::Binding(error)) => error.to_string(),
            Some(GuestSystemTaskWorkCustody::Completion(error)) => match &**error {
                GuestSystemTaskFinishError::Unverified(original) => unverified_reason(original),
                GuestSystemTaskFinishError::Finisher { error, .. } => error.to_string(),
            },
            Some(GuestSystemTaskWorkCustody::Prepared(_)) => {
                "original prepared system task retained after stop".into()
            }
            _ => result.early_reason(),
        }
    };
    // A bounded diagnostic never replaces the actual owner, report or cause.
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
        // Original uncertainty keeps conservative journal/local charge. Actual
        // pending native custody is never detached to make destruction return.
    }
}

pub(in crate::worker) struct SystemTaskRuntime {
    config: SystemConfig,
    slots: Mutex<BTreeMap<String, Arc<Slot>>>,
}
impl SystemTaskRuntime {
    pub(in crate::worker) fn new(config: GuestSystemTaskWorkerConfig) -> Self {
        Self {
            config: SystemConfig::Task(config),
            slots: Mutex::new(BTreeMap::new()),
        }
    }
    pub(in crate::worker) fn new_context(config: GuestSystemContextTaskWorkerConfig) -> Self {
        Self {
            config: SystemConfig::Context(config),
            slots: Mutex::new(BTreeMap::new()),
        }
    }
    pub(in crate::worker) fn context_enabled(&self) -> bool {
        matches!(&self.config, SystemConfig::Context(_))
    }
    pub(in crate::worker) fn lifetime(&self) -> std::time::Duration {
        match &self.config {
            SystemConfig::Task(config) => config.lifetime(),
            SystemConfig::Context(config) => config.lifetime(),
        }
    }
    fn slot(&self, operation: &str) -> Option<Arc<Slot>> {
        self.slots
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(operation)
            .cloned()
    }
    pub(in crate::worker) fn phase(&self, operation: &str) -> Option<crate::GuestTaskWorkPhase> {
        self.slot(operation).map(|slot| slot.control.phase())
    }
    pub(in crate::worker) fn recovery_pending(&self, operation: &str) -> Option<bool> {
        self.slot(operation)
            .map(|slot| slot.control.recovery_pending())
    }
    pub(in crate::worker) fn start(
        &self,
        node: &Node,
        operation: &str,
        run: GuestTaskRun,
        local: Arc<LocalBudget>,
    ) -> Result<(), WorkerError> {
        let SystemConfig::Task(config) = &self.config else {
            return Err(WorkerError::GuestTask(io::Error::new(
                io::ErrorKind::InvalidInput,
                "original system Task settings required",
            )));
        };
        let mut slots = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        if !slots.is_empty() {
            return Ok(());
        }
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| WorkerError::GuestTask(io::Error::other("task runtime unavailable")))?;
        let execution = GuestSystemTaskWorkExecution::spawn(
            node.clone(),
            operation,
            run,
            config.clone(),
            local,
        )
        .map_err(WorkerError::GuestTask)?;
        let control = execution
            .control()
            .expect("fresh original system work execution retained");
        let handle = runtime.spawn_blocking(move || {
            execution
                .into_result()
                .map(|result| OriginalResult::Task(Box::new(result)))
        });
        Self::register(&mut slots, operation, control, handle)
    }
    pub(in crate::worker) fn start_context(
        &self,
        node: &Node,
        operation: &str,
        deadline: UtcTimestamp,
        local: Arc<LocalBudget>,
    ) -> Result<(), WorkerError> {
        let SystemConfig::Context(config) = &self.config else {
            return Err(WorkerError::GuestTask(io::Error::new(
                io::ErrorKind::InvalidInput,
                "original system context settings required",
            )));
        };
        let mut slots = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        if !slots.is_empty() {
            return Ok(());
        }
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| WorkerError::GuestTask(io::Error::other("task runtime unavailable")))?;
        let execution = GuestSystemContextTaskWorkExecution::spawn(
            node.clone(),
            operation,
            deadline,
            config.clone(),
            local,
        )
        .map_err(WorkerError::GuestTask)?;
        let control = execution
            .control()
            .expect("fresh original system context work execution retained");
        let handle = runtime.spawn_blocking(move || {
            execution
                .into_result()
                .map(|result| OriginalResult::Context(Box::new(result)))
        });
        Self::register(&mut slots, operation, control, handle)
    }
    fn register(
        slots: &mut BTreeMap<String, Arc<Slot>>,
        operation: &str,
        control: GuestTaskWorkControl,
        handle: JoinHandle<thread::Result<OriginalResult>>,
    ) -> Result<(), WorkerError> {
        let slot = Arc::new(Slot {
            control,
            state: AsyncMutex::new(State::Running(handle)),
        });
        slots.insert(operation.into(), slot.clone());
        // Registration and the original sole start have no intervening await.
        slot.control.start().map_err(WorkerError::GuestTask)
    }
    pub(in crate::worker) async fn progress(&self, node: &Node) -> Result<(), WorkerError> {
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
    pub(in crate::worker) async fn process_existing(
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
                        "worker: original system task {operation} retained first cause: {}",
                        retained_reason(result)
                    );
                }
            }
            // Retain actual returned custody before any channel-delivery await.
            *state = State::Joined(joined);
        }
        let receipt = match &*state {
            State::Joined(Ok(Ok(result))) => {
                if let Some(GuestSystemTaskWorkCustody::Finished(finisher)) = result.work_custody()
                {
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
            let reason = match &*state {
                State::Joined(Ok(Ok(result))) => retained_reason(result),
                _ => "original system task owning join failed; custody remains retained".into(),
            };
            return Err(WorkerError::GuestTask(io::Error::other(reason)));
        };
        node.deliver_journaled_event(
            operation,
            &receipt.event().event_id,
            &receipt.event().payload,
        )
        .await?;
        // The original receipt owns acknowledged/deferred/refused delivery.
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
