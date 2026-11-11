//! Actual Call/operator-bound private request custody, no source/paid grant.
use super::{alias as call_alias, open, MailboxHostError, PreparedMailboxHostReceivedCall};
use crate::node::host_admission::MailboxRequestFiles;
use crate::node::mailbox::host::startup::mailbox_operator_sources::{
    check as check_operator, OperatorSlot,
};
use crate::PreparedMailboxHostOperatorSources;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_source_inputs;
pub use mailbox_source_inputs::{
    MailboxHostCredentialInputsPhase, MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase,
    PreparedMailboxHostConsumer, PreparedMailboxHostCredentialInputs,
    PreparedMailboxHostCredentialStdin, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};

pub(super) struct RequestSlot {
    operator: Arc<OperatorSlot>,
    files: OnceLock<Arc<MailboxRequestFiles>>,
    held: AtomicBool,
    inputs: OnceLock<Arc<mailbox_source_inputs::InputSlot>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostRequestSourcesPhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Original received Call and actual selected operator/request guards. No
/// constructor from DATA/rows/files, Clone, key read or source-use permission.
#[must_use = "retain actual request/operator custody through consumer cleanup"]
pub struct PreparedMailboxHostRequestSources {
    received: PreparedMailboxHostReceivedCall,
    slot: Arc<RequestSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostRequestSources {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(
            "PreparedMailboxHostRequestSources { original files; no key or source permit }",
        )
    }
}
fn alias(
    received: &PreparedMailboxHostReceivedCall,
    slot: Arc<RequestSlot>,
) -> PreparedMailboxHostRequestSources {
    PreparedMailboxHostRequestSources {
        received: call_alias(&received.ready, received.slot.clone(), received.sequence),
        slot,
    }
}
async fn check(
    received: &PreparedMailboxHostReceivedCall,
    slot: &Arc<RequestSlot>,
) -> Result<(), MailboxHostError> {
    if !received
        .slot
        .request
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::RequestSourcesIncomplete);
    }
    let startup = &received
        .ready
        .input
        .clock
        .child
        .launch
        .channel
        .environment
        .sources
        .startup;
    let files = slot
        .files
        .get()
        .ok_or(MailboxHostError::RequestSourcesIncomplete)?;
    startup
        .startup
        .check_source_and_cut(&startup.host.context)?;
    files.check().map_err(MailboxHostError::Source)?;
    received.check_local().await?;
    check_operator(startup, &slot.operator).await?;
    files.check().map_err(MailboxHostError::Source)?;
    startup.startup.check_source_and_cut(&startup.host.context)
}
impl PreparedMailboxHostReceivedCall {
    pub fn local_request_sources_phase(&self) -> MailboxHostRequestSourcesPhase {
        match self.slot.request.get() {
            None => MailboxHostRequestSourcesPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostRequestSourcesPhase::Held,
            Some(_) => MailboxHostRequestSourcesPhase::Claimed,
        }
    }
    /// Alias a complete retained actual request; no current check or new open.
    pub fn retained_request_sources(&self) -> Option<PreparedMailboxHostRequestSources> {
        let slot = self.slot.request.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before waits, accepting only a same-original operator owner. Derive
    /// permitted attempts/work/body/caps/run from actual retained owners/receipt;
    /// no caller paths, descriptors, input bytes, profiles or clocks are accepted.
    pub async fn prepare_request_sources(
        &self,
        operator: &PreparedMailboxHostOperatorSources,
    ) -> Result<PreparedMailboxHostRequestSources, MailboxHostError> {
        let child = &self.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = Arc::new(RequestSlot {
            operator: operator.source_slot(startup)?,
            files: OnceLock::new(),
            held: AtomicBool::new(false),
            inputs: OnceLock::new(),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::RequestSourcesIncomplete)?;
            open(&child.slot)?;
            self.slot
                .request
                .set(slot.clone())
                .map_err(|_| MailboxHostError::RequestSourcesClaimed)?;
        }
        self.check_local().await?;
        operator.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::RequestSourcesIncomplete)?;
            open(&child.slot)?;
            let (attempts, model) = slot.operator.request_settings()?;
            let data = self.data();
            let files = MailboxRequestFiles::open(
                attempts,
                data.work(),
                data.request_bytes(),
                data.request_sha256(),
                &startup.host.context.run,
                model,
                data.output_tokens(),
            )
            .map_err(MailboxHostError::Source)?;
            slot.files
                .set(Arc::new(files))
                .map_err(|_| MailboxHostError::RequestSourcesIncomplete)?;
        }
        check(self, &slot).await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::RequestSourcesIncomplete)?;
            open(&child.slot)?;
            slot.files
                .get()
                .ok_or(MailboxHostError::RequestSourcesIncomplete)?
                .check()
                .map_err(MailboxHostError::Source)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostRequestSources {
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::RequestSourcesIncomplete);
        }
        check(&self.received, &self.slot).await
    }
    /// Actual immutable held extent DATA; never usage, permission or a refund.
    pub fn request_bytes(&self) -> usize {
        self.slot
            .files
            .get()
            .expect("sealed held request sources")
            .request_bytes()
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.received.monotonic_deadline()
    }
    pub fn is_same_request_sources(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.received.finish_child_cleanup().await
    }
}

impl RequestSlot {
    pub(super) fn stop_source_jobs(&self) -> Result<(), std::sync::Arc<std::io::Error>> {
        self.inputs
            .get()
            .map_or(Ok(()), |inputs| inputs.stop_source_jobs())
    }
    pub(super) async fn join_source_jobs(&self) -> Result<(), std::sync::Arc<std::io::Error>> {
        match self.inputs.get() {
            Some(inputs) => inputs.join_source_jobs().await,
            None => Ok(()),
        }
    }
    pub(super) fn credential_cleanup_joined(&self) -> bool {
        self.inputs
            .get()
            .is_none_or(|inputs| inputs.credential_cleanup_joined())
    }
    pub(super) fn source_jobs_joined(&self) -> bool {
        self.inputs
            .get()
            .is_none_or(|inputs| inputs.source_jobs_joined())
    }
    pub(super) fn close_credentials(&self) -> std::io::Result<()> {
        match self.inputs.get() {
            Some(inputs) => inputs.close_credentials(),
            None => Ok(()),
        }
    }
}
