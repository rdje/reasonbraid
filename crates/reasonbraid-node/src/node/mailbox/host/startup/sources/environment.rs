//! Actual original source-bound installed interpreter and private environment.
use super::{MailboxHostError, PreparedMailboxHostSources};
use crate::node::host_admission::MailboxWorkerEnvironment;
#[cfg(unix)]
pub use mailbox_creator::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use mailbox_creator::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_creator;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::assert_original_channel;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::assert_original_clock;
#[cfg(unix)]
pub(in crate::node) use mailbox_creator::MailboxStartupFrames;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::{
    assert_actual_ready, assert_missing_ready,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::{
    assert_canceled_child_startup, assert_original_child,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::{
    assert_canceled_input_send, assert_original_input,
};
pub use mailbox_creator::{MailboxHostChannelPhase, PreparedMailboxHostChannel};
pub use mailbox_creator::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};

// No original Host/Startup/Source backreference from the retained physical slot.
pub(super) struct EnvironmentSlot {
    inputs: OnceLock<Arc<MailboxWorkerEnvironment>>,
    held: AtomicBool,
    channel: OnceLock<Arc<mailbox_creator::ChannelSlot>>,
}

/// As-of local preparation DATA; no worker/channel or permission observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostEnvironmentPhase {
    Unclaimed,
    Claimed,
    Held,
}

/// Original source-bound inputs. No public constructor, Clone or serialization.
#[must_use = "retain original mailbox environment through its consumer's cleanup"]
pub struct PreparedMailboxHostEnvironment {
    sources: PreparedMailboxHostSources,
    slot: Arc<EnvironmentSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostEnvironment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostEnvironment { original inputs; no launch permit }")
    }
}
fn alias(
    sources: &PreparedMailboxHostSources,
    slot: Arc<EnvironmentSlot>,
) -> PreparedMailboxHostEnvironment {
    PreparedMailboxHostEnvironment {
        sources: super::alias(&sources.startup, sources.slot.clone()),
        slot,
    }
}
async fn check(
    sources: &PreparedMailboxHostSources,
    slot: &Arc<EnvironmentSlot>,
) -> Result<(), MailboxHostError> {
    if !sources
        .slot
        .environment
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::EnvironmentIncomplete);
    }
    let inputs = slot
        .inputs
        .get()
        .ok_or(MailboxHostError::EnvironmentIncomplete)?;
    sources
        .startup
        .startup
        .check_source_and_cut(&sources.startup.host.context)?;
    inputs
        .check(sources.monotonic_deadline())
        .map_err(MailboxHostError::Source)?;
    sources.check_local().await?;
    inputs
        .check(sources.monotonic_deadline())
        .map_err(MailboxHostError::Source)?;
    sources
        .startup
        .startup
        .check_source_and_cut(&sources.startup.host.context)
}
impl PreparedMailboxHostSources {
    pub fn local_environment_phase(&self) -> MailboxHostEnvironmentPhase {
        match self.slot.environment.get() {
            None => MailboxHostEnvironmentPhase::Unclaimed,
            Some(slot) if slot.held.load(Ordering::Acquire) => MailboxHostEnvironmentPhase::Held,
            Some(_) => MailboxHostEnvironmentPhase::Claimed,
        }
    }
    /// Alias actual complete retained inputs; this is no current check or grant.
    pub fn retained_environment(&self) -> Option<PreparedMailboxHostEnvironment> {
        let slot = self.slot.environment.get()?;
        slot.held
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before first wait, select only host-installed Python and the fixed
    /// exclusive mailbox family. No supplied program/path/cache or new root.
    pub async fn prepare_environment(
        &self,
    ) -> Result<PreparedMailboxHostEnvironment, MailboxHostError> {
        let slot = Arc::new(EnvironmentSlot {
            inputs: OnceLock::new(),
            held: AtomicBool::new(false),
            channel: OnceLock::new(),
        });
        {
            let _gate = self.startup.startup.lifecycle.preparing()?;
            self.slot
                .environment
                .set(slot.clone())
                .map_err(|_| MailboxHostError::EnvironmentClaimed)?;
        }
        self.check_local().await?;
        {
            let _gate = self.startup.startup.lifecycle.preparing()?;
            let opened = MailboxWorkerEnvironment::open(self.monotonic_deadline());
            self.startup
                .startup
                .check_source_and_cut(&self.startup.host.context)?;
            slot.inputs
                .set(Arc::new(opened.map_err(MailboxHostError::Source)?))
                .map_err(|_| MailboxHostError::EnvironmentIncomplete)?;
        }
        check(self, &slot).await?;
        {
            let _gate = self.startup.startup.lifecycle.preparing()?;
            slot.held.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
}
impl PreparedMailboxHostEnvironment {
    fn worker_inputs(&self) -> Result<super::MailboxWorkerInputs, MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::EnvironmentIncomplete);
        }
        Ok(super::MailboxWorkerInputs {
            files: self
                .sources
                .slot
                .files
                .get()
                .ok_or(MailboxHostError::SourcesIncomplete)?
                .clone(),
            environment: self
                .slot
                .inputs
                .get()
                .ok_or(MailboxHostError::EnvironmentIncomplete)?
                .clone(),
            cut: self.monotonic_deadline(),
        })
    }
    /// Current original local/policy/profile/source/installed-input observation.
    /// Actual channel/Call, credentials, native joins and paid gates stay separate.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.held.load(Ordering::Acquire) {
            return Err(MailboxHostError::EnvironmentIncomplete);
        }
        check(&self.sources, &self.slot).await
    }
    pub fn environment(&self) -> &str {
        self.slot
            .inputs
            .get()
            .expect("sealed complete environment")
            .relative()
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.sources.monotonic_deadline()
    }
    pub fn source_count(&self) -> usize {
        self.sources.source_count()
    }
    pub fn is_same_environment(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_original_environment(
    sources: PreparedMailboxHostSources,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostEnvironment {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;
    assert_eq!(
        sources.local_environment_phase(),
        MailboxHostEnvironmentPhase::Unclaimed
    );
    assert!(sources.retained_environment().is_none());
    let first_cut = sources.monotonic_deadline();
    let (left, right) = tokio::join!(sources.prepare_environment(), sources.prepare_environment());
    assert_ne!(left.is_ok(), right.is_ok());
    let (owner, error) = if let Ok(owner) = left {
        (owner, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::EnvironmentClaimed));
    assert_eq!(
        sources.local_environment_phase(),
        MailboxHostEnvironmentPhase::Held
    );
    assert_eq!(owner.monotonic_deadline(), first_cut);
    assert_eq!(owner.source_count(), super::files::reviewed_source_count());
    let relative = owner.environment().to_string();
    assert!(relative.starts_with("target/mailbox-workers/worker-"));
    let recovered = sources.retained_environment().unwrap();
    assert!(owner.is_same_environment(&recovered));
    drop(owner);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    recovered.check_local().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(recovered.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err(),
        "actual environment check reaches original SQL wait"
    );
    drop(checking);
    drop(recovered);
    block.rollback().await.unwrap();
    let recovered = sources.retained_environment().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.environment(), relative);
    assert_eq!(recovered.monotonic_deadline(), first_cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut checking = Box::pin(recovered.check_local());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut checking)
            .await
            .is_err()
    );
    let work = reasonbraid_core::repository_root()
        .unwrap()
        .join(recovered.environment());
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o755)).unwrap();
    block.rollback().await.unwrap();
    assert!(
        matches!(checking.await, Err(MailboxHostError::Source(_))),
        "original environment must be rechecked after SQL wait"
    );
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o700)).unwrap();
    recovered.check_local().await.unwrap();
    drop(sources);
    println!("mailbox environment witness: original startup/source slot retains installed interpreter and exclusive mailbox work/private empty cache; concurrent claim, complete lookup/handle loss and canceled current-check SQL wait keep same actual inputs and first cut. No channel/worker/Call/VM/provider/paid or full loaded-source qualification");
    recovered
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::assert_original_launch;

// Called only after original startup registration is closed.
pub(super) async fn finish_cleanup(slot: &EnvironmentSlot) -> (bool, Result<(), MailboxHostError>) {
    match slot.channel.get() {
        Some(child) => mailbox_creator::finish_cleanup(child).await,
        None => (true, Ok(())),
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_creator::assert_canceled_call_read;

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_creator::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
