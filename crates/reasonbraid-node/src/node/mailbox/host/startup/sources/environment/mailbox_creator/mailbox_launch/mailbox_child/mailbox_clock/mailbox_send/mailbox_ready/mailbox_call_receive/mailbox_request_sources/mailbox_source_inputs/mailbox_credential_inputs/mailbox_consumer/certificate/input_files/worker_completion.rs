//! Actual original Node/source/worker agreement; no outer completion or billing.
use super::super::super::native;
use super::*;
use std::sync::Mutex;
mod known;

pub(super) struct WorkerCompletionSlot {
    source: Arc<super::completed::CompletionSlot>,
    first: Mutex<Option<Arc<MailboxHostError>>>,
    received: AtomicBool,
}
impl WorkerCompletionSlot {
    fn first(&self) -> Option<Arc<MailboxHostError>> {
        self.first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
    fn remember(&self, error: MailboxHostError) -> Arc<MailboxHostError> {
        self.first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .get_or_insert_with(|| Arc::new(error))
            .clone()
    }
    fn native_failure(consumer: &PreparedMailboxHostConsumer) -> Option<MailboxHostError> {
        consumer
            .credential
            .inputs
            .request
            .received
            .worker_terminal_failure()
            .or_else(|| consumer.jobs.process().first_error())
            .map(native)
    }
    fn fail(
        &self,
        consumer: &PreparedMailboxHostConsumer,
        error: MailboxHostError,
    ) -> MailboxHostError {
        let first = self.remember(Self::native_failure(consumer).unwrap_or(error));
        let kind = match &*first {
            MailboxHostError::Source(error) => error.kind(),
            MailboxHostError::Expired => std::io::ErrorKind::TimedOut,
            MailboxHostError::WorkerCompletionRefused => std::io::ErrorKind::InvalidData,
            _ => std::io::ErrorKind::Other,
        };
        consumer
            .credential
            .inputs
            .request
            .received
            .fail_worker_terminal(MailboxHostError::Source(std::io::Error::new(
                kind,
                first.clone(),
            )));
        let _ = consumer.jobs.request_stop();
        MailboxHostError::WorkerCompletionFailed(first)
    }
}
impl PreparedMailboxHostConsumer {
    fn check_worker_resources(
        &self,
        inputs: &Arc<InputFilesSlot>,
        slot: &Arc<WorkerCompletionSlot>,
    ) -> Result<(), MailboxHostError> {
        if !inputs
            .worker
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, slot))
            || !Arc::ptr_eq(&self.original_source_completion()?, &slot.source)
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if let Some(first) = slot.first() {
            return Err(MailboxHostError::WorkerCompletionFailed(first));
        }
        Ok(())
    }
    fn check_worker_report(&self) -> Result<(), MailboxHostError> {
        let received = &self.credential.inputs.request.received;
        let data = received.check_worker_terminal()?;
        let life = data.lifecycle();
        let call = received.data();
        if data.answer().is_none()
            || life.scope_id != call.scope_id()
            || life.source_sequence != Some(call.sequence())
            || life.vm_thread != crate::MailboxVmThreadData::Joined
            || !life.call_flow_completed
            || !life.answer_published
            || life.failure_observed
            || !life.work_stopped
            || !life.capture.as_ref().is_some_and(|capture| {
                capture.child_exit == 0
                    && capture.outcome == crate::MailboxVmOutcomeData::Completed
                    && capture.direct_child_reaped
                    && capture.group_signals_confirmed
                    && capture.output_complete
                    && capture.final_cpu_observed
                    && capture.input_and_boot_reverified
            })
        {
            return Err(MailboxHostError::WorkerCompletionRefused);
        }
        Ok(())
    }
    /// Historical outcome DATA only after actual original agreement. Copying it
    /// supplies no owner, current grant, outer terminal or accounting proof.
    pub fn worker_completion_answer_data(&self) -> Option<&crate::GuestMailboxAnswer> {
        let slot = self.dispatch_inputs().ok()?.worker.get()?;
        if !slot.received.load(Ordering::Acquire) {
            return None;
        }
        self.credential
            .inputs
            .request
            .received
            .worker_terminal_data()?
            .answer()
    }
    pub fn worker_completion_failure(&self) -> Option<Arc<MailboxHostError>> {
        let slot = self.dispatch_inputs().ok()?.worker.get()?;
        if !slot.received.load(Ordering::Acquire) {
            if let Some(error) = WorkerCompletionSlot::native_failure(self) {
                let _ = slot.remember(error);
            }
        }
        slot.first()
    }
    /// Current original agreement after actual source/read/worker joins.
    /// No continuing process liveness, new authorization or renewed cutoff.
    pub async fn check_worker_completion(&self) -> Result<(), MailboxHostError> {
        let inputs = self.dispatch_inputs()?;
        let slot = inputs
            .worker
            .get()
            .ok_or(MailboxHostError::WorkerCompletionIncomplete)?;
        if let Some(first) = self.worker_completion_failure() {
            return Err(MailboxHostError::WorkerCompletionFailed(first));
        }
        if !slot.received.load(Ordering::Acquire) {
            return Err(MailboxHostError::WorkerCompletionIncomplete);
        }
        self.check_worker_resources(inputs, slot)?;
        self.credential.check_local().await?;
        self.check_worker_resources(inputs, slot)?;
        self.check_worker_report()
    }
}
impl crate::Node {
    /// Receive this Node's same original consumer once, after source agreement.
    /// Native terminal read and actual worker wait stay retained before SQL
    /// waits. No caller DATA, status, reader, source, pin or cut is accepted.
    pub async fn receive_mailbox_worker_completion(
        &self,
        consumer: &PreparedMailboxHostConsumer,
    ) -> Result<(), MailboxHostError> {
        let received = &consumer.credential.inputs.request.received;
        let child = &received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        if !startup.attachment().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let inputs = consumer.dispatch_inputs()?;
        if inputs.worker.get().is_some() {
            return Err(MailboxHostError::WorkerCompletionClaimed);
        }
        let slot = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::WorkerCompletionIncomplete)?;
            super::super::super::super::super::super::super::open(&child.slot)?;
            let source = consumer.original_source_completion()?;
            let slot = Arc::new(WorkerCompletionSlot {
                source,
                first: Mutex::new(None),
                received: AtomicBool::new(false),
            });
            inputs
                .worker
                .set(slot.clone())
                .map_err(|_| MailboxHostError::WorkerCompletionClaimed)?;
            slot
        };
        // This stage registers its original native job before its first SQL
        // await, reads strict DATA/EOF, and consumes the actual direct wait.
        received
            .receive_worker_terminal()
            .await
            .map_err(|error| slot.fail(consumer, error))?;
        consumer
            .credential
            .check_local()
            .await
            .map_err(|error| slot.fail(consumer, error))?;
        {
            let _startup = startup
                .startup
                .lifecycle
                .preparing()
                .map_err(|error| slot.fail(consumer, error))?;
            let _child =
                child.slot.gate.lock().map_err(|_| {
                    slot.fail(consumer, MailboxHostError::WorkerCompletionIncomplete)
                })?;
            super::super::super::super::super::super::super::open(&child.slot)
                .map_err(|error| slot.fail(consumer, error))?;
            consumer
                .check_worker_resources(inputs, &slot)
                .map_err(|error| slot.fail(consumer, error))?;
            consumer
                .check_worker_report()
                .map_err(|error| slot.fail(consumer, error))?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)
                .map_err(|error| slot.fail(consumer, error))?;
            slot.received.store(true, Ordering::Release);
        }
        Ok(())
    }
}
