//! Creator-owned transport retained by one actual original environment.
use super::{MailboxHostError, PreparedMailboxHostEnvironment};
use crate::node::host_admission::MailboxChannel;
#[cfg(unix)]
pub use mailbox_launch::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use mailbox_launch::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_launch;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_launch::assert_original_clock;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_launch::assert_original_launch;
#[cfg(unix)]
pub(in crate::node) use mailbox_launch::MailboxStartupFrames;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_launch::{
    assert_actual_ready, assert_missing_ready,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_launch::{
    assert_canceled_child_startup, assert_original_child,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_launch::{
    assert_canceled_input_send, assert_original_input,
};
pub use mailbox_launch::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};

pub(super) struct ChannelSlot {
    channel: OnceLock<Arc<MailboxChannel>>,
    held: AtomicBool,
    launch: OnceLock<Arc<mailbox_launch::LaunchSlot>>,
}

/// As-of allocation DATA only; no child, receive, Ready or Call observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostChannelPhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Actual original creator transport. No endpoint/phase/DATA constructor,
/// Clone or serialization. This prepares no child and grants no provider work.
#[must_use = "retain original mailbox channel through every consumer's cleanup"]
pub struct PreparedMailboxHostChannel {
    environment: PreparedMailboxHostEnvironment,
    slot: Arc<ChannelSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostChannel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostChannel { original creator allocation; no launch }")
    }
}
fn alias(
    environment: &PreparedMailboxHostEnvironment,
    slot: Arc<ChannelSlot>,
) -> PreparedMailboxHostChannel {
    PreparedMailboxHostChannel {
        environment: super::alias(&environment.sources, environment.slot.clone()),
        slot,
    }
}
async fn check(
    environment: &PreparedMailboxHostEnvironment,
    slot: &Arc<ChannelSlot>,
) -> Result<(), MailboxHostError> {
    if !environment
        .slot
        .channel
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::ChannelIncomplete);
    }
    let channel = slot
        .channel
        .get()
        .ok_or(MailboxHostError::ChannelIncomplete)?;
    environment
        .sources
        .startup
        .startup
        .check_source_and_cut(&environment.sources.startup.host.context)?;
    channel
        .check(environment.monotonic_deadline())
        .map_err(MailboxHostError::Source)?;
    environment.check_local().await?;
    channel
        .check(environment.monotonic_deadline())
        .map_err(MailboxHostError::Source)?;
    environment
        .sources
        .startup
        .startup
        .check_source_and_cut(&environment.sources.startup.host.context)
}
impl PreparedMailboxHostEnvironment {
    pub fn local_channel_phase(&self) -> MailboxHostChannelPhase {
        match self.slot.channel.get() {
            None => MailboxHostChannelPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostChannelPhase::Held,
            Some(_) => MailboxHostChannelPhase::Claimed,
        }
    }
    /// Alias only actual complete retained creator resources; no fresh check.
    pub fn retained_channel(&self) -> Option<PreparedMailboxHostChannel> {
        let slot = self.slot.channel.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before awaits and allocate only original creator pipes/source pool.
    /// No arbitrary endpoints, capacity, generic Node root, child or paid permit.
    pub async fn prepare_channel(&self) -> Result<PreparedMailboxHostChannel, MailboxHostError> {
        let slot = Arc::new(ChannelSlot {
            channel: OnceLock::new(),
            held: AtomicBool::new(false),
            launch: OnceLock::new(),
        });
        {
            let _gate = self.sources.startup.startup.lifecycle.preparing()?;
            self.slot
                .channel
                .set(slot.clone())
                .map_err(|_| MailboxHostError::ChannelClaimed)?;
        }
        self.check_local().await?;
        {
            let _gate = self.sources.startup.startup.lifecycle.preparing()?;
            let opened = MailboxChannel::create(
                self.sources.startup.host.context.hold.held.calls,
                self.monotonic_deadline(),
            );
            self.sources
                .startup
                .startup
                .check_source_and_cut(&self.sources.startup.host.context)?;
            slot.channel
                .set(Arc::new(opened.map_err(MailboxHostError::Source)?))
                .map_err(|_| MailboxHostError::ChannelIncomplete)?;
        }
        check(self, &slot).await?;
        {
            let _gate = self.sources.startup.startup.lifecycle.preparing()?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostChannel {
    /// Current original inputs/unpublished resources. Moved stdin stays with
    /// the actual retained fixed builder; this authenticates no child or Ready.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::ChannelIncomplete);
        }
        check(&self.environment, &self.slot).await
    }
    /// Actual held pool size DATA; never remaining calls or source admission.
    pub fn source_capacity(&self) -> Result<usize, MailboxHostError> {
        self.slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .capacity()
            .map_err(MailboxHostError::Source)
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.environment.monotonic_deadline()
    }
    pub fn is_same_channel(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_original_channel(
    environment: PreparedMailboxHostEnvironment,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostChannel {
    use std::time::Duration;
    assert_eq!(
        environment.local_channel_phase(),
        MailboxHostChannelPhase::Unclaimed
    );
    assert!(environment.retained_channel().is_none());
    let first_cut = environment.monotonic_deadline();
    let expected = environment
        .sources
        .startup
        .host
        .context
        .hold
        .held
        .calls
        .min(8) as usize;
    let (left, right) = tokio::join!(environment.prepare_channel(), environment.prepare_channel());
    assert_ne!(left.is_ok(), right.is_ok());
    let (owner, error) = if let Ok(owner) = left {
        (owner, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::ChannelClaimed));
    assert_eq!(
        environment.local_channel_phase(),
        MailboxHostChannelPhase::Held
    );
    assert_eq!(owner.source_capacity().unwrap(), expected);
    assert_eq!(owner.monotonic_deadline(), first_cut);
    let recovered = environment.retained_channel().unwrap();
    assert!(owner.is_same_channel(&recovered));
    drop(owner);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(recovered.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    drop(checking);
    drop(recovered);
    block.rollback().await.unwrap();
    let recovered = environment.retained_channel().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(recovered.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    let physical = recovered.slot.channel.get().unwrap();
    physical.set_inheritable_for_test(true);
    block.rollback().await.unwrap();
    assert!(
        matches!(checking.await, Err(MailboxHostError::Source(_))),
        "actual pipe flags checked again after SQL wait"
    );
    physical.set_inheritable_for_test(false);
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.source_capacity().unwrap(), expected);
    assert_eq!(recovered.monotonic_deadline(), first_cut);
    drop(environment);
    println!("mailbox creator-channel witness: same original environment/startup retains actual pipe/source pool bounded by held calls/max8; concurrent claim, complete lookup/handle loss, canceled SQL wait and post-wait pipe-flag refusal preserve first cut and actual allocation. No child/bootstrap/Ready/Call/VM/provider/paid or cleanup qualification");
    recovered
}

// Startup close excludes new physical owners or launch/child claims here.
pub(super) async fn finish_cleanup(slot: &ChannelSlot) -> (bool, Result<(), MailboxHostError>) {
    match slot.channel.get() {
        Some(physical) => {
            mailbox_launch::finish_cleanup(slot.launch.get().map(Arc::as_ref), physical.clone())
                .await
        }
        None => (true, Ok(())),
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_launch::assert_canceled_call_read;

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_launch::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
