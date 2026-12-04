//! Original system Task work owns admission, actual joins and frozen finishing.
mod context;
pub use context::{
    GuestSystemContextTaskWorkCustody, GuestSystemContextTaskWorkExecution,
    GuestSystemContextTaskWorkResult,
};

use super::*;
use crate::{
    prepare_guest_system_task_sdk, GuestSystemTaskFinishError, GuestSystemTaskSdkPrepareError,
    GuestSystemTaskWorkerConfig,
};

/// Actual returned custody, not reconstructed from phase/SDK/result data.
#[derive(Debug)]
pub enum GuestSystemTaskWorkCustody {
    /// No original turn was returned. This does not disprove durable state on
    /// an admission storage error or prove that another owner did no work.
    Unprepared,
    Prepared(Box<PreparedHostTurn>),
    Binding(Box<GuestSystemTaskSdkPrepareError>),
    Completion(Box<GuestSystemTaskFinishError>),
    Finishing(Box<FinishingHostTurn>),
    Finished(Box<FinishingHostTurn>),
}

#[derive(Debug)]
pub struct GuestSystemTaskWorkResult {
    operation: String,
    run: GuestTaskRun,
    custody: GuestSystemTaskWorkCustody,
    errors: Vec<GuestTaskWorkError>,
}
impl GuestSystemTaskWorkResult {
    pub fn operation_id(&self) -> &str {
        &self.operation
    }
    pub fn run(&self) -> &GuestTaskRun {
        &self.run
    }
    pub fn custody(&self) -> &GuestSystemTaskWorkCustody {
        &self.custody
    }
    pub fn errors(&self) -> &[GuestTaskWorkError] {
        &self.errors
    }
    pub fn into_parts(self) -> (GuestSystemTaskWorkCustody, Vec<GuestTaskWorkError>) {
        (self.custody, self.errors)
    }
}

struct Input {
    node: Node,
    operation: String,
    run: GuestTaskRun,
    config: GuestSystemTaskWorkerConfig,
    local: Arc<LocalBudget>,
    retry: mpsc::Receiver<()>,
    phase: Arc<AtomicU8>,
    recovery: Arc<AtomicBool>,
}
impl Input {
    fn result(
        &self,
        custody: GuestSystemTaskWorkCustody,
        errors: Vec<GuestTaskWorkError>,
    ) -> GuestSystemTaskWorkResult {
        GuestSystemTaskWorkResult {
            operation: self.operation.clone(),
            run: self.run.clone(),
            custody,
            errors,
        }
    }
    fn phase(&self, phase: GuestTaskWorkPhase) {
        self.phase.store(phase as u8, Ordering::SeqCst);
    }
}

/// Owns the entire fixed flow before asynchronous Node admission. Observation
/// futures contain no original root. Drop requests stop and consumes the actual
/// owning join; unresolved native cleanup can keep it pending. No caller body.
#[must_use = "retain original admission/task/finishing custody outside cancelable futures"]
pub struct GuestSystemTaskWorkExecution {
    execution: Option<Execution<Input, GuestSystemTaskWorkResult>>,
    joined: Option<thread::Result<GuestSystemTaskWorkResult>>,
    retry: mpsc::SyncSender<()>,
    phase: Arc<AtomicU8>,
    recovery: Arc<AtomicBool>,
}
impl std::fmt::Debug for GuestSystemTaskWorkExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestSystemTaskWorkExecution { original fixed owning scope }")
    }
}
impl GuestSystemTaskWorkExecution {
    /// Retain the actual Node/local ledger and bounded data before any await.
    /// The caller's original task deadline cannot exceed the configured duration
    /// measured here; queued time never renews it. Node preparation later binds
    /// the actual command and both budgets, and task attachment checks the data.
    pub fn spawn(
        node: Node,
        operation: &str,
        run: GuestTaskRun,
        config: GuestSystemTaskWorkerConfig,
        local: Arc<LocalBudget>,
    ) -> io::Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "guest task requires Darwin arm64",
            ));
        }
        let remaining = run.deadline().checked_duration_since(UtcTimestamp::now());
        if remaining.is_none_or(|remaining| remaining.is_zero() || remaining > config.lifetime()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "original task cut exceeds worker configuration",
            ));
        }
        let (retry, commands) = mpsc::sync_channel(1);
        let phase = Arc::new(AtomicU8::new(GuestTaskWorkPhase::Queued as u8));
        let recovery = Arc::new(AtomicBool::new(false));
        let input = Input {
            node,
            operation: operation.into(),
            run,
            config,
            local,
            retry: commands,
            phase: phase.clone(),
            recovery: recovery.clone(),
        };
        // Failed thread creation returns an unstarted data input: no original
        // admission or local hold can have begun on that path.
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
    /// Hint only; native TLS destruction and the actual join remain separate.
    pub fn body_finished(&self) -> bool {
        self.joined.is_some()
            || self
                .execution
                .as_ref()
                .is_some_and(Execution::body_finished)
    }
    pub fn joined_result(&self) -> Option<&thread::Result<GuestSystemTaskWorkResult>> {
        self.joined.as_ref()
    }
    /// Blocking actual join. Keep off an async reactor while pending and retain
    /// its owning join job outside a cancelable Worker process future.
    pub fn join(&mut self) -> &thread::Result<GuestSystemTaskWorkResult> {
        if self.joined.is_none() {
            let execution = self
                .execution
                .take()
                .expect("original work execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(input) => {
                    input.result(GuestSystemTaskWorkCustody::Unprepared, Vec::new())
                }
                Returned::Value(result) => result,
            }));
            self.phase
                .store(GuestTaskWorkPhase::Returned as u8, Ordering::SeqCst);
            self.recovery.store(false, Ordering::SeqCst);
        }
        self.joined
            .as_ref()
            .expect("actual original work join consumed")
    }
    pub fn into_result(mut self) -> thread::Result<GuestSystemTaskWorkResult> {
        self.join();
        self.joined.take().expect("original work result retained")
    }
}

fn run_original(input: Input, stop: Stop) -> GuestSystemTaskWorkResult {
    let result = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime.block_on(run_admitted(&input, &stop)),
        Err(error) => input.result(
            GuestSystemTaskWorkCustody::Unprepared,
            vec![GuestTaskWorkError::Io(error)],
        ),
    };
    input.phase(GuestTaskWorkPhase::Returned);
    input.recovery.store(false, Ordering::SeqCst);
    result
}

async fn run_admitted(input: &Input, stop: &Stop) -> GuestSystemTaskWorkResult {
    if stop.requested() {
        return input.result(GuestSystemTaskWorkCustody::Unprepared, Vec::new());
    }
    input.phase(GuestTaskWorkPhase::Preparing);
    // This future belongs to the fixed owning stack, never an observation or
    // worker tick. Stop cannot drop an original partially admitted hold.
    let prepared = match input
        .node
        .prepare_host_work(
            &input.operation,
            input.config.limits(),
            input.run.deadline().into(),
            input.local.clone(),
        )
        .await
    {
        Ok(prepared) => prepared,
        Err(error) => {
            return input.result(
                GuestSystemTaskWorkCustody::Unprepared,
                vec![GuestTaskWorkError::Admission(error)],
            )
        }
    };
    if stop.requested() {
        return input.result(
            GuestSystemTaskWorkCustody::Prepared(Box::new(prepared)),
            Vec::new(),
        );
    }
    let request = input.run.request();
    let (adapter, execution) = match prepare_guest_system_task_sdk(
        prepared,
        &request,
        &input.operation,
        input.config.guest().clone(),
        input.config.call().clone(),
    ) {
        Ok(binding) => binding,
        Err(error) => return input.result(GuestSystemTaskWorkCustody::Binding(error), Vec::new()),
    };
    run_bound(input, stop, adapter, execution).await
}

// Original SDK/join/finishing custody is shared only after an actual binding.
// Rebuilding this request is DATA consistency, never original-owner proof.
async fn run_bound(
    input: &Input,
    stop: &Stop,
    adapter: crate::GuestSystemTaskAdapter,
    execution: crate::GuestSystemTaskSdkExecution,
) -> GuestSystemTaskWorkResult {
    let request = input.run.request();
    let control = execution
        .control()
        .expect("fresh original SDK execution retained");
    input.phase(GuestTaskWorkPhase::Executing);
    let mut joined = tokio::task::spawn_blocking(move || execution.into_result());
    let observation = async {
        if let InvokeOutcome::Accepted(_, mut handle) =
            adapter.invoke(&request, &input.operation).await
        {
            while handle.next().await.is_some() {}
        }
    };
    tokio::pin!(observation);
    let mut observed = false;
    let joined = loop {
        tokio::select! {
            result = &mut joined => break result,
            () = &mut observation, if !observed => observed = true,
            () = tokio::time::sleep(Duration::from_millis(10)) => {
                input.recovery.store(control.cleanup_pending(), Ordering::SeqCst);
                if stop.requested() { control.request_stop(); }
                if input.retry.try_recv().is_ok() { let _ = control.retry_metadata(); }
            }
        }
    };
    // The SDK observation may remain pending before acknowledgement on unknown.
    // Its lifetime ends only after the separate original native join above.
    let result = match joined {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            return input.result(
                GuestSystemTaskWorkCustody::Unprepared,
                vec![GuestTaskWorkError::NativeJoin(error)],
            )
        }
        Err(error) => {
            return input.result(
                GuestSystemTaskWorkCustody::Unprepared,
                vec![GuestTaskWorkError::Join(error)],
            )
        }
    };
    let mut finisher = match result.prepare_finish() {
        Ok(finisher) => finisher,
        Err(error) => {
            return input.result(
                GuestSystemTaskWorkCustody::Completion(Box::new(error)),
                Vec::new(),
            )
        }
    };
    input.phase(GuestTaskWorkPhase::Finishing);
    let mut errors = Vec::new();
    loop {
        input.recovery.store(false, Ordering::SeqCst);
        match finisher.finish().await {
            Ok(_) => {
                return input.result(
                    GuestSystemTaskWorkCustody::Finished(Box::new(finisher)),
                    errors,
                )
            }
            Err(error) if errors.is_empty() => errors.push(GuestTaskWorkError::Terminal(error)),
            Err(_) => (),
        }
        input.recovery.store(true, Ordering::SeqCst);
        loop {
            if stop.requested() {
                return input.result(
                    GuestSystemTaskWorkCustody::Finishing(Box::new(finisher)),
                    errors,
                );
            }
            if input.retry.try_recv().is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}
