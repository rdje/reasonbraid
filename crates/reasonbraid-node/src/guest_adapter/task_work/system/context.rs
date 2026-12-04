//! Original system context Work retains admission, capture and actual joins.
use super::{
    run_bound, GuestSystemTaskWorkCustody, GuestTaskWorkControl, GuestTaskWorkError,
    GuestTaskWorkPhase, Input as BoundInput,
};
use crate::guest_adapter::execution::{Execution, Returned, Stop};
use crate::{
    prepare_guest_system_context_task_sdk, ActiveGuestContextTask, GuestContextTaskAttachment,
    GuestSystemContextTaskWorkerConfig, GuestSystemTaskSdkPrepareError, GuestTaskRun, LocalBudget,
    Node, PreparedGuestContextTask, PreparedHostTurn,
};
use reasonbraid_core::UtcTimestamp;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

/// Actual returned owners. No phase or optional DATA can reconstruct them.
#[derive(Debug)]
pub enum GuestSystemContextTaskWorkCustody {
    /// No root returned here; storage/native failure may still be uncertain.
    Unprepared,
    Prepared(Box<PreparedHostTurn>),
    Context(Box<PreparedGuestContextTask>),
    /// Original first start error remains with this attachment, if present.
    Attachment(Box<GuestContextTaskAttachment>),
    Active(Box<ActiveGuestContextTask>),
    Work(GuestSystemTaskWorkCustody),
}

#[derive(Debug)]
pub struct GuestSystemContextTaskWorkResult {
    operation: String,
    run: Option<GuestTaskRun>,
    custody: GuestSystemContextTaskWorkCustody,
    errors: Vec<GuestTaskWorkError>,
}
impl GuestSystemContextTaskWorkResult {
    pub fn operation_id(&self) -> &str {
        &self.operation
    }
    /// Frozen DATA exists only after capture; it is never custody or permission.
    pub fn run(&self) -> Option<&GuestTaskRun> {
        self.run.as_ref()
    }
    pub fn custody(&self) -> &GuestSystemContextTaskWorkCustody {
        &self.custody
    }
    /// Actual pre-handoff/shared-flow errors. A start error stays in Attachment.
    pub fn errors(&self) -> &[GuestTaskWorkError] {
        &self.errors
    }
    pub fn into_parts(self) -> (GuestSystemContextTaskWorkCustody, Vec<GuestTaskWorkError>) {
        (self.custody, self.errors)
    }
}

struct Input {
    node: Node,
    operation: String,
    deadline: UtcTimestamp,
    config: GuestSystemContextTaskWorkerConfig,
    local: Arc<LocalBudget>,
    retry: mpsc::Receiver<()>,
    phase: Arc<AtomicU8>,
    recovery: Arc<AtomicBool>,
}
impl Input {
    fn result(
        &self,
        custody: GuestSystemContextTaskWorkCustody,
        run: Option<GuestTaskRun>,
        errors: Vec<GuestTaskWorkError>,
    ) -> GuestSystemContextTaskWorkResult {
        GuestSystemContextTaskWorkResult {
            operation: self.operation.clone(),
            run,
            custody,
            errors,
        }
    }
    fn phase(&self, phase: GuestTaskWorkPhase) {
        self.phase.store(phase as u8, Ordering::SeqCst);
    }
    fn into_bound(self, run: GuestTaskRun) -> BoundInput {
        BoundInput {
            node: self.node,
            operation: self.operation,
            run,
            config: self.config.into_work_config(),
            local: self.local,
            retry: self.retry,
            phase: self.phase,
            recovery: self.recovery,
        }
    }
}

/// Fixed owning scope, queued before admission/capture. Accepts no work/context
/// DTO, scope, callback or runtime selector. Stop is intent; actual join is owned.
#[must_use = "retain original context admission/capture/SDK/finishing custody outside observations"]
pub struct GuestSystemContextTaskWorkExecution {
    execution: Option<Execution<Input, GuestSystemContextTaskWorkResult>>,
    joined: Option<thread::Result<GuestSystemContextTaskWorkResult>>,
    retry: mpsc::SyncSender<()>,
    phase: Arc<AtomicU8>,
    recovery: Arc<AtomicBool>,
}
impl std::fmt::Debug for GuestSystemContextTaskWorkExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemContextTaskWorkExecution { fixed original owning scope }")
    }
}
impl GuestSystemContextTaskWorkExecution {
    /// Deadline is bounded intent only. Actual issuance derives command, scope,
    /// parent and reader; original capture/start retain their tighter pair/cut.
    pub fn spawn(
        node: Node,
        operation: &str,
        deadline: UtcTimestamp,
        config: GuestSystemContextTaskWorkerConfig,
        local: Arc<LocalBudget>,
    ) -> io::Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "guest system context task requires Darwin arm64",
            ));
        }
        let remaining = deadline.checked_duration_since(UtcTimestamp::now());
        if remaining.is_none_or(|value| value.is_zero() || value > config.lifetime()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "original system context cut exceeds worker configuration",
            ));
        }
        let (retry, commands) = mpsc::sync_channel(1);
        let phase = Arc::new(AtomicU8::new(GuestTaskWorkPhase::Queued as u8));
        let recovery = Arc::new(AtomicBool::new(false));
        let input = Input {
            node,
            operation: operation.into(),
            deadline,
            config,
            local,
            retry: commands,
            phase: phase.clone(),
            recovery: recovery.clone(),
        };
        // A spawn refusal precedes all admission; this input owns no root yet.
        let execution = Execution::spawn(input, run_original).map_err(|error| error.error)?;
        Ok(Self {
            execution: Some(execution),
            joined: None,
            retry,
            phase,
            recovery,
        })
    }
    pub fn control(&self) -> Option<GuestTaskWorkControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestTaskWorkControl {
                control: execution.control(),
                retry: self.retry.clone(),
                phase: self.phase.clone(),
                recovery: self.recovery.clone(),
            })
    }
    pub fn body_finished(&self) -> bool {
        self.joined.is_some()
            || self
                .execution
                .as_ref()
                .is_some_and(Execution::body_finished)
    }
    pub fn joined_result(&self) -> Option<&thread::Result<GuestSystemContextTaskWorkResult>> {
        self.joined.as_ref()
    }
    /// Blocking actual join. Retain the owning job outside cancelable reactors.
    pub fn join(&mut self) -> &thread::Result<GuestSystemContextTaskWorkResult> {
        if self.joined.is_none() {
            let execution = self
                .execution
                .take()
                .expect("original context work execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(input) => input.result(
                    GuestSystemContextTaskWorkCustody::Unprepared,
                    None,
                    Vec::new(),
                ),
                Returned::Value(result) => result,
            }));
            self.phase
                .store(GuestTaskWorkPhase::Returned as u8, Ordering::SeqCst);
            self.recovery.store(false, Ordering::SeqCst);
        }
        self.joined
            .as_ref()
            .expect("actual context work join consumed")
    }
    pub fn into_result(mut self) -> thread::Result<GuestSystemContextTaskWorkResult> {
        self.join();
        self.joined
            .take()
            .expect("actual context work result retained")
    }
}

fn run_original(input: Input, stop: Stop) -> GuestSystemContextTaskWorkResult {
    let phase = input.phase.clone();
    let recovery = input.recovery.clone();
    let result = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime.block_on(run_admitted(input, &stop)),
        Err(error) => input.result(
            GuestSystemContextTaskWorkCustody::Unprepared,
            None,
            vec![GuestTaskWorkError::Io(error)],
        ),
    };
    phase.store(GuestTaskWorkPhase::Returned as u8, Ordering::SeqCst);
    recovery.store(false, Ordering::SeqCst);
    result
}

async fn run_admitted(input: Input, stop: &Stop) -> GuestSystemContextTaskWorkResult {
    if stop.requested() {
        return input.result(
            GuestSystemContextTaskWorkCustody::Unprepared,
            None,
            Vec::new(),
        );
    }
    input.phase(GuestTaskWorkPhase::Preparing);
    // This admission future belongs to the fixed stack, never an observation.
    let prepared = match input
        .node
        .prepare_host_work(
            &input.operation,
            input.config.limits(),
            input.deadline.into(),
            input.local.clone(),
        )
        .await
    {
        Ok(prepared) => prepared,
        Err(error) => {
            return input.result(
                GuestSystemContextTaskWorkCustody::Unprepared,
                None,
                vec![GuestTaskWorkError::Admission(error)],
            )
        }
    };
    if stop.requested() {
        return input.result(
            GuestSystemContextTaskWorkCustody::Prepared(Box::new(prepared)),
            None,
            Vec::new(),
        );
    }
    let mut context = match prepared.prepare_context_task() {
        Ok(context) => context,
        Err(error) => {
            let (error, prepared) = error.into_parts();
            return input.result(
                GuestSystemContextTaskWorkCustody::Prepared(Box::new(prepared)),
                None,
                vec![GuestTaskWorkError::Io(io::Error::other(error))],
            );
        }
    };
    if let Err(error) = context.capture_context().await {
        let run = context.run().map(GuestTaskRun::from_context_data);
        return input.result(
            GuestSystemContextTaskWorkCustody::Context(Box::new(context)),
            run,
            vec![GuestTaskWorkError::Io(io::Error::other(error))],
        );
    }
    let run = GuestTaskRun::from_context_data(
        context
            .run()
            .expect("actual complete context capture retained"),
    );
    if stop.requested() {
        return input.result(
            GuestSystemContextTaskWorkCustody::Context(Box::new(context)),
            Some(run),
            Vec::new(),
        );
    }
    let mut attached = match context.attach() {
        Ok(attached) => attached,
        Err(error) => {
            let (error, context) = error.into_parts();
            return input.result(
                GuestSystemContextTaskWorkCustody::Context(Box::new(context)),
                Some(run),
                vec![GuestTaskWorkError::Io(io::Error::other(error))],
            );
        }
    };
    if stop.requested() {
        return input.result(
            GuestSystemContextTaskWorkCustody::Attachment(Box::new(attached)),
            Some(run),
            Vec::new(),
        );
    }
    attached.begin().await;
    let active = match attached.into_active() {
        Ok(active) => active,
        Err(attached) => {
            return input.result(
                GuestSystemContextTaskWorkCustody::Attachment(attached),
                Some(run),
                Vec::new(),
            )
        }
    };
    if stop.requested() {
        return input.result(
            GuestSystemContextTaskWorkCustody::Active(Box::new(active)),
            Some(run),
            Vec::new(),
        );
    }
    let (adapter, execution) = match prepare_guest_system_context_task_sdk(
        active,
        input.config.guest().clone(),
        input.config.call().clone(),
    ) {
        Ok(binding) => binding,
        Err(error) => {
            return input.result(
                GuestSystemContextTaskWorkCustody::Work(GuestSystemTaskWorkCustody::Binding(
                    Box::new(GuestSystemTaskSdkPrepareError::Spawn(error)),
                )),
                Some(run),
                Vec::new(),
            )
        }
    };
    let bound = input.into_bound(run);
    let result = run_bound(&bound, stop, adapter, execution).await;
    GuestSystemContextTaskWorkResult {
        operation: result.operation,
        run: Some(result.run),
        custody: GuestSystemContextTaskWorkCustody::Work(result.custody),
        errors: result.errors,
    }
}
