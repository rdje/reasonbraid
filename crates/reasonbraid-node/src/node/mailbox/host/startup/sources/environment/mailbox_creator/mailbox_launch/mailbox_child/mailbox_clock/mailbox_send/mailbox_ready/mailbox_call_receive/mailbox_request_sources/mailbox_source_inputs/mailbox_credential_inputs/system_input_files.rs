//! System input custody tied to the original credential, Call and endpoint.
use super::mailbox_consumer::{BoundInputs, InputFilesSlot};
use super::{current, MailboxHostError, PreparedMailboxHostCredentialInputs};
use crate::node::host_admission::MailboxRequestFiles;
use crate::node::mailbox::host::startup::mailbox_operator_sources::operator_files::OperatorFiles;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl PreparedMailboxHostCredentialInputs {
    fn system_file_owners(
        &self,
    ) -> Result<(Arc<OperatorFiles>, &Arc<MailboxRequestFiles>), MailboxHostError> {
        if !matches!(self.inputs.slot.certificate.get(), Some(None)) {
            return Err(MailboxHostError::SourceInputsIncomplete);
        }
        let request = &self.inputs.request.slot;
        let files = request
            .files
            .get()
            .ok_or(MailboxHostError::RequestSourcesIncomplete)?;
        Ok((request.operator.terminal_files()?, files))
    }

    pub(super) fn check_system_resources<'slot>(
        &self,
        slot: &'slot InputFilesSlot,
    ) -> Result<&'slot Arc<BoundInputs>, MailboxHostError> {
        let held = slot
            .resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let (operator, request) = self.system_file_owners()?;
        let endpoint = self.inputs.slot.consumer_endpoint()?;
        self.slot.check()?;
        held.check_system_original(&operator, request, &endpoint)?;
        current(self.monotonic_deadline())?;
        Ok(held)
    }

    /// Retain the seven system roles using this original Call and endpoint.
    /// The claim survives cancellation. It grants no source launch or dispatch.
    pub async fn prepare_system_input_files(&self) -> Result<(), MailboxHostError> {
        self.system_file_owners()?;
        let child = &self.inputs.request.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            self.slot.check()?;
            self.inputs.slot.consumer_endpoint()?;
            self.slot
                .system_input_files
                .set(InputFilesSlot::new())
                .map_err(|_| MailboxHostError::CredentialInputsClaimed)?;
            self.slot
                .system_input_files
                .get()
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?
        };
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            self.slot.check()?;
            let (operator, request) = self.system_file_owners()?;
            let endpoint = self.inputs.slot.consumer_endpoint()?;
            let held = BoundInputs::open_system(&operator, request.clone(), endpoint)?;
            slot.resource
                .set(Arc::new(held))
                .map_err(|_| MailboxHostError::CredentialInputsClaimed)?;
        }
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::open(&child.slot)?;
            self.check_system_resources(slot)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(())
    }

    pub(super) fn held_system_input_files(&self) -> Result<&Arc<BoundInputs>, MailboxHostError> {
        let slot = self
            .slot
            .system_input_files
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        self.check_system_resources(slot)
    }

    /// Recheck retained system files, credential, original endpoint and cutoff.
    pub async fn check_system_input_files(&self) -> Result<(), MailboxHostError> {
        self.held_system_input_files()?;
        self.check_local().await?;
        self.held_system_input_files()?;
        Ok(())
    }
}
