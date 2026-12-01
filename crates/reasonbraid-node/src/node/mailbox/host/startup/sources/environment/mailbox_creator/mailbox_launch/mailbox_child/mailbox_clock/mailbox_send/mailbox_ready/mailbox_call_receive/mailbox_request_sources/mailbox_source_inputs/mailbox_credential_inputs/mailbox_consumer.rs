//! Original credential-bound consumer. Native jobs capture terminal guards only.
use super::mailbox_source_jobs::MailboxSourceJobs;
use super::{alias, current, MailboxHostError, PreparedMailboxHostCredentialInputs, WorkerSources};
use crate::node::host_admission::MailboxSourceEnvironment;
use std::io;
use std::sync::atomic::Ordering;
use std::sync::Arc;
pub(super) mod certificate;
pub(super) use certificate::input_files::{BoundInputs, InputFilesSlot};
pub(super) mod preparation;

/// Original inputs plus the actual retained source job. No Clone/serde, DATA
/// constructor, raw key/FD/Child getter, clock acceptance or source-use grant.
#[must_use = "retain original source consumer through coordinated root cleanup"]
pub struct PreparedMailboxHostConsumer {
    credential: PreparedMailboxHostCredentialInputs,
    jobs: Arc<MailboxSourceJobs>,
}
impl std::fmt::Debug for PreparedMailboxHostConsumer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedMailboxHostConsumer { original retained source; redacted }")
    }
}
fn native(error: Arc<io::Error>) -> MailboxHostError {
    MailboxHostError::Source(io::Error::new(error.kind(), error))
}
fn original_resources(
    credential: &PreparedMailboxHostCredentialInputs,
) -> Result<(&Arc<WorkerSources>, &Arc<MailboxSourceEnvironment>), MailboxHostError> {
    let sources = credential
        .slot
        .consumer_sources
        .get()
        .filter(|slot| slot.held.load(Ordering::Acquire))
        .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
    let environment = sources
        .environment
        .get()
        .filter(|slot| slot.held.load(Ordering::Acquire))
        .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
    Ok((
        sources
            .files
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?,
        environment
            .resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?,
    ))
}
fn check_resources(
    credential: &PreparedMailboxHostCredentialInputs,
    jobs: &Arc<MailboxSourceJobs>,
) -> Result<(), MailboxHostError> {
    let (files, environment) = original_resources(credential)?;
    if matches!(credential.inputs.slot.certificate.get(), Some(None)) {
        credential.held_system_input_files()?;
    }
    let endpoint = credential.inputs.slot.consumer_endpoint()?;
    credential
        .slot
        .source_jobs
        .check_actual(&credential.slot.files, jobs)
        .map_err(native)?;
    jobs.check_bindings(environment, &endpoint, files, &credential.slot.files)
        .map_err(MailboxHostError::Source)?;
    current(credential.monotonic_deadline())
}
fn check_started(
    credential: &PreparedMailboxHostCredentialInputs,
    jobs: &Arc<MailboxSourceJobs>,
) -> Result<(), MailboxHostError> {
    check_resources(credential, jobs)?;
    jobs.process()
        .check_started()
        .map_err(MailboxHostError::Source)
}
fn consumer_alias(
    credential: &PreparedMailboxHostCredentialInputs,
    jobs: Arc<MailboxSourceJobs>,
) -> PreparedMailboxHostConsumer {
    PreparedMailboxHostConsumer {
        credential: alias(&credential.inputs, credential.slot.clone()),
        jobs,
    }
}
#[cfg(test)]
impl PreparedMailboxHostConsumer {
    /// Another actual sent input is not this original clock's input owner.
    pub(in crate::node::mailbox) async fn assert_completed_input_owner_refused_for_test(
        &self,
        other: &crate::PreparedMailboxHostReady,
    ) {
        other.input.check_local().await.unwrap();
        let original = &self.credential.inputs.request.received.ready.input;
        assert!(!original.is_same_input(&other.input));
        let mut mismatched = consumer_alias(&self.credential, self.jobs.clone());
        let probe = &mut mismatched.credential.inputs.request.received.ready.input;
        probe.slot = other.input.slot.clone();
        assert!(Arc::ptr_eq(&probe.clock.slot, &original.clock.slot));
        assert!(probe.is_same_input(&other.input));
        assert_eq!(probe.monotonic_deadline(), original.monotonic_deadline());
        assert!(
            matches!(
                probe.check_local().await,
                Err(MailboxHostError::InputIncomplete)
            ),
            "the mixed input itself must refuse its original clock association"
        );
        assert!(self
            .credential
            .inputs
            .request
            .received
            .is_same_received_call(&mismatched.credential.inputs.request.received));
        assert!(Arc::ptr_eq(&self.jobs, &mismatched.jobs));
        let report = self.source_completion_response_data().unwrap();
        let usage = self.source_completion_usage_data().unwrap();
        let answer = self.worker_completion_answer_data().unwrap();
        for result in [
            mismatched.check_source_completion().await,
            mismatched.check_worker_completion().await,
        ] {
            assert!(
                matches!(result, Err(MailboxHostError::ReadyIncomplete)),
                "current completion must refuse the earlier Ready/input association: {result:?}"
            );
        }
        assert_eq!(mismatched.source_completion_response_data(), Some(report));
        assert_eq!(mismatched.source_completion_usage_data(), Some(usage));
        assert!(std::ptr::eq(
            mismatched.worker_completion_answer_data().unwrap(),
            answer
        ));
        assert!(mismatched.source_completion_failure().is_none());
        assert!(mismatched.worker_completion_failure().is_none());
    }

    /// Fixed negative probe of existing actual owners only. No supplied owner,
    /// index, path, callback or replacement slot; original registry is untouched.
    pub(in crate::node::mailbox) async fn assert_completed_call_index_refused_for_test(&self) {
        let mut mismatched = consumer_alias(&self.credential, self.jobs.clone());
        let original = &self.credential.inputs.request.received;
        let probe = &mut mismatched.credential.inputs.request.received;
        assert_eq!(original.sequence, 1);
        assert_eq!(original.data().sequence(), 1);
        assert!(original.is_same_received_call(probe));
        assert!(std::ptr::eq(original.data(), probe.data()));
        probe.sequence = 2;
        assert_eq!(
            probe.data().sequence(),
            1,
            "actual decoded DATA is untouched"
        );
        assert_eq!(probe.monotonic_deadline(), original.monotonic_deadline());
        assert!(Arc::ptr_eq(&self.jobs, &mismatched.jobs));
        let report = self.source_completion_response_data().unwrap();
        let usage = self.source_completion_usage_data().unwrap();
        let answer = self.worker_completion_answer_data().unwrap();
        for result in [
            mismatched.check_source_completion().await,
            mismatched.check_worker_completion().await,
        ] {
            assert!(
                matches!(result, Err(MailboxHostError::CallReceiveIncomplete)),
                "wrong original Call index must refuse: {result:?}"
            );
        }
        assert_eq!(mismatched.source_completion_response_data(), Some(report));
        assert_eq!(mismatched.source_completion_usage_data(), Some(usage));
        assert!(std::ptr::eq(
            mismatched.worker_completion_answer_data().unwrap(),
            answer
        ));
        assert!(mismatched.source_completion_failure().is_none());
        assert!(mismatched.worker_completion_failure().is_none());
    }
}

impl PreparedMailboxHostCredentialInputs {
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_no_native_consumer_for_test(&self) {
        assert!(self.slot.source_jobs.retained_for_control().is_none());
    }
    /// Derive this original input slot's fixed builder/files/key/endpoint/cut.
    /// Claim before SQL waits and retain actual jobs before start/observation.
    /// Cancellation leaves the same unreissuable claim/jobs for root cleanup.
    pub async fn prepare_consumer(&self) -> Result<PreparedMailboxHostConsumer, MailboxHostError> {
        self.inputs.slot.fixture_certificate()?;
        self.start_original_consumer().await
    }

    /// Launch the same fixed consumer with the original protected system files.
    /// Source readiness and dispatch remain separate original operations.
    pub async fn prepare_system_consumer(
        &self,
    ) -> Result<PreparedMailboxHostConsumer, MailboxHostError> {
        if !matches!(self.inputs.slot.certificate.get(), Some(None)) {
            return Err(MailboxHostError::SourceInputsIncomplete);
        }
        self.held_system_input_files()?;
        self.start_original_consumer().await
    }

    async fn start_original_consumer(
        &self,
    ) -> Result<PreparedMailboxHostConsumer, MailboxHostError> {
        let child = &self.inputs.request.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let claim = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            if !self.slot.held.load(Ordering::Acquire) {
                return Err(MailboxHostError::CredentialInputsIncomplete);
            }
            original_resources(self)?;
            self.inputs.slot.consumer_endpoint()?;
            self.slot
                .source_jobs
                .check_key(&self.slot.files)
                .map_err(native)?;
            self.slot.source_jobs.claim().map_err(native)?
        };
        self.check_consumer_environment().await?; // Untouched actual builder, original SQL/cut checks.
        let jobs = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            self.slot.check()?;
            let (files, environment) = original_resources(self)?;
            environment.check().map_err(MailboxHostError::Source)?;
            let endpoint = self.inputs.slot.consumer_endpoint()?;
            let prepared = self
                .slot
                .consumer_sources
                .get()
                .and_then(|sources| sources.environment.get())
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
            let builder = prepared
                .command
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?
                .take()
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
            let jobs = claim
                .prepare(builder, endpoint, files.clone())
                .map_err(native)?;
            check_resources(self, &jobs)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            jobs.start().map_err(native)?; // Actual handle retained before gates release/caller await.
            jobs
        };
        jobs.wait_start().await.map_err(native)?;
        check_started(self, &jobs)?;
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            check_started(self, &jobs)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            self.slot.consumer_held.store(true, Ordering::Release);
        }
        Ok(consumer_alias(self, jobs))
    }
    /// Alias only a completed original constructor, including a later closed
    /// consumer. Retained custody is not continuing permission/current liveness.
    pub fn retained_consumer(&self) -> Option<PreparedMailboxHostConsumer> {
        if !self.slot.consumer_held.load(Ordering::Acquire) {
            return None;
        }
        Some(consumer_alias(self, self.slot.source_jobs.retained()?))
    }
}
impl PreparedMailboxHostConsumer {
    /// Receive the actual source clock once. Register its native reader before
    /// SQL/caller waits; only actual read/join plus current original checks
    /// complete this stage. No frame, clock flag, deadline or use grant supplied.
    pub async fn receive_clock(&self) -> Result<(), MailboxHostError> {
        let child = &self
            .credential
            .inputs
            .request
            .received
            .ready
            .input
            .clock
            .child;
        let startup = &child.launch.channel.environment.sources.startup;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            if !self.credential.slot.consumer_held.load(Ordering::Acquire) {
                return Err(MailboxHostError::CredentialInputsIncomplete);
            }
            check_started(&self.credential, &self.jobs)?;
            self.jobs.start_clock().map_err(native)?;
        }
        self.check_local().await?;
        self.jobs.wait_clock().await.map_err(native)?;
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            check_started(&self.credential, &self.jobs)?;
            self.jobs.check_clock().map_err(native)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            self.credential
                .slot
                .consumer_clock_held
                .store(true, Ordering::Release);
        }
        Ok(())
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.credential.slot.consumer_held.load(Ordering::Acquire) {
            return Err(MailboxHostError::CredentialInputsIncomplete);
        }
        check_started(&self.credential, &self.jobs)?;
        self.credential.check_local().await?;
        check_started(&self.credential, &self.jobs)
    }
    pub fn monotonic_deadline(&self) -> std::time::Instant {
        self.credential.monotonic_deadline()
    }
    pub fn is_same_consumer(&self, other: &Self) -> bool {
        self.credential.is_same_credential_inputs(&other.credential)
            && Arc::ptr_eq(&self.jobs, &other.jobs)
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_no_dispatch_for_test(&self) {
        self.jobs.assert_no_dispatch_for_control();
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn pause_dispatch_for_test(
        &self,
        before_write: bool,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        self.jobs
            .pause_dispatch_for_control(before_write, entered, release);
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_dispatch_refused_for_test(&self) {
        assert!(self.jobs.dispatch_joined_for_control());
        assert!(!self.jobs.process().dispatch_written());
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn dispatch_cleanup_retained_for_test(&self) -> bool {
        let writer_pending = !self.jobs.dispatch_joined_for_control();
        let source_joined = self.jobs.source_and_drain_joined_for_control();
        let refused = matches!(self.credential.slot.close(),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock);
        writer_pending
            && source_joined
            && refused
            && self
                .credential
                .slot
                .files
                .storage_retained_after_loan_for_control()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_native_dispatch_written_for_test(&self) {
        self.jobs.assert_dispatch_published_for_control();
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn native_dispatch_pending_write_for_test(&self) -> bool {
        !self.jobs.dispatch_joined_for_control() && self.jobs.process().dispatch_written()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn pause_source_completion_for_test(
        &self,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        self.jobs.pause_completed_for_control(entered, release);
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn source_completion_pending_for_test(&self) -> bool {
        !self.jobs.completed_joined_for_control()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn source_completion_cleanup_retained_for_test(&self) -> bool {
        !self.jobs.completed_joined_for_control()
            && self.jobs.source_and_drain_joined_for_control()
            && matches!(self.credential.slot.close(), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
            && self
                .credential
                .slot
                .files
                .storage_retained_after_loan_for_control()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn source_native_failure_for_test(
        &self,
    ) -> Option<Arc<io::Error>> {
        self.jobs.process().first_error()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn source_exit_for_test(&self) -> Option<i32> {
        self.jobs.process().joined_status().flatten()?.code()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn pause_worker_terminal_for_test(
        &self,
        entered: std::sync::mpsc::SyncSender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        self.credential
            .inputs
            .request
            .received
            .pause_worker_terminal_for_test(entered, release);
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn worker_terminal_pending_for_test(&self) -> bool {
        self.credential
            .inputs
            .request
            .received
            .worker_terminal_pending_for_test()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_worker_terminal_data_for_test(&self, expected: &str) {
        self.credential
            .inputs
            .request
            .received
            .assert_worker_terminal_data_for_test(expected);
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn worker_terminal_cleanup_retained_for_test(&self) -> bool {
        let received = &self.credential.inputs.request.received;
        if !received.worker_terminal_pending_for_test()
            || !received.worker_terminal_child_waited_for_test()
        {
            return false;
        }
        matches!(self.credential.slot.close(),Err(error) if error.kind()==io::ErrorKind::WouldBlock)
            && self
                .credential
                .slot
                .files
                .storage_retained_after_loan_for_control()
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) async fn assert_no_next_call_after_terminal_for_test(&self) {
        assert!(matches!(
            self.credential
                .inputs
                .request
                .received
                .ready
                .receive_call()
                .await,
            Err(MailboxHostError::CallReceiveClaimed)
        ));
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_physical_source_report_for_test(
        &self,
        expected: (u64, Option<u64>, Option<u64>),
        response: (u64, &str),
    ) {
        let data = self
            .jobs
            .process()
            .completed_data()
            .expect("actual physical source report");
        assert_eq!(
            (data.calls(), data.input_tokens(), data.output_tokens()),
            expected
        );
        assert_eq!((data.response_bytes(), data.response_sha256()), response);
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn assert_stopped_native_jobs_for_test(&self, expected_exit: i32) {
        assert!(self.jobs.cleanup_joined());
        assert!(self.jobs.source_and_drain_joined_for_control());
        let status = self
            .jobs
            .process()
            .joined_status()
            .flatten()
            .expect("actual source direct wait consumed");
        assert_eq!(
            status.code(),
            Some(expected_exit),
            "actual source direct wait"
        );
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.credential.finish_child_cleanup().await
    }
}
