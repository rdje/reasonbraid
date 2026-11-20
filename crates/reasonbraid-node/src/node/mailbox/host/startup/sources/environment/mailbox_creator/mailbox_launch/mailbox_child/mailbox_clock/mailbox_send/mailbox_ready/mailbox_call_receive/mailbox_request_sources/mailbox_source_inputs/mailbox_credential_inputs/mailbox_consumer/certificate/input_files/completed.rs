//! Original once source-completion agreement; metadata grants no settlement.
use super::super::super::{native, MailboxSourceJobs};
use super::dispatch::DispatchSlot;
use super::*;
use crate::node::host_admission::MailboxSourceCompletedData;
use std::sync::Mutex;

/// Private borrow of this original slot's already accepted native completion.
/// No constructor from usage DATA, public flag or replacement cutoff exists.
pub(super) struct AcceptedSourceCompletion<'a> {
    _source: &'a CompletionSlot,
    data: &'a MailboxSourceCompletedData,
}
impl AcceptedSourceCompletion<'_> {
    pub(super) fn usage(&self) -> (u64, Option<u64>, Option<u64>) {
        (
            self.data.calls(),
            self.data.input_tokens(),
            self.data.output_tokens(),
        )
    }
}

pub(super) struct CompletionSlot {
    jobs: Arc<MailboxSourceJobs>,
    dispatch: Arc<DispatchSlot>,
    first: Mutex<Option<Arc<MailboxHostError>>>,
    received: AtomicBool,
}
impl CompletionSlot {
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
    fn fail(&self, error: MailboxHostError) -> MailboxHostError {
        // A native cause may have arrived during an original SQL wait. Import
        // that already retained first cause before classifying the observer's
        // later error; cancellation/expiry cannot overwrite it.
        let first = self.remember(self.jobs.process().first_error().map_or(error, native));
        let kind = match &*first {
            MailboxHostError::Source(error) => error.kind(),
            MailboxHostError::Expired => std::io::ErrorKind::TimedOut,
            MailboxHostError::SourceCompletionRefused => std::io::ErrorKind::InvalidData,
            _ => std::io::ErrorKind::Other,
        };
        self.jobs
            .process()
            .remember(std::io::Error::new(kind, first.clone()));
        let _ = self.jobs.request_stop();
        MailboxHostError::SourceCompletionFailed(first)
    }
}
impl InputFilesSlot {
    fn claim_completed(
        &self,
        jobs: &Arc<MailboxSourceJobs>,
    ) -> Result<Arc<CompletionSlot>, MailboxHostError> {
        // Test the once claim before current guards, so a later failure/stop
        // cannot make an already claimed completion look retryable.
        if self.completed.get().is_some() {
            return Err(MailboxHostError::SourceCompletionClaimed);
        }
        let dispatch = self
            .dispatch
            .get()
            .ok_or(MailboxHostError::SourceDispatchIncomplete)?;
        dispatch.check_completion_origin(jobs)?;
        let slot = Arc::new(CompletionSlot {
            jobs: jobs.clone(),
            dispatch: dispatch.clone(),
            first: Mutex::new(None),
            received: AtomicBool::new(false),
        });
        self.completed
            .set(slot.clone())
            .map_err(|_| MailboxHostError::SourceCompletionClaimed)?;
        Ok(slot)
    }
}
impl PreparedMailboxHostConsumer {
    /// Historical accepted work, not renewed key/file/source authority. Keep
    /// every actual slot association and native join; the final consumer/root
    /// must separately pass its current checks before a first known choice.
    pub(super) fn accepted_source_completion(
        &self,
    ) -> Result<AcceptedSourceCompletion<'_>, MailboxHostError> {
        let credential = &self.credential;
        let source = &credential.inputs;
        let request = &source.request;
        if !request
            .received
            .slot
            .request
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, &request.slot))
            || !request
                .slot
                .inputs
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &source.slot))
            || !source
                .slot
                .credential
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &credential.slot))
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let inputs = self.dispatch_inputs()?;
        let slot = inputs
            .completed
            .get()
            .ok_or(MailboxHostError::SourceCompletionIncomplete)?;
        if let Some(first) = self.source_completion_failure() {
            return Err(MailboxHostError::SourceCompletionFailed(first));
        }
        if !slot.received.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceCompletionIncomplete);
        }
        if !Arc::ptr_eq(&slot.jobs, &self.jobs)
            || !inputs
                .dispatch
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &slot.dispatch))
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        credential
            .slot
            .source_jobs
            .check_actual(&credential.slot.files, &self.jobs)
            .map_err(native)?;
        if credential.slot.files.is_closing() || credential.slot.files.is_closed() {
            return Err(MailboxHostError::CredentialInputsClosed);
        }
        slot.dispatch.check_completion_binding(&self.jobs)?;
        let data = self.jobs.joined_completed_source().map_err(native)?;
        self.check_completion_data(data)?;
        Ok(AcceptedSourceCompletion {
            _source: slot,
            data,
        })
    }
    /// Same accepted source owner and current terminal resources, without SQL
    /// or continuing source liveness. Only the original worker factory uses it.
    pub(super) fn original_source_completion(
        &self,
    ) -> Result<Arc<CompletionSlot>, MailboxHostError> {
        let inputs = self.dispatch_inputs()?;
        let slot = inputs
            .completed
            .get()
            .ok_or(MailboxHostError::SourceCompletionIncomplete)?;
        if let Some(first) = self.source_completion_failure() {
            return Err(MailboxHostError::SourceCompletionFailed(first));
        }
        if !slot.received.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceCompletionIncomplete);
        }
        self.check_completion_resources(inputs, slot)?;
        self.check_completion_report()?;
        Ok(slot.clone())
    }
    fn check_completion_resources(
        &self,
        inputs: &Arc<InputFilesSlot>,
        slot: &Arc<CompletionSlot>,
    ) -> Result<(), MailboxHostError> {
        if !inputs
            .completed
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, slot))
            || !inputs
                .dispatch
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &slot.dispatch))
            || !Arc::ptr_eq(&self.jobs, &slot.jobs)
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if let Some(first) = slot.first() {
            return Err(MailboxHostError::SourceCompletionFailed(first));
        }
        self.check_input_bindings(inputs)?;
        super::super::super::check_resources(&self.credential, &self.jobs)?;
        slot.dispatch.check_completion_origin(&self.jobs)
    }
    fn check_completion_report(&self) -> Result<(), MailboxHostError> {
        let data = self.jobs.check_completed_source().map_err(native)?;
        self.check_completion_data(data)
    }
    fn check_completion_data(
        &self,
        data: &MailboxSourceCompletedData,
    ) -> Result<(), MailboxHostError> {
        let call = self.credential.inputs.request.received.data();
        data.check_call(&call.source_labels()?)
            .map_err(MailboxHostError::Source)?;
        if !self
            .credential
            .inputs
            .slot
            .budget
            .permits_completion_report(
                data.calls(),
                data.input_tokens(),
                data.output_tokens(),
                data.response_bytes(),
            )
            || data
                .output_tokens()
                .is_some_and(|count| count > call.output_tokens())
        {
            return Err(MailboxHostError::SourceCompletionRefused);
        }
        Ok(())
    }
    /// Historical reported extent/digest after original agreement. This does
    /// not receive/hash the separately protected body or grant current use.
    pub fn source_completion_response_data(&self) -> Option<(u64, &str)> {
        let slot = self.dispatch_inputs().ok()?.completed.get()?;
        if !slot.received.load(Ordering::Acquire) {
            return None;
        }
        let data = slot.jobs.process().completed_data()?;
        Some((data.response_bytes(), data.response_sha256()))
    }
    /// Historical calls/input/output reports. None remains unknown, not zero,
    /// unused work or refund authority; the actual holds are unchanged.
    pub fn source_completion_usage_data(&self) -> Option<(u64, Option<u64>, Option<u64>)> {
        let slot = self.dispatch_inputs().ok()?.completed.get()?;
        if !slot.received.load(Ordering::Acquire) {
            return None;
        }
        let data = slot.jobs.process().completed_data()?;
        Some((data.calls(), data.input_tokens(), data.output_tokens()))
    }
    /// First actual completion failure remains available after caller loss.
    pub fn source_completion_failure(&self) -> Option<Arc<MailboxHostError>> {
        let slot = self.dispatch_inputs().ok()?.completed.get()?;
        if !slot.received.load(Ordering::Acquire) {
            if let Some(error) = slot.jobs.process().first_error() {
                let _ = slot.remember(native(error));
            }
        }
        slot.first()
    }
    /// Current original agreement, without renewing the captured grant/cut or
    /// requiring continuing source liveness after the actual source exit0.
    pub async fn check_source_completion(&self) -> Result<(), MailboxHostError> {
        let inputs = self.dispatch_inputs()?;
        let slot = inputs
            .completed
            .get()
            .ok_or(MailboxHostError::SourceCompletionIncomplete)?;
        if let Some(first) = self.source_completion_failure() {
            return Err(MailboxHostError::SourceCompletionFailed(first));
        }
        if !slot.received.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceCompletionIncomplete);
        }
        self.check_completion_resources(inputs, slot)?;
        self.credential.check_local().await?;
        self.check_completion_resources(inputs, slot)?;
        self.check_completion_report()
    }
}
impl crate::Node {
    /// Receive from this Node's same original consumer once. Retain the claim
    /// and actual native reader before SQL/caller waits. No supplied metadata,
    /// usage, source, frame, status, pin, callback or replacement cut is accepted.
    /// Success agrees only with the original source, not body/VM/accounting.
    pub async fn receive_mailbox_source_completion(
        &self,
        consumer: &PreparedMailboxHostConsumer,
    ) -> Result<(), MailboxHostError> {
        let child = &consumer
            .credential
            .inputs
            .request
            .received
            .ready
            .input
            .clock
            .child;
        let startup = &child.launch.channel.environment.sources.startup;
        if !startup.attachment().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let inputs = consumer.dispatch_inputs()?;
        let slot = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceCompletionIncomplete)?;
            super::super::super::super::super::super::super::open(&child.slot)?;
            let slot = inputs.claim_completed(&consumer.jobs)?;
            consumer
                .check_completion_resources(inputs, &slot)
                .map_err(|error| slot.fail(error))?;
            slot.jobs
                .start_completed()
                .map_err(|error| slot.fail(native(error)))?;
            slot
        };
        // This checks actual original request/slot/budget/operator/SQL/cut;
        // the consumer's continuing source-liveness check is deliberately absent.
        consumer
            .credential
            .check_local()
            .await
            .map_err(|error| slot.fail(error))?;
        slot.jobs
            .wait_completed_source()
            .await
            .map_err(|error| slot.fail(native(error)))?;
        consumer
            .credential
            .check_local()
            .await
            .map_err(|error| slot.fail(error))?;
        {
            let _startup = startup
                .startup
                .lifecycle
                .preparing()
                .map_err(|error| slot.fail(error))?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| slot.fail(MailboxHostError::SourceCompletionIncomplete))?;
            super::super::super::super::super::super::super::open(&child.slot)
                .map_err(|error| slot.fail(error))?;
            consumer
                .check_completion_resources(inputs, &slot)
                .map_err(|error| slot.fail(error))?;
            consumer
                .check_completion_report()
                .map_err(|error| slot.fail(error))?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)
                .map_err(|error| slot.fail(error))?;
            slot.received.store(true, Ordering::Release);
        }
        Ok(())
    }
}
