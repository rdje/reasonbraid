//! Original no-argument Ready receive. DATA and phase cannot grant source use.
use super::*;
impl PreparedMailboxHostConsumer {
    /// Retain actual native reader and terminal inputs before SQL/caller waits.
    /// Canceling the observer leaves the same root-owned reader, files and
    /// eventual first outcome. No supplied Ready, labels, FD or cut accepted.
    pub async fn receive_ready(&self) -> Result<(), MailboxHostError> {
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
        let slot = self
            .input_certificate()?
            .inputs
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let inputs = slot
            .resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let call = self
            .credential
            .inputs
            .request
            .received
            .data()
            .source_labels()?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::super::super::open(&child.slot)?;
            self.check_input_resources(slot)?;
            self.jobs
                .check_preparation()
                .map_err(super::super::super::native)?;
            self.jobs
                .start_ready(inputs.clone(), call.clone())
                .map_err(super::super::super::native)?;
        }
        self.check_input_files().await?;
        self.jobs
            .wait_ready()
            .await
            .map_err(super::super::super::native)?;
        self.check_input_files().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::super::super::open(&child.slot)?;
            self.check_input_resources(slot)?;
            self.jobs
                .check_ready(inputs, &call)
                .map_err(super::super::super::native)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            super::super::super::super::current(self.monotonic_deadline())?;
            slot.ready_held.store(true, Ordering::Release);
        }
        Ok(())
    }
    /// Current completed original Ready custody only; no dispatch permission.
    pub async fn check_ready(&self) -> Result<(), MailboxHostError> {
        self.check_input_files().await?;
        let slot = self
            .input_certificate()?
            .inputs
            .get()
            .filter(|slot| {
                slot.held.load(Ordering::Acquire) && slot.ready_held.load(Ordering::Acquire)
            })
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        let inputs = slot
            .resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        self.jobs
            .check_ready(
                inputs,
                &self
                    .credential
                    .inputs
                    .request
                    .received
                    .data()
                    .source_labels()?,
            )
            .map_err(super::super::super::native)?;
        self.check_input_resources(slot)
    }
}
