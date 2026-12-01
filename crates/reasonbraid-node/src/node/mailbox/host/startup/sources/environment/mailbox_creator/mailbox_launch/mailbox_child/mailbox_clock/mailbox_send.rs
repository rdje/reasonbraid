//! Original bounded preparation/full-input writes, never receiver acceptance.
use super::super::{failure, open, wait, Job, NativeJob};
use super::{clock_alias, MailboxHostError, PreparedMailboxHostClock};
use crate::node::host_admission::MailboxChannel;
#[cfg(unix)]
pub use mailbox_ready::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_ready;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_ready::assert_canceled_call_read;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_ready::{
    assert_actual_ready, assert_missing_ready,
};
pub use mailbox_ready::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
pub use mailbox_ready::{
    MailboxHostExecutionPhase, MailboxHostReadyPhase, PreparedMailboxHostExecutionPublication,
    PreparedMailboxHostReady,
};

/// Terminal immutable DATA bound to its actual physical owner/cut; no Host or
/// original slot backreference. Only original clock preparation constructs it.
pub(in crate::node) struct MailboxStartupFrames {
    channel: Arc<MailboxChannel>,
    cut: Instant,
    frames: Vec<Vec<u8>>,
}
impl MailboxStartupFrames {
    pub(in crate::node) fn check(&self, actual: &MailboxChannel, cut: Instant) -> io::Result<()> {
        if !std::ptr::eq(self.channel.as_ref(), actual)
            || self.cut != cut
            || !(2..=crate::MAILBOX_INPUT_MAX_FRAMES + 1).contains(&self.frames.len())
        {
            return Err(io::Error::other(
                "original mailbox frame owner/cut/count required",
            ));
        }
        let mut bytes = 0usize;
        for frame in &self.frames {
            if !(5..=crate::HOST_CONTROL_FRAME_BYTES + 4).contains(&frame.len())
                || u32::from_be_bytes(frame[..4].try_into().expect("checked prefix")) as usize
                    != frame.len() - 4
            {
                return Err(io::Error::other("bounded original mailbox frame required"));
            }
            bytes = bytes
                .checked_add(frame.len())
                .ok_or_else(|| io::Error::other("bounded original mailbox stream required"))?;
        }
        if bytes > crate::MAILBOX_INPUT_MAX_STREAM_BYTES + crate::HOST_CONTROL_FRAME_BYTES + 4 {
            return Err(io::Error::other("bounded original mailbox stream required"));
        }
        Ok(())
    }
    pub(in crate::node) fn frames(&self) -> &[Vec<u8>] {
        &self.frames
    }
}

pub(super) struct SendSlot {
    sent: AtomicBool,
    frames: OnceLock<Arc<MailboxStartupFrames>>,
    pub(super) native: Job,
    ready: OnceLock<Arc<mailbox_ready::ReadySlot>>,
}

/// As-of actual write DATA only, never delivery, Ready or permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostInputPhase {
    Unclaimed,
    Claimed,
    Sent,
}

/// Actual original clock and its once-sent bounded full-input custody.
#[must_use = "retain original input/native jobs through actual cleanup"]
pub struct PreparedMailboxHostInput {
    clock: PreparedMailboxHostClock,
    slot: Arc<SendSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostInput { original actual write; no Ready }")
    }
}
fn input_alias(clock: &PreparedMailboxHostClock, slot: Arc<SendSlot>) -> PreparedMailboxHostInput {
    PreparedMailboxHostInput {
        clock: clock_alias(&clock.child, clock.slot.clone()),
        slot,
    }
}
impl PreparedMailboxHostClock {
    pub fn local_input_phase(&self) -> MailboxHostInputPhase {
        match self.slot.input.get() {
            None => MailboxHostInputPhase::Unclaimed,
            Some(slot) if slot.sent.load(Ordering::Acquire) => MailboxHostInputPhase::Sent,
            Some(_) => MailboxHostInputPhase::Claimed,
        }
    }
    /// Alias a completed actual write, without a current check or receive proof.
    pub fn retained_input(&self) -> Option<PreparedMailboxHostInput> {
        let slot = self.slot.input.get()?;
        slot.sent
            .load(Ordering::Acquire)
            .then(|| input_alias(self, slot.clone()))
    }
    /// Send only current original preparation and the complete retained run.
    /// The remaining duration is calculated after this original clock receipt.
    /// No supplied data/descriptor/path can select or replace its original input.
    pub async fn send_startup_input(&self) -> Result<PreparedMailboxHostInput, MailboxHostError> {
        let slot = Arc::new(SendSlot {
            sent: AtomicBool::new(false),
            frames: OnceLock::new(),
            native: OnceLock::new(),
            ready: OnceLock::new(),
        });
        {
            let _gate = self
                .child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::InputIncomplete)?;
            open(&self.child.slot)?;
            self.slot
                .input
                .set(slot.clone())
                .map_err(|_| MailboxHostError::InputClaimed)?;
        }
        self.check_local().await?;
        let startup = &self.child.launch.channel.environment.sources.startup;
        let preparation = startup.startup.preparation_frame(&startup.host).await?;
        let mut frames = vec![preparation];
        frames.extend(startup.startup.input_frames(&startup.host).await?);
        let physical = self
            .child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .clone();
        let cut = self.monotonic_deadline();
        let frames = Arc::new(MailboxStartupFrames {
            channel: physical.clone(),
            cut,
            frames,
        });
        frames
            .check(&physical, cut)
            .map_err(MailboxHostError::Source)?;
        slot.frames
            .set(frames.clone())
            .map_err(|_| MailboxHostError::InputIncomplete)?;
        self.check_local().await?;
        #[cfg(test)]
        let checkpoint = self.slot.before_send_return.get().cloned();
        {
            let _gate = self
                .child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::InputIncomplete)?;
            open(&self.child.slot)?;
            slot.native.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-input", move || {
                    let result = physical.send_input(&frames, cut);
                    #[cfg(test)]
                    if let Some(checkpoint) = checkpoint {
                        checkpoint();
                    }
                    result
                })
                .map_err(Arc::new)
            });
        }
        wait(&slot.native)
            .await
            .map_err(|error| failure(error, None))?;
        self.check_local().await?;
        {
            let _gate = self
                .child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::InputIncomplete)?;
            open(&self.child.slot)?;
            self.child
                .launch
                .channel
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?
                .check_input_sent(cut)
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
                )?;
            slot.sent.store(true, Ordering::Release);
        }
        Ok(input_alias(self, slot))
    }
}
impl PreparedMailboxHostInput {
    /// Current original resource observation, not receiver/Ready permission.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.sent.load(Ordering::Acquire)
            || !self
                .clock
                .slot
                .input
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &self.slot))
        {
            return Err(MailboxHostError::InputIncomplete);
        }
        self.clock.check_local().await?;
        self.clock
            .child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .check_input_sent(self.monotonic_deadline())
            .map_err(MailboxHostError::Source)?;
        self.clock
            .child
            .launch
            .channel
            .environment
            .sources
            .startup
            .startup
            .check_source_and_cut(
                &self
                    .clock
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
        self.clock.monotonic_deadline()
    }
    pub fn is_same_input(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.clock.finish_child_cleanup().await
    }
}
impl SendSlot {
    pub(super) fn stop_sources(&self) -> Result<(), Arc<io::Error>> {
        self.ready.get().map_or(Ok(()), |slot| slot.stop_sources())
    }
    pub(super) async fn join_ready(&self) -> Result<(), Arc<io::Error>> {
        match self.ready.get() {
            Some(slot) => {
                let ready = if slot.native.get().is_some() {
                    wait(&slot.native).await
                } else {
                    Ok(())
                };
                let execution = slot.join_execution().await;
                let calls = slot.join_calls().await;
                ready.and(execution).and(calls)
            }
            None => Ok(()),
        }
    }
    pub(super) fn ready_joined(&self) -> bool {
        self.ready.get().is_none_or(|slot| {
            super::super::joined(&slot.native) && slot.execution_joined() && slot.calls_joined()
        })
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_original_input(
    clock: PreparedMailboxHostClock,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostInput {
    use std::time::Duration;
    assert_eq!(clock.local_input_phase(), MailboxHostInputPhase::Unclaimed);
    assert!(clock.retained_input().is_none());
    let cut = clock.monotonic_deadline();
    let (left, right) = tokio::join!(clock.send_startup_input(), clock.send_startup_input());
    assert_ne!(left.is_ok(), right.is_ok());
    let (input, error) = if let Ok(input) = left {
        (input, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::InputClaimed));
    assert_eq!(clock.local_input_phase(), MailboxHostInputPhase::Sent);
    let physical = clock.child.launch.channel.slot.channel.get().unwrap();
    input
        .slot
        .frames
        .get()
        .unwrap()
        .check(physical, cut)
        .unwrap();
    physical.check_input_sent(cut).unwrap();
    let recovered = clock.retained_input().unwrap();
    assert!(input.is_same_input(&recovered));
    drop(input);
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
    let recovered = clock.retained_input().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.monotonic_deadline(), cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    println!("mailbox original-input-write witness: original clock retains exact immutable prepare/full-input frames and joined native send job, same actual published channel/cut; concurrent claim, complete alias/handle loss and canceled current SQL check preserve original write custody. No receiver acceptance/Ready/Call/VM/provider/paid/accounting proof");
    recovered
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_canceled_input_send(
    intent: &crate::MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
) {
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;
    let name = crate::node::mailbox::host::startup::profile_file(
        intent,
        fixture,
        "canceled-input-send-profile.json",
    );
    let startup = intent.prepare_local_startup(&name).await.unwrap();
    let sources = startup.prepare_source_files().await.unwrap();
    let environment = sources.prepare_environment().await.unwrap();
    let channel = environment.prepare_channel().await.unwrap();
    let launch = channel.prepare_launch().await.unwrap();
    let child = launch.start_child().await.unwrap();
    let clock = Arc::new(child.receive_startup_clock().await.unwrap());
    let cut = clock.monotonic_deadline();
    let release = Arc::new((Mutex::new(false), Condvar::new()));
    struct Release(Arc<(Mutex<bool>, Condvar)>);
    impl Drop for Release {
        fn drop(&mut self) {
            let (flag, wake) = &*self.0;
            *flag.lock().unwrap_or_else(|error| error.into_inner()) = true;
            wake.notify_all();
        }
    }
    let guard = Release(release.clone());
    let reached = Arc::new(tokio::sync::Notify::new());
    let signal = reached.clone();
    clock
        .slot
        .before_send_return
        .set(Arc::new(move || {
            signal.notify_one();
            let (flag, wake) = &*release;
            let (held, timeout) = wake
                .wait_timeout_while(flag.lock().unwrap(), Duration::from_secs(5), |released| {
                    !*released
                })
                .unwrap();
            drop(held);
            assert!(
                !timeout.timed_out(),
                "native send checkpoint was not released"
            );
        }))
        .unwrap_or_else(|_| panic!("send checkpoint already installed"));
    let sending = clock.clone();
    let pending = tokio::spawn(async move { sending.send_startup_input().await });
    tokio::time::timeout(Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let physical = clock.child.launch.channel.slot.channel.get().unwrap();
    physical.check_input_sent(cut).unwrap();
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    assert_eq!(clock.local_input_phase(), MailboxHostInputPhase::Claimed);
    assert!(clock.retained_input().is_none());
    assert!(matches!(
        clock.send_startup_input().await,
        Err(MailboxHostError::InputClaimed)
    ));
    let cleaning = clock.clone();
    let pending = tokio::spawn(async move { cleaning.finish_child_cleanup().await });
    tokio::time::timeout(Duration::from_secs(5), async {
        while !physical.has_waited_child_for_test() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(
        !pending.is_finished(),
        "cleanup must join original paused send job"
    );
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    drop(guard);
    clock.finish_child_cleanup().await.unwrap();
    physical.assert_native_cleanup_for_test(true);
    assert_eq!(clock.monotonic_deadline(), cut);
    assert!(clock.retained_input().is_none());
    clock.finish_child_cleanup().await.unwrap();
    println!("mailbox canceled-input-write witness: actual original native write/frame guards survive factory abort after real write while native thread paused; no complete alias or replay. Original EOF/direct wait completes before send thread release, cleanup-future abort retains all jobs, same cleanup then joins exact startup/clock/send/cleanup handles. No receiver acceptance/Ready, budget credit or paid permission");
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_ready::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
