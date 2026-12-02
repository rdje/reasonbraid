//! Actual request/budget/certificate custody; private credential lease is separate.
use super::{alias as request_alias, MailboxHostError, PreparedMailboxHostRequestSources};
use crate::node::mailbox::host::{calls::BoundCallSource, startup::StartupProfile};
use crate::PreparedMailboxHostCallSource;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_certificate;
use mailbox_certificate::HeldMailboxCertificate;
mod mailbox_source_endpoint;
pub use mailbox_source_endpoint::{
    MailboxHostSourceEndpointPhase, PreparedMailboxHostSourceEndpoint,
};
mod mailbox_credential_inputs;
pub use mailbox_credential_inputs::{
    MailboxHostCredentialInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
};

// Actual terminal call/source refs plus FD guard, never a Host backreference.
pub(super) struct InputSlot {
    budget: BoundCallSource,
    cut: Instant,
    certificate: OnceLock<Option<Arc<HeldMailboxCertificate>>>,
    body: OnceLock<Vec<u8>>,
    credential: OnceLock<Arc<mailbox_credential_inputs::CredentialSlot>>,
    endpoint: OnceLock<Arc<mailbox_source_endpoint::EndpointSlot>>,
    held: AtomicBool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostSourceInputsPhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Original received request, budget binding and selected trust source custody.
/// No Clone/serde/DATA constructor, key bytes, source-use or provider permission.
#[must_use = "retain actual request and budget guards through consumer cleanup"]
pub struct PreparedMailboxHostSourceInputs {
    request: PreparedMailboxHostRequestSources,
    slot: Arc<InputSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostSourceInputs {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(
            "PreparedMailboxHostSourceInputs { original guards; no key or source permit }",
        )
    }
}
fn alias(
    request: &PreparedMailboxHostRequestSources,
    slot: Arc<InputSlot>,
) -> PreparedMailboxHostSourceInputs {
    PreparedMailboxHostSourceInputs {
        request: request_alias(&request.received, request.slot.clone()),
        slot,
    }
}
fn current(cut: Instant) -> Result<(), MailboxHostError> {
    if Instant::now() >= cut {
        return Err(MailboxHostError::Expired);
    }
    Ok(())
}
async fn check(
    request: &PreparedMailboxHostRequestSources,
    slot: &Arc<InputSlot>,
) -> Result<(), MailboxHostError> {
    if !request
        .slot
        .inputs
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::SourceInputsIncomplete);
    }
    current(slot.cut)?;
    if slot.body.get().is_none() {
        return Err(MailboxHostError::SourceInputsIncomplete);
    }
    let startup = &request
        .received
        .ready
        .input
        .clock
        .child
        .launch
        .channel
        .environment
        .sources
        .startup;
    request.check_local().await?;
    current(slot.cut)?;
    slot.budget.check(&startup.host).await?;
    // Recheck actual request/operator/native source state after budget SQL waits.
    current(slot.cut)?;
    request.check_local().await?;
    slot.check_certificate()?;
    current(slot.cut)
}
impl PreparedMailboxHostRequestSources {
    pub fn local_source_inputs_phase(&self) -> MailboxHostSourceInputsPhase {
        match self.slot.inputs.get() {
            None => MailboxHostSourceInputsPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostSourceInputsPhase::Held,
            Some(_) => MailboxHostSourceInputsPhase::Claimed,
        }
    }
    /// Complete actual alias only; no new I/O or current permission.
    pub fn retained_source_inputs(&self) -> Option<PreparedMailboxHostSourceInputs> {
        let slot = self.slot.inputs.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Associate with this same original's actual once budget binding. No paths,
    /// bytes, limits, cut or second reservation can be supplied by the caller.
    /// Credential bytes remain unopened until full typed provider validation.
    pub async fn prepare_source_inputs(
        &self,
        binding: &PreparedMailboxHostCallSource,
    ) -> Result<PreparedMailboxHostSourceInputs, MailboxHostError> {
        let child = &self.received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let budget = binding.original_binding(&startup.host)?; // Foreign refuses before either claim.
        let slot = Arc::new(InputSlot {
            cut: self.monotonic_deadline().min(budget.cut()),
            budget,
            certificate: OnceLock::new(),
            body: OnceLock::new(),
            credential: OnceLock::new(),
            endpoint: OnceLock::new(),
            held: AtomicBool::new(false),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceInputsIncomplete)?;
            super::super::open(&child.slot)?;
            self.slot
                .inputs
                .set(slot.clone())
                .map_err(|_| MailboxHostError::SourceInputsClaimed)?;
            slot.budget.claim()?;
        }
        current(slot.cut)?;
        self.check_local().await?;
        slot.budget.check(&startup.host).await?;
        current(slot.cut)?;
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceInputsIncomplete)?;
            super::super::open(&child.slot)?;
            current(slot.cut)?;
            if !slot.budget.permits(
                self.request_bytes() as u64,
                self.received.data().output_tokens(),
            ) {
                return Err(MailboxHostError::CallCapacity);
            }
            let (_, model) = self.slot.operator.request_settings()?;
            let body = self
                .slot
                .files
                .get()
                .ok_or(MailboxHostError::RequestSourcesIncomplete)?
                .validate_provider_body(
                    &startup.host.context.run,
                    model,
                    self.received.data().output_tokens(),
                )
                .map_err(MailboxHostError::Source)?;
            slot.body
                .set(body)
                .map_err(|_| MailboxHostError::SourceInputsIncomplete)?;
            current(slot.cut)?;
            let profile = startup
                .startup
                .profile
                .get()
                .ok_or(MailboxHostError::StartupIncomplete)?;
            let certificate = match profile {
                StartupProfile::Fixture(held) => {
                    let (attempts, key_path) = self.slot.operator.certificate_references()?;
                    Some(Arc::new(
                        HeldMailboxCertificate::open(
                            held.profile().certificate(),
                            attempts,
                            key_path,
                        )
                        .map_err(MailboxHostError::Source)?,
                    ))
                }
                StartupProfile::System(_) => None,
            };
            slot.certificate
                .set(certificate)
                .map_err(|_| MailboxHostError::SourceInputsIncomplete)?;
        }
        check(self, &slot).await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceInputsIncomplete)?;
            super::super::open(&child.slot)?;
            slot.check_certificate()?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(slot.cut)?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostSourceInputs {
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceInputsIncomplete);
        }
        check(&self.request, &self.slot).await
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.slot.cut
    }
    pub fn is_same_source_inputs(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub(in crate::node::mailbox::host) fn system_trust(&self) -> bool {
        matches!(self.slot.certificate.get(), Some(None))
    }

    /// Fixture certificate extent DATA. System input custody returns zero.
    pub fn certificate_bytes(&self) -> usize {
        self.slot
            .certificate
            .get()
            .expect("sealed original trust selection")
            .as_ref()
            .map_or(0, |certificate| certificate.len())
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.request.finish_child_cleanup().await
    }
}

impl InputSlot {
    fn check_certificate(&self) -> Result<(), MailboxHostError> {
        if let Some(certificate) = self
            .certificate
            .get()
            .ok_or(MailboxHostError::SourceInputsIncomplete)?
        {
            certificate.check().map_err(MailboxHostError::Source)?;
        }
        Ok(())
    }

    fn fixture_certificate(&self) -> Result<&Arc<HeldMailboxCertificate>, MailboxHostError> {
        self.certificate
            .get()
            .and_then(Option::as_ref)
            .ok_or(MailboxHostError::SourceInputsIncomplete)
    }

    pub(super) fn stop_source_jobs(&self) -> Result<(), std::sync::Arc<std::io::Error>> {
        self.credential
            .get()
            .map_or(Ok(()), |slot| slot.stop_source_jobs())
    }
    pub(super) async fn join_source_jobs(&self) -> Result<(), std::sync::Arc<std::io::Error>> {
        match self.credential.get() {
            Some(slot) => slot.join_source_jobs().await,
            None => Ok(()),
        }
    }
    pub(super) fn credential_cleanup_joined(&self) -> bool {
        self.credential
            .get()
            .is_none_or(|slot| slot.cleanup_joined())
    }
    pub(super) fn source_jobs_joined(&self) -> bool {
        self.credential
            .get()
            .is_none_or(|slot| slot.source_jobs_joined())
    }
    pub(super) fn close_credentials(&self) -> std::io::Result<()> {
        match self.credential.get() {
            Some(slot) => slot.close(),
            None => Ok(()),
        }
    }
}
