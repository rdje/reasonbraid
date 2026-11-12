//! Retained work certificate bound to the actual selected original source.
use super::super::super::mailbox_certificate::HeldMailboxCertificate;
use super::{check_started, MailboxHostError, PreparedMailboxHostConsumer};
use crate::node::host_admission::{MailboxRequestFiles, MailboxWorkCertificate};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

pub(super) mod input_files;

pub(in super::super) struct CertificateSlot {
    inputs: OnceLock<Arc<input_files::InputFilesSlot>>,
    resource: OnceLock<Arc<BoundCertificate>>,
    held: AtomicBool,
}
struct BoundCertificate {
    original: Arc<HeldMailboxCertificate>,
    work: Arc<MailboxWorkCertificate>,
}
impl BoundCertificate {
    fn open(
        original: Arc<HeldMailboxCertificate>,
        request: &Arc<MailboxRequestFiles>,
    ) -> Result<Self, MailboxHostError> {
        original.check().map_err(MailboxHostError::Source)?;
        let work = request
            .bind_certificate(original.bytes())
            .map_err(MailboxHostError::Source)?;
        let held = Self {
            original,
            work: Arc::new(work),
        };
        held.check()?;
        Ok(held)
    }
    fn check(&self) -> Result<(), MailboxHostError> {
        self.original.check().map_err(MailboxHostError::Source)?;
        self.work.check().map_err(MailboxHostError::Source)?;
        self.original.check().map_err(MailboxHostError::Source)
    }
    fn check_original(
        &self,
        original: &Arc<HeldMailboxCertificate>,
        request: &Arc<MailboxRequestFiles>,
    ) -> Result<(), MailboxHostError> {
        if !Arc::ptr_eq(&self.original, original) || !self.work.is_same_request(request) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        self.check()
    }
}
impl PreparedMailboxHostConsumer {
    /// Bind the existing fixed private work/certificate.pem to this original's
    /// selected certificate. Claim before SQL; no caller path/bytes/FD or copy.
    pub async fn bind_work_certificate(&self) -> Result<(), MailboxHostError> {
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
        let slot = Arc::new(CertificateSlot {
            inputs: OnceLock::new(),
            resource: OnceLock::new(),
            held: AtomicBool::new(false),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::open(&child.slot)?;
            check_started(&self.credential, &self.jobs)?;
            self.jobs.check_preparation().map_err(super::native)?;
            if !self
                .credential
                .slot
                .consumer_preparation_held
                .load(Ordering::Acquire)
            {
                return Err(MailboxHostError::CredentialInputsIncomplete);
            }
            self.credential
                .slot
                .consumer_certificate
                .set(slot.clone())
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
            super::super::super::super::super::open(&child.slot)?;
            check_started(&self.credential, &self.jobs)?;
            let original = self
                .credential
                .inputs
                .slot
                .certificate
                .get()
                .ok_or(MailboxHostError::SourceInputsIncomplete)?;
            let request = self
                .credential
                .inputs
                .request
                .slot
                .files
                .get()
                .ok_or(MailboxHostError::RequestSourcesIncomplete)?;
            slot.resource
                .set(Arc::new(BoundCertificate::open(original.clone(), request)?))
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
        }
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CredentialInputsIncomplete)?;
            super::super::super::super::super::open(&child.slot)?;
            check_started(&self.credential, &self.jobs)?;
            slot.resource
                .get()
                .ok_or(MailboxHostError::CredentialInputsIncomplete)?
                .check()?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            super::super::current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(())
    }
    pub async fn check_work_certificate(&self) -> Result<(), MailboxHostError> {
        self.check_local().await?;
        let slot = self
            .credential
            .slot
            .consumer_certificate
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?;
        slot.resource
            .get()
            .ok_or(MailboxHostError::CredentialInputsIncomplete)?
            .check_original(
                self.credential
                    .inputs
                    .slot
                    .certificate
                    .get()
                    .ok_or(MailboxHostError::SourceInputsIncomplete)?,
                self.credential
                    .inputs
                    .request
                    .slot
                    .files
                    .get()
                    .ok_or(MailboxHostError::RequestSourcesIncomplete)?,
            )
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests;
