//! Original request/budget-bound native endpoint; no lease receive or source use.
use super::{alias as input_alias, current, MailboxHostError, PreparedMailboxHostSourceInputs};
use crate::node::host_admission::MailboxSourceEndpoint;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

// Terminal physical custody only; never an original input/Host/slot backreference.
pub(super) struct EndpointSlot {
    endpoint: OnceLock<Arc<MailboxSourceEndpoint>>,
    held: AtomicBool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostSourceEndpointPhase {
    Unclaimed,
    Claimed,
    Held,
}
/// Original validated input guards and exact original per-Call physical pair.
/// No Clone/serde/DATA constructor, raw FD, key, consumer or source-use permit.
#[must_use = "retain actual original source endpoint through consumer cleanup"]
pub struct PreparedMailboxHostSourceEndpoint {
    inputs: PreparedMailboxHostSourceInputs,
    slot: Arc<EndpointSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostSourceEndpoint {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostSourceEndpoint { original pair; no source permit }")
    }
}
fn alias(
    inputs: &PreparedMailboxHostSourceInputs,
    slot: Arc<EndpointSlot>,
) -> PreparedMailboxHostSourceEndpoint {
    PreparedMailboxHostSourceEndpoint {
        inputs: input_alias(&inputs.request, inputs.slot.clone()),
        slot,
    }
}
async fn check(
    inputs: &PreparedMailboxHostSourceInputs,
    slot: &Arc<EndpointSlot>,
) -> Result<(), MailboxHostError> {
    if !inputs
        .slot
        .endpoint
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::SourceEndpointIncomplete);
    }
    let endpoint = slot
        .endpoint
        .get()
        .ok_or(MailboxHostError::SourceEndpointIncomplete)?;
    endpoint.check().map_err(MailboxHostError::Source)?;
    inputs.check_local().await?;
    endpoint.check().map_err(MailboxHostError::Source)?;
    current(inputs.monotonic_deadline())
}
impl PreparedMailboxHostSourceInputs {
    pub fn local_source_endpoint_phase(&self) -> MailboxHostSourceEndpointPhase {
        match self.slot.endpoint.get() {
            None => MailboxHostSourceEndpointPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostSourceEndpointPhase::Held,
            Some(_) => MailboxHostSourceEndpointPhase::Claimed,
        }
    }
    /// Alias only complete retained custody. Phase/alias never grants current use.
    pub fn retained_source_endpoint(&self) -> Option<PreparedMailboxHostSourceEndpoint> {
        let slot = self.slot.endpoint.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before SQL waits; derive this exact received Call's native channel,
    /// ordinal and original/tighter budget cuts. No endpoint/data/cut is supplied.
    pub async fn prepare_source_endpoint(
        &self,
    ) -> Result<PreparedMailboxHostSourceEndpoint, MailboxHostError> {
        let received = &self.request.received;
        let child = &received.ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = Arc::new(EndpointSlot {
            endpoint: OnceLock::new(),
            held: AtomicBool::new(false),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceEndpointIncomplete)?;
            super::super::super::open(&child.slot)?;
            self.slot
                .endpoint
                .set(slot.clone())
                .map_err(|_| MailboxHostError::SourceEndpointClaimed)?;
        }
        self.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceEndpointIncomplete)?;
            super::super::super::open(&child.slot)?;
            current(self.monotonic_deadline())?;
            let channel = child
                .launch
                .channel
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?;
            let actual = channel
                .claim_call_source(
                    received.sequence,
                    received.monotonic_deadline(),
                    self.monotonic_deadline(),
                )
                .map_err(MailboxHostError::Source)?;
            slot.endpoint
                .set(actual)
                .map_err(|_| MailboxHostError::SourceEndpointClaimed)?;
        }
        check(self, &slot).await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceEndpointIncomplete)?;
            super::super::super::open(&child.slot)?;
            slot.endpoint
                .get()
                .ok_or(MailboxHostError::SourceEndpointIncomplete)?
                .check()
                .map_err(MailboxHostError::Source)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            current(self.monotonic_deadline())?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl super::InputSlot {
    // Original slot derives its own actual endpoint; no public endpoint getter
    // or supplied endpoint alias participates in the consumer constructor.
    pub(super) fn consumer_endpoint(&self) -> Result<Arc<MailboxSourceEndpoint>, MailboxHostError> {
        let slot = self
            .endpoint
            .get()
            .filter(|slot| slot.held.load(Ordering::Acquire))
            .ok_or(MailboxHostError::SourceEndpointIncomplete)?;
        let endpoint = slot
            .endpoint
            .get()
            .ok_or(MailboxHostError::SourceEndpointIncomplete)?;
        endpoint.check().map_err(MailboxHostError::Source)?;
        Ok(endpoint.clone())
    }
}
impl PreparedMailboxHostSourceEndpoint {
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceEndpointIncomplete);
        }
        check(&self.inputs, &self.slot).await
    }
    pub fn monotonic_deadline(&self) -> std::time::Instant {
        self.inputs.monotonic_deadline()
    }
    pub fn is_same_source_endpoint(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.inputs.finish_child_cleanup().await
    }
}
