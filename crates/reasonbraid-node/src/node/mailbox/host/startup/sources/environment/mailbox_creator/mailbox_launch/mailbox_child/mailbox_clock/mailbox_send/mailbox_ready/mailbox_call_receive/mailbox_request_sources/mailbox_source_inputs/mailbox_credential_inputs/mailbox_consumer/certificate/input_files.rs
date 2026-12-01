//! Original consumer claim for terminal files; no received rights or source grant.
use super::{
    Arc, AtomicBool, BoundCertificate, CertificateSlot, MailboxHostError, OnceLock, Ordering,
    PreparedMailboxHostConsumer,
};
use crate::node::host_admission::{MailboxRequestFiles, MailboxSourceEndpoint};
use crate::node::mailbox::host::startup::mailbox_operator_sources::operator_files::{
    input_files::MailboxInputFiles, OperatorFiles,
};

pub(in super::super::super) struct InputFilesSlot {
    pub(in super::super::super) resource: OnceLock<Arc<BoundInputs>>,
    dispatch: OnceLock<Arc<dispatch::DispatchSlot>>,
    completed: OnceLock<Arc<completed::CompletionSlot>>,
    worker: OnceLock<Arc<worker_completion::WorkerCompletionSlot>>,
    ready_held: AtomicBool,
    pub(in super::super::super) held: AtomicBool,
}

impl InputFilesSlot {
    pub(in super::super::super) fn new() -> Arc<Self> {
        Arc::new(Self {
            resource: OnceLock::new(),
            dispatch: OnceLock::new(),
            completed: OnceLock::new(),
            worker: OnceLock::new(),
            ready_held: AtomicBool::new(false),
            held: AtomicBool::new(false),
        })
    }
}

/// Terminal files and trust custody shared by the same native Ready job.
pub(in super::super::super) struct BoundInputs {
    trust: BoundTrust,
    physical: MailboxInputFiles,
}

enum BoundTrust {
    Fixture(Arc<BoundCertificate>),
    System(Arc<MailboxSourceEndpoint>),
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
            trust: BoundTrust::Fixture(certificate),
            physical,
        };
        held.check()?;
        Ok(held)
    }
    pub(in super::super::super) fn open_system(
        operator: &Arc<OperatorFiles>,
        request: Arc<MailboxRequestFiles>,
        endpoint: Arc<MailboxSourceEndpoint>,
    ) -> Result<Self, MailboxHostError> {
        let held = Self {
            trust: BoundTrust::System(endpoint),
            physical: operator
                .bind_system_input_files(request)
                .map_err(MailboxHostError::Source)?,
        };
        held.check()?;
        Ok(held)
    }

    pub(in super::super::super) fn check(&self) -> Result<(), MailboxHostError> {
        match &self.trust {
            BoundTrust::Fixture(certificate) => {
                certificate.check()?;
                self.physical.check().map_err(MailboxHostError::Source)?;
                certificate.check()
            }
            BoundTrust::System(endpoint) => {
                endpoint.check().map_err(MailboxHostError::Source)?;
                self.physical.check().map_err(MailboxHostError::Source)?;
                endpoint.check().map_err(MailboxHostError::Source)
            }
        }
    }

    pub(in super::super::super) fn check_system_original(
        &self,
        operator: &Arc<OperatorFiles>,
        request: &Arc<MailboxRequestFiles>,
        endpoint: &Arc<MailboxSourceEndpoint>,
    ) -> Result<(), MailboxHostError> {
        if !matches!(&self.trust, BoundTrust::System(held) if Arc::ptr_eq(held, endpoint)) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        self.physical
            .check_system_original(operator, request)
            .map_err(MailboxHostError::Source)?;
        endpoint.check().map_err(MailboxHostError::Source)
    }

    fn check_original(
        &self,
        certificate: &Arc<BoundCertificate>,
        operator: &Arc<OperatorFiles>,
        request: &Arc<MailboxRequestFiles>,
    ) -> Result<(), MailboxHostError> {
        if !matches!(&self.trust, BoundTrust::Fixture(held) if Arc::ptr_eq(held, certificate)) {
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
    fn system_inputs(&self) -> bool {
        matches!(self.credential.inputs.slot.certificate.get(), Some(None))
    }

    fn input_files_claim(&self) -> Result<&OnceLock<Arc<InputFilesSlot>>, MailboxHostError> {
        if self.system_inputs() {
            Ok(&self.credential.slot.system_input_files)
        } else {
            Ok(&self.input_certificate()?.inputs)
        }
    }

    fn held_input_files(&self) -> Result<&Arc<InputFilesSlot>, MailboxHostError> {
        self.input_files_claim()?
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)
    }

    fn check_input_bindings(&self, slot: &Arc<InputFilesSlot>) -> Result<(), MailboxHostError> {
        if !self
            .input_files_claim()?
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, slot))
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if self.system_inputs() {
            self.credential.check_system_resources(slot)?;
            return Ok(());
        }
        let certificate = self.input_certificate()?;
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
            .check_original(self.credential.inputs.slot.fixture_certificate()?, request)?;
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
        let slot = InputFilesSlot::new();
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
        if self.system_inputs() {
            self.check_local().await?;
        } else {
            self.check_work_certificate().await?;
        }
        self.check_input_resources(self.held_input_files()?)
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
