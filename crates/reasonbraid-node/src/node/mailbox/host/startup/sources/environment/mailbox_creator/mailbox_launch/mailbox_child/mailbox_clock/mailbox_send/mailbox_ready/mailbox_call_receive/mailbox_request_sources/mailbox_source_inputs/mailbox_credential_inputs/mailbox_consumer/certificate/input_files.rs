//! Original consumer claim for terminal files; no received rights or source grant.
use super::{
    Arc, AtomicBool, BoundCertificate, CertificateSlot, MailboxHostError, OnceLock, Ordering,
    PreparedMailboxHostConsumer,
};
use crate::node::host_admission::MailboxRequestFiles;
use crate::node::mailbox::host::startup::mailbox_operator_sources::operator_files::{
    input_files::MailboxInputFiles, OperatorFiles,
};

pub(super) struct InputFilesSlot {
    resource: OnceLock<Arc<BoundInputs>>,
    dispatch: OnceLock<Arc<dispatch::DispatchSlot>>,
    completed: OnceLock<Arc<completed::CompletionSlot>>,
    worker: OnceLock<Arc<worker_completion::WorkerCompletionSlot>>,
    ready_held: AtomicBool,
    held: AtomicBool,
}
pub(in super::super::super) struct BoundInputs {
    certificate: Arc<BoundCertificate>,
    physical: MailboxInputFiles,
}
impl BoundInputs {
    fn open(
        certificate: Arc<BoundCertificate>,
        operator: Arc<OperatorFiles>,
        request: Arc<MailboxRequestFiles>,
    ) -> Result<Self, MailboxHostError> {
        certificate.check()?;
        let physical = operator
            .bind_input_files(request, certificate.work.clone())
            .map_err(MailboxHostError::Source)?;
        let held = Self {
            certificate,
            physical,
        };
        held.check()?;
        Ok(held)
    }
    pub(in super::super::super) fn check(&self) -> Result<(), MailboxHostError> {
        self.certificate.check()?;
        self.physical.check().map_err(MailboxHostError::Source)?;
        self.certificate.check()
    }
    fn check_original(
        &self,
        certificate: &Arc<BoundCertificate>,
        operator: &Arc<OperatorFiles>,
        request: &Arc<MailboxRequestFiles>,
    ) -> Result<(), MailboxHostError> {
        if !Arc::ptr_eq(&self.certificate, certificate) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        self.physical
            .check_original(operator, request, &certificate.work)
            .map_err(MailboxHostError::Source)?;
        self.check()
    }
}
impl PreparedMailboxHostConsumer {
    fn input_certificate(&self) -> Result<&Arc<CertificateSlot>, MailboxHostError> {
        self.credential
            .slot
            .consumer_certificate
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)
    }
    fn check_input_bindings(&self, slot: &Arc<InputFilesSlot>) -> Result<(), MailboxHostError> {
        let certificate = self.input_certificate()?;
        if !certificate
            .inputs
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, slot))
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let request = self
            .credential
            .inputs
            .request
            .slot
            .files
            .get()
            .ok_or(MailboxHostError::RequestSourcesIncomplete)?;
        let operator = self
            .credential
            .inputs
            .request
            .slot
            .operator
            .terminal_files()?;
        certificate
            .resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check_original(
                self.credential
                    .inputs
                    .slot
                    .certificate
                    .get()
                    .ok_or(MailboxHostError::SourceInputsIncomplete)?,
                request,
            )?;
        slot.resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check_original(
                certificate
                    .resource
                    .get()
                    .ok_or(MailboxHostError::CredentialInputsIncomplete)?,
                &operator,
                request,
            )?;
        Ok(())
    }
    fn check_input_resources(&self, slot: &Arc<InputFilesSlot>) -> Result<(), MailboxHostError> {
        self.check_input_bindings(slot)?;
        super::super::check_started(&self.credential, &self.jobs)?;
        super::super::super::current(self.monotonic_deadline())
    }
    /// Claim the original eight-file set before SQL, deriving every owner from
    /// this same retained consumer. Constructed files stay root-retained across
    /// cancellation. This neither sends nor receives leases and grants no use.
    pub async fn prepare_input_files(&self) -> Result<(), MailboxHostError> {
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
        let slot = Arc::new(InputFilesSlot {
            resource: OnceLock::new(),
            dispatch: OnceLock::new(),
            completed: OnceLock::new(),
            worker: OnceLock::new(),
            held: AtomicBool::new(false),
            ready_held: AtomicBool::new(false),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::super::open(&child.slot)?;
            super::super::check_started(&self.credential, &self.jobs)?;
            self.input_certificate()?
                .inputs
                .set(slot.clone())
                .map_err(|_| MailboxHostError::CredentialInputsClaimed)?;
        }
        self.check_work_certificate().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::super::open(&child.slot)?;
            super::super::check_started(&self.credential, &self.jobs)?;
            let certificate = self
                .input_certificate()?
                .resource
                .get()
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?
                .clone();
            let request = self
                .credential
                .inputs
                .request
                .slot
                .files
                .get()
                .ok_or(MailboxHostError::RequestSourcesIncomplete)?
                .clone();
            let operator = self
                .credential
                .inputs
                .request
                .slot
                .operator
                .terminal_files()?;
            slot.resource
                .set(Arc::new(BoundInputs::open(certificate, operator, request)?))
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        }
        self.check_work_certificate().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::super::open(&child.slot)?;
            super::super::check_started(&self.credential, &self.jobs)?;
            self.check_input_resources(&slot)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            super::super::super::current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(())
    }
    /// Check actual completed original custody after current original SQL checks;
    /// metadata or readiness DATA cannot construct or complete this claim.
    pub async fn check_input_files(&self) -> Result<(), MailboxHostError> {
        self.check_work_certificate().await?;
        let slot = self
            .input_certificate()?
            .inputs
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        self.check_input_resources(slot)
    }
}
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests;

mod completed;
mod dispatch;
mod ready;
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod source_fixture;
mod worker_completion;
#[cfg(test)]
impl BoundInputs {
    pub(in super::super::super) fn physical_for_control(
    ) -> (reasonbraid_core::fixture::Fixture, Arc<Self>) {
        let (fixture, operator, request, certificate) = tests::setup();
        (
            fixture,
            Arc::new(Self::open(certificate, operator, request).unwrap()),
        )
    }
}
