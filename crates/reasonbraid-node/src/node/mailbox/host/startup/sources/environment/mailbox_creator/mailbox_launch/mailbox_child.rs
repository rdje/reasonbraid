//! Original fixed-child factory and retained native job/cleanup custody.
use super::{MailboxHostError, PreparedMailboxHostLaunch};
#[cfg(unix)]
pub use mailbox_clock::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use mailbox_clock::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

mod mailbox_clock;
#[cfg(unix)]
pub(in crate::node) use mailbox_clock::MailboxStartupFrames;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_clock::{
    assert_actual_ready, assert_missing_ready,
};
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_clock::{
    assert_canceled_input_send, assert_original_input,
};
mod mailbox_job;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_clock::assert_original_clock;
pub use mailbox_clock::{
    MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase, MailboxHostReadyPhase,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostReady,
};
use mailbox_job::NativeJob;
type Job = OnceLock<Result<NativeJob, Arc<io::Error>>>;

// Physical jobs hold only the terminal owner; this slot has no Host/Launch root
// backreference. Returned handles retain the actual original launch and slot.
pub(super) struct ChildSlot {
    started: AtomicBool,
    closing: AtomicBool,
    cleaned: AtomicBool,
    gate: Mutex<()>,
    start: Job,
    cleanup: Job,
    clock: OnceLock<Arc<mailbox_clock::ClockSlot>>,
}

/// As-of lifecycle DATA only, never process liveness, Ready or accounting proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostChildPhase {
    Unclaimed,
    Claimed,
    Started,
    CleanupClaimed,
    Cleaned,
}

/// Sealed actual original launch and its once-started direct Child custody.
/// No constructor from PID/phase/rows/paths, Clone or serialization.
#[must_use = "finish actual mailbox native jobs and child cleanup before handoff"]
pub struct PreparedMailboxHostChild {
    launch: PreparedMailboxHostLaunch,
    slot: Arc<ChildSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostChild {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostChild { original fixed-child custody; no Ready }")
    }
}
fn alias(launch: &PreparedMailboxHostLaunch, slot: Arc<ChildSlot>) -> PreparedMailboxHostChild {
    PreparedMailboxHostChild {
        launch: super::alias(&launch.channel, launch.slot.clone()),
        slot,
    }
}

#[derive(Debug)]
struct JobFailure {
    primary: Arc<io::Error>,
    cleanup: Option<Arc<io::Error>>,
}
impl std::fmt::Display for JobFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.primary)?;
        if let Some(cleanup) = &self.cleanup {
            write!(formatter, "; mailbox cleanup also failed: {cleanup}")?;
        }
        Ok(())
    }
}
impl std::error::Error for JobFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.primary.as_ref())
    }
}
fn failure(primary: Arc<io::Error>, cleanup: Option<Arc<io::Error>>) -> MailboxHostError {
    MailboxHostError::Source(io::Error::new(
        primary.kind(),
        JobFailure { primary, cleanup },
    ))
}
async fn wait(job: &Job) -> Result<(), Arc<io::Error>> {
    match job.get() {
        Some(Ok(job)) => job.wait().await,
        Some(Err(error)) => Err(error.clone()),
        None => Err(Arc::new(io::Error::other(
            "original mailbox native job missing",
        ))),
    }
}
fn joined(job: &Job) -> bool {
    match job.get() {
        None | Some(Err(_)) => true,
        Some(Ok(job)) => job.is_joined(),
    }
}
fn open(slot: &ChildSlot) -> Result<(), MailboxHostError> {
    if slot.closing.load(Ordering::Acquire) {
        return Err(MailboxHostError::ChildIncomplete);
    }
    Ok(())
}

impl PreparedMailboxHostLaunch {
    pub fn local_child_phase(&self) -> MailboxHostChildPhase {
        match self.slot.child.get() {
            None => MailboxHostChildPhase::Unclaimed,
            Some(slot) if slot.cleaned.load(Ordering::Acquire) => MailboxHostChildPhase::Cleaned,
            Some(slot) if slot.closing.load(Ordering::Acquire) => {
                MailboxHostChildPhase::CleanupClaimed
            }
            Some(slot) if slot.started.load(Ordering::Acquire) => MailboxHostChildPhase::Started,
            Some(_) => MailboxHostChildPhase::Claimed,
        }
    }
    /// Alias only an actual completed startup; this runs no current check.
    pub fn retained_child(&self) -> Option<PreparedMailboxHostChild> {
        let slot = self.slot.child.get()?;
        slot.started
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
    /// Claim before any wait, retain the exact native thread before awaiting it.
    /// This starts only fixed Python/main, never bootstrap/Ready or paid work.
    /// Cancellation keeps the same job/Child; finish_child_cleanup recovers it.
    pub async fn start_child(&self) -> Result<PreparedMailboxHostChild, MailboxHostError> {
        let slot = Arc::new(ChildSlot {
            started: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            cleaned: AtomicBool::new(false),
            gate: Mutex::new(()),
            start: OnceLock::new(),
            cleanup: OnceLock::new(),
            clock: OnceLock::new(),
        });
        {
            let _gate = self
                .channel
                .environment
                .sources
                .startup
                .startup
                .lifecycle
                .preparing()?;
            self.slot
                .child
                .set(slot.clone())
                .map_err(|_| MailboxHostError::ChildClaimed)?;
        }
        self.check_local().await?;
        let physical = self
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .clone();
        let cut = self.monotonic_deadline();
        #[cfg(test)]
        let checkpoint = self.slot.before_native_return.get().cloned();
        {
            let _gate = slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ChildIncomplete)?;
            open(&slot)?;
            slot.start.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-start", move || {
                    let result = physical.start_child(cut);
                    #[cfg(test)]
                    if let Some(checkpoint) = checkpoint {
                        checkpoint();
                    }
                    result
                })
                .map_err(Arc::new)
            });
        }
        wait(&slot.start)
            .await
            .map_err(|error| failure(error, None))?;
        open(&slot)?;
        self.check_local().await?;
        {
            let _gate = slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ChildIncomplete)?;
            open(&slot)?;
            self.channel
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?
                .check_child(cut)
                .map_err(MailboxHostError::Source)?;
            self.channel
                .environment
                .sources
                .startup
                .startup
                .check_source_and_cut(&self.channel.environment.sources.startup.host.context)?;
            slot.started.store(true, Ordering::Release);
        }
        Ok(alias(self, slot))
    }
    /// Recover the same incomplete or completed claim, even after expiry/current
    /// refusal. Request EOF independently, then consume both actual native jobs.
    /// A prior start failure is returned even when direct cleanup succeeded.
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        let slot = self
            .slot
            .child
            .get()
            .ok_or(MailboxHostError::ChildIncomplete)?;
        let physical = self
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .clone();
        finish_cleanup(slot, physical).await
    }
}
/// Traverse the retained slot directly; never fabricate a complete Child alias.
pub(super) async fn finish_cleanup(
    slot: &ChildSlot,
    physical: Arc<crate::node::host_admission::MailboxChannel>,
) -> Result<(), MailboxHostError> {
    let sources = {
        let _gate = slot
            .gate
            .lock()
            .map_err(|_| MailboxHostError::ChildIncomplete)?;
        // Close registration atomically with cleanup creation. No start job
        // can appear after cleanup observes an initially absent start job.
        slot.closing.store(true, Ordering::Release);
        // Stop every retained original source/key before the first native wait,
        // including incomplete credentials and a caller-canceled source claim.
        let sources = slot
            .clock
            .get()
            .map_or(Ok(()), |clock| clock.stop_sources());
        slot.cleanup.get_or_init(|| {
            NativeJob::spawn("rb-mailbox-cleanup", move || physical.finish_child())
                .map_err(Arc::new)
        });
        sources
    };
    let start = if slot.start.get().is_some() {
        wait(&slot.start).await
    } else {
        Ok(())
    };
    let clock = if let Some(clock) = slot.clock.get() {
        if clock.native.get().is_some() {
            wait(&clock.native).await
        } else {
            Ok(())
        }
    } else {
        Ok(())
    };
    let input = if let Some(clock) = slot.clock.get() {
        clock.join_input().await
    } else {
        Ok(())
    };
    let start = start.and(clock).and(input).and(sources);
    let cleanup = wait(&slot.cleanup).await;
    if cleanup.is_ok()
        && joined(&slot.start)
        && joined(&slot.cleanup)
        && slot
            .clock
            .get()
            .is_none_or(|clock| joined(&clock.native) && clock.input_joined())
    {
        slot.cleaned.store(true, Ordering::Release);
    }
    match (start, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(primary), cleanup) => Err(failure(primary, cleanup.err())),
        (Ok(()), Err(error)) => Err(failure(error, None)),
    }
}
pub(super) fn cleanup_joined(slot: &ChildSlot) -> bool {
    slot.cleaned.load(Ordering::Acquire)
}
impl PreparedMailboxHostChild {
    /// Current original gates and actual direct-child custody; no liveness or
    /// loaded-source/Ready/Call permission. Cleanup remains a separate operation.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.started.load(Ordering::Acquire)
            || !self
                .launch
                .slot
                .child
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &self.slot))
        {
            return Err(MailboxHostError::ChildIncomplete);
        }
        open(&self.slot)?;
        self.launch.check_local().await?;
        open(&self.slot)?;
        self.launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .check_child(self.monotonic_deadline())
            .map_err(MailboxHostError::Source)?;
        self.launch
            .channel
            .environment
            .sources
            .startup
            .startup
            .check_source_and_cut(&self.launch.channel.environment.sources.startup.host.context)
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.launch.monotonic_deadline()
    }
    pub fn is_same_child(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.launch.finish_child_cleanup().await
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_original_child(
    launch: PreparedMailboxHostLaunch,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostChild {
    use std::time::Duration;
    assert_eq!(launch.local_child_phase(), MailboxHostChildPhase::Unclaimed);
    assert!(launch.retained_child().is_none());
    let cut = launch.monotonic_deadline();
    let (left, right) = tokio::join!(launch.start_child(), launch.start_child());
    assert_ne!(left.is_ok(), right.is_ok());
    let (child, error) = if let Ok(child) = left {
        (child, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::ChildClaimed));
    assert_eq!(launch.local_child_phase(), MailboxHostChildPhase::Started);
    let physical = launch.channel.slot.channel.get().unwrap();
    physical.native_child_for_test();
    let recovered = launch.retained_child().unwrap();
    assert!(child.is_same_child(&recovered));
    drop(child);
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
    let recovered = launch.retained_child().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.monotonic_deadline(), cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    println!("mailbox original-child witness: original launch retains actual once-started fixed Child and joined native startup thread; concurrent claim, complete lookup/handle loss and canceled current SQL check preserve original custody and first cut. No bootstrap/clock/Ready/VM/provider/paid or full cleanup qualification");
    recovered
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_canceled_child_startup(
    intent: &crate::MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
) {
    use std::sync::Condvar;
    use std::time::Duration;
    let name = crate::node::mailbox::host::startup::profile_file(
        intent,
        fixture,
        "canceled-child-startup-profile.json",
    );
    let startup = intent.prepare_local_startup(&name).await.unwrap();
    let sources = startup.prepare_source_files().await.unwrap();
    let environment = sources.prepare_environment().await.unwrap();
    let channel = environment.prepare_channel().await.unwrap();
    let launch = Arc::new(channel.prepare_launch().await.unwrap());
    let cut = launch.monotonic_deadline();
    let release = Arc::new((Mutex::new(false), Condvar::new()));
    struct Release(Arc<(Mutex<bool>, Condvar)>);
    impl Drop for Release {
        fn drop(&mut self) {
            let (flag, wake) = &*self.0;
            *flag.lock().unwrap_or_else(|error| error.into_inner()) = true;
            wake.notify_all();
        }
    }
    // A real native start finishes before this checkpoint blocks its thread.
    // The callback captures no Host/slot and never invents a child or result.
    let guard = Release(release.clone());
    let reached = Arc::new(tokio::sync::Notify::new());
    let signal = reached.clone();
    launch
        .slot
        .before_native_return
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
                "native startup checkpoint was not released"
            );
        }))
        .unwrap_or_else(|_| panic!("checkpoint already installed"));
    let starting = launch.clone();
    let pending = tokio::spawn(async move { starting.start_child().await });
    tokio::time::timeout(Duration::from_secs(5), reached.notified())
        .await
        .unwrap();
    let physical = launch.channel.slot.channel.get().unwrap();
    physical.native_child_for_test();
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    assert_eq!(launch.local_child_phase(), MailboxHostChildPhase::Claimed);
    assert!(launch.retained_child().is_none());
    assert!(matches!(
        launch.start_child().await,
        Err(MailboxHostError::ChildClaimed)
    ));
    let cleaning = startup.attachment();
    let pending = tokio::spawn(async move { cleaning.finish_local_startup_cleanup().await });
    tokio::time::timeout(Duration::from_secs(5), async {
        while !physical.has_waited_child_for_test() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(
        !pending.is_finished(),
        "cleanup must retain and join the still-blocked startup job"
    );
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    assert_eq!(
        launch.local_child_phase(),
        MailboxHostChildPhase::CleanupClaimed
    );
    assert_eq!(
        startup.attachment().local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Closing
    );
    drop(guard);
    startup
        .attachment()
        .finish_local_startup_cleanup()
        .await
        .unwrap();
    assert_eq!(
        startup.attachment().local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    physical.assert_native_cleanup_for_test(true);
    assert_eq!(launch.local_child_phase(), MailboxHostChildPhase::Cleaned);
    assert_eq!(launch.monotonic_deadline(), cut);
    assert!(launch.retained_child().is_none());
    launch.finish_child_cleanup().await.unwrap();
    println!("mailbox canceled-native-start witness: actual original start job/Child retained after factory abort while native thread is paused after real spawn; no complete child alias or second start. Original attachment-only cleanup closes startup registration and requests EOF/reaps Child before paused startup returns, survives cleanup-future abort, then consumes both original native thread handles/results exactly once. Same first cut/full hold, no root backreference, bootstrap/Ready/Call/paid/accounting proof");
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_clock::assert_canceled_call_read;

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_clock::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
