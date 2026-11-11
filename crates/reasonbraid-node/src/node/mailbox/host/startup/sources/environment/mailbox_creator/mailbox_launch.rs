//! Fixed builder/original stdin custody on the actual original channel.
use super::{MailboxHostError, PreparedMailboxHostChannel};
#[cfg(unix)]
pub use mailbox_child::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use mailbox_child::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_child;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_child::assert_original_clock;
#[cfg(unix)]
pub(in crate::node) use mailbox_child::MailboxStartupFrames;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_child::{
    assert_actual_ready, assert_missing_ready,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_child::{
    assert_canceled_child_startup, assert_original_child,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_child::{
    assert_canceled_input_send, assert_original_input,
};
pub use mailbox_child::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostReadyPhase, PreparedMailboxHostChild, PreparedMailboxHostClock,
    PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput, PreparedMailboxHostReady,
};

// Claim/complete marker only. The actual Command stays in the original channel;
// no Host/Channel backreference is stored in this retained slot.
pub(super) struct LaunchSlot {
    prepared: AtomicBool,
    child: OnceLock<Arc<mailbox_child::ChildSlot>>,
    #[cfg(test)]
    before_native_return: OnceLock<Arc<dyn Fn() + Send + Sync>>,
}

/// As-of builder preparation DATA, never a child/Ready or launch permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostLaunchPhase {
    Unclaimed,
    Claimed,
    Prepared,
}

/// Sealed actual original channel and its retained fixed builder/stdin.
#[must_use = "retain original mailbox builder custody through actual cleanup"]
pub struct PreparedMailboxHostLaunch {
    channel: PreparedMailboxHostChannel,
    slot: Arc<LaunchSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostLaunch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostLaunch { original fixed launch custody; no Ready }")
    }
}
fn alias(channel: &PreparedMailboxHostChannel, slot: Arc<LaunchSlot>) -> PreparedMailboxHostLaunch {
    PreparedMailboxHostLaunch {
        channel: super::alias(&channel.environment, channel.slot.clone()),
        slot,
    }
}
async fn check(
    channel: &PreparedMailboxHostChannel,
    slot: &Arc<LaunchSlot>,
) -> Result<(), MailboxHostError> {
    if !channel
        .slot
        .launch
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::LaunchIncomplete);
    }
    let physical = channel
        .slot
        .channel
        .get()
        .ok_or(MailboxHostError::ChannelIncomplete)?;
    channel
        .environment
        .sources
        .startup
        .startup
        .check_source_and_cut(&channel.environment.sources.startup.host.context)?;
    physical
        .check_launch(channel.monotonic_deadline())
        .map_err(MailboxHostError::Source)?;
    channel.check_local().await?;
    physical
        .check_launch(channel.monotonic_deadline())
        .map_err(MailboxHostError::Source)
}
impl PreparedMailboxHostChannel {
    pub fn local_launch_phase(&self) -> MailboxHostLaunchPhase {
        match self.slot.launch.get() {
            None => MailboxHostLaunchPhase::Unclaimed,
            Some(slot) if slot.prepared.load(Ordering::Acquire) => MailboxHostLaunchPhase::Prepared,
            Some(_) => MailboxHostLaunchPhase::Claimed,
        }
    }
    /// Alias only the same actual completed builder; no current check or grant.
    pub fn retained_launch(&self) -> Option<PreparedMailboxHostLaunch> {
        let slot = self.slot.launch.get()?;
        slot.prepared
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before awaits; retain fixed actual Command before moving stdin.
    /// Accept no argv/program/path/endpoint. This starts no child.
    pub async fn prepare_launch(&self) -> Result<PreparedMailboxHostLaunch, MailboxHostError> {
        let slot = Arc::new(LaunchSlot {
            prepared: AtomicBool::new(false),
            child: OnceLock::new(),
            #[cfg(test)]
            before_native_return: OnceLock::new(),
        });
        {
            let _gate = self
                .environment
                .sources
                .startup
                .startup
                .lifecycle
                .preparing()?;
            self.slot
                .launch
                .set(slot.clone())
                .map_err(|_| MailboxHostError::LaunchClaimed)?;
        }
        self.check_local().await?;
        {
            let _gate = self
                .environment
                .sources
                .startup
                .startup
                .lifecycle
                .preparing()?;
            let physical = self
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?;
            let environment = self
                .environment
                .slot
                .inputs
                .get()
                .ok_or(MailboxHostError::EnvironmentIncomplete)?;
            physical
                .bind_inputs(self.environment.worker_inputs()?)
                .map_err(MailboxHostError::Source)?;
            let prepared = physical.prepare_launch(environment, self.monotonic_deadline());
            self.environment
                .sources
                .startup
                .startup
                .check_source_and_cut(&self.environment.sources.startup.host.context)?;
            prepared.map_err(MailboxHostError::Source)?;
        }
        check(self, &slot).await?;
        {
            let _gate = self
                .environment
                .sources
                .startup
                .startup
                .lifecycle
                .preparing()?;
            slot.prepared.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostLaunch {
    /// Current original input/builder resource observation, no launch permit.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.prepared.load(Ordering::Acquire) {
            return Err(MailboxHostError::LaunchIncomplete);
        }
        check(&self.channel, &self.slot).await
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.channel.monotonic_deadline()
    }
    pub fn is_same_launch(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_original_launch(
    channel: PreparedMailboxHostChannel,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostLaunch {
    use std::time::Duration;
    assert_eq!(
        channel.local_launch_phase(),
        MailboxHostLaunchPhase::Unclaimed
    );
    assert!(channel.retained_launch().is_none());
    let first_cut = channel.monotonic_deadline();
    let capacity = channel.source_capacity().unwrap();
    let (left, right) = tokio::join!(channel.prepare_launch(), channel.prepare_launch());
    assert_ne!(left.is_ok(), right.is_ok());
    let (owner, error) = if let Ok(owner) = left {
        (owner, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::LaunchClaimed));
    assert_eq!(
        channel.local_launch_phase(),
        MailboxHostLaunchPhase::Prepared
    );
    assert_eq!(owner.monotonic_deadline(), first_cut);
    assert_eq!(channel.source_capacity().unwrap(), capacity);
    let expected_inputs = channel.environment.worker_inputs().unwrap();
    let physical = channel.slot.channel.get().unwrap();
    physical.assert_inputs_for_test(&expected_inputs);
    drop(expected_inputs);
    let recovered = channel.retained_launch().unwrap();
    assert!(owner.is_same_launch(&recovered));
    drop(owner);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    recovered.check_local().await.unwrap();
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
    let recovered = channel.retained_launch().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.monotonic_deadline(), first_cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    drop(channel);
    println!("mailbox fixed-builder witness: same original channel retains actual fixed installed-interpreter/private-cache Command and moved stdin before SQL wait; concurrent claim, complete lookup/handle loss and canceled current check preserve actual builder/cut without a backreference cycle. No child/bootstrap/input/Ready/Call/VM/provider/paid or cleanup proof");
    recovered
}

// Recover actual incomplete descendants without a PreparedMailboxHostLaunch.
pub(super) async fn finish_cleanup(
    slot: Option<&LaunchSlot>,
    physical: Arc<crate::node::host_admission::MailboxChannel>,
) -> (bool, Result<(), MailboxHostError>) {
    if let Some(child) = slot.and_then(|slot| slot.child.get()) {
        let result = mailbox_child::finish_cleanup(child, physical).await;
        return (mailbox_child::cleanup_joined(child), result);
    }
    // No registered native child job exists. Startup close excludes a new one.
    let (joined, result) = physical.finish_preparation();
    (joined, result.map_err(MailboxHostError::Source))
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_child::assert_canceled_call_read;

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_child::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
