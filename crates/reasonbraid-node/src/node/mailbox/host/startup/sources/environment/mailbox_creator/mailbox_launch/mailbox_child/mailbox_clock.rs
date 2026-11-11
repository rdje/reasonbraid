//! Original creator publication and causal mailbox clock receipt, no Ready.
use super::{
    alias, failure, open, wait, Job, MailboxHostError, NativeJob, PreparedMailboxHostChild,
};
#[cfg(unix)]
pub use mailbox_send::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use mailbox_send::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_send;
pub(in crate::node) use mailbox_send::MailboxStartupFrames;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_send::{
    assert_actual_ready, assert_missing_ready,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_send::{
    assert_canceled_input_send, assert_original_input,
};
pub use mailbox_send::{
    MailboxHostExecutionPhase, MailboxHostInputPhase, MailboxHostReadyPhase,
    PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput, PreparedMailboxHostReady,
};

pub(super) struct ClockSlot {
    observed: AtomicBool,
    pub(super) native: Job,
    input: OnceLock<Arc<mailbox_send::SendSlot>>,
    #[cfg(test)]
    before_send_return: OnceLock<Arc<dyn Fn() + Send + Sync>>,
}
impl ClockSlot {
    pub(super) fn stop_sources(&self) -> Result<(), Arc<std::io::Error>> {
        self.input.get().map_or(Ok(()), |slot| slot.stop_sources())
    }
    pub(super) async fn join_input(&self) -> Result<(), Arc<std::io::Error>> {
        let input = match self.input.get() {
            Some(slot) if slot.native.get().is_some() => wait(&slot.native).await,
            _ => Ok(()),
        };
        let ready = if let Some(slot) = self.input.get() {
            slot.join_ready().await
        } else {
            Ok(())
        };
        input.and(ready)
    }
    pub(super) fn input_joined(&self) -> bool {
        self.input
            .get()
            .is_none_or(|slot| super::joined(&slot.native) && slot.ready_joined())
    }
}

/// As-of original I/O DATA only, never a timestamp, Ready or execution grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostClockPhase {
    Unclaimed,
    Claimed,
    Observed,
}

/// Actual original child/channel and once-observed mailbox clock custody.
/// No constructor from a preface, timestamp, phase, path, PID or rows.
#[must_use = "retain original mailbox clock/channel through actual native cleanup"]
pub struct PreparedMailboxHostClock {
    child: PreparedMailboxHostChild,
    slot: Arc<ClockSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostClock {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostClock { actual original preface; no Ready }")
    }
}
fn clock_alias(child: &PreparedMailboxHostChild, slot: Arc<ClockSlot>) -> PreparedMailboxHostClock {
    PreparedMailboxHostClock {
        child: alias(&child.launch, child.slot.clone()),
        slot,
    }
}
impl PreparedMailboxHostChild {
    pub fn local_clock_phase(&self) -> MailboxHostClockPhase {
        match self.slot.clock.get() {
            None => MailboxHostClockPhase::Unclaimed,
            Some(slot) if slot.observed.load(Ordering::Acquire) => MailboxHostClockPhase::Observed,
            Some(_) => MailboxHostClockPhase::Claimed,
        }
    }
    /// Only alias completed actual I/O. This runs no fresh check or permit.
    pub fn retained_clock(&self) -> Option<PreparedMailboxHostClock> {
        let slot = self.slot.clock.get()?;
        slot.observed
            .load(Ordering::Acquire)
            .then(|| clock_alias(self, slot.clone()))
    }
    /// Claim before awaits, publish only original native ends and receive the
    /// exact mailbox clock before later input lifetime calculation. No input,
    /// Ready, VM/query or provider request is sent by this operation.
    pub async fn receive_startup_clock(
        &self,
    ) -> Result<PreparedMailboxHostClock, MailboxHostError> {
        let slot = Arc::new(ClockSlot {
            observed: AtomicBool::new(false),
            native: OnceLock::new(),
            input: OnceLock::new(),
            #[cfg(test)]
            before_send_return: OnceLock::new(),
        });
        {
            let _gate = self
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ClockIncomplete)?;
            open(&self.slot)?;
            self.slot
                .clock
                .set(slot.clone())
                .map_err(|_| MailboxHostError::ClockClaimed)?;
        }
        self.check_local().await?;
        let physical = self
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .clone();
        let cut = self.monotonic_deadline();
        {
            let _gate = self
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ClockIncomplete)?;
            open(&self.slot)?;
            slot.native.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-clock", move || physical.bootstrap_clock(cut))
                    .map_err(Arc::new)
            });
        }
        wait(&slot.native)
            .await
            .map_err(|error| failure(error, None))?;
        self.check_local().await?;
        {
            let _gate = self
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ClockIncomplete)?;
            open(&self.slot)?;
            self.launch
                .channel
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?
                .check_clock(cut)
                .map_err(MailboxHostError::Source)?;
            self.launch
                .channel
                .environment
                .sources
                .startup
                .startup
                .check_source_and_cut(
                    &self.launch.channel.environment.sources.startup.host.context,
                )?;
            slot.observed.store(true, Ordering::Release);
        }
        Ok(clock_alias(self, slot))
    }
}
impl PreparedMailboxHostClock {
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.observed.load(Ordering::Acquire)
            || !self
                .child
                .slot
                .clock
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &self.slot))
        {
            return Err(MailboxHostError::ClockIncomplete);
        }
        self.child.check_local().await?;
        self.child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .check_clock(self.monotonic_deadline())
            .map_err(MailboxHostError::Source)?;
        self.child
            .launch
            .channel
            .environment
            .sources
            .startup
            .startup
            .check_source_and_cut(
                &self
                    .child
                    .launch
                    .channel
                    .environment
                    .sources
                    .startup
                    .host
                    .context,
            )
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.child.monotonic_deadline()
    }
    pub fn is_same_clock(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.child.finish_child_cleanup().await
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_original_clock(
    child: PreparedMailboxHostChild,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostClock {
    use std::time::Duration;
    assert_eq!(child.local_clock_phase(), MailboxHostClockPhase::Unclaimed);
    assert!(child.retained_clock().is_none());
    let cut = child.monotonic_deadline();
    let (left, right) = tokio::join!(child.receive_startup_clock(), child.receive_startup_clock());
    assert_ne!(left.is_ok(), right.is_ok());
    let (clock, error) = if let Ok(clock) = left {
        (clock, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::ClockClaimed));
    assert_eq!(child.local_clock_phase(), MailboxHostClockPhase::Observed);
    child
        .launch
        .channel
        .slot
        .channel
        .get()
        .unwrap()
        .assert_clock_for_test();
    let recovered = child.retained_clock().unwrap();
    assert!(clock.is_same_clock(&recovered));
    drop(clock);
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
    let recovered = child.retained_clock().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.monotonic_deadline(), cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    println!("mailbox original-clock witness: actual original creator transfer and exact fixed mailbox clock read once on retained native job; first control read retires publisher copies. Concurrent claim, complete lookup/handle loss and canceled current SQL check preserve actual channel/source/first cut. No full input/Ready/Call/VM/provider/paid or full loaded-source qualification");
    recovered
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_send::assert_canceled_call_read;

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_send::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
