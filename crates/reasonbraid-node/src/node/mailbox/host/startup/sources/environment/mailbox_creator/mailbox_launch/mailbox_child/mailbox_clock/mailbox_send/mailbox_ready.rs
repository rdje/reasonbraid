//! Actual original bounded Ready receipt; no VM, Call or paid permission.
use super::{
    failure, input_alias, open, wait, Job, MailboxHostError, NativeJob, PreparedMailboxHostInput,
};
use crate::MailboxStartupReadyData;
#[cfg(unix)]
pub use mailbox_call_receive::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
mod mailbox_call_receive;
mod mailbox_execution_publish;
mod mailbox_next_receive;
#[cfg(test)]
pub(in crate::node::mailbox::host::startup) use mailbox_call_receive::assert_canceled_call_read;
pub use mailbox_call_receive::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
pub use mailbox_execution_publish::{
    MailboxHostExecutionPhase, PreparedMailboxHostExecutionPublication,
};

pub(super) struct ReadySlot {
    received: AtomicBool,
    pub(super) native: Job,
    data: OnceLock<MailboxStartupReadyData>,
    calls: Mutex<Vec<Arc<mailbox_call_receive::CallSlot>>>,
    next: Mutex<Vec<Arc<mailbox_next_receive::NextSlot>>>,
    #[cfg(test)]
    next_pause: Mutex<Option<mailbox_next_receive::NativePause>>,
    execution: OnceLock<Arc<mailbox_execution_publish::ExecutionSlot>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostReadyPhase {
    Unclaimed,
    Claimed,
    Received,
}

/// Sealed original input/native read and parsed Ready DATA. No constructor from
/// a phase, payload, label, exit or row; no continuing permission or Clone.
#[must_use = "retain original Ready/native custody through actual cleanup"]
pub struct PreparedMailboxHostReady {
    input: PreparedMailboxHostInput,
    slot: Arc<ReadySlot>,
}
impl std::fmt::Debug for PreparedMailboxHostReady {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostReady { original native receipt; no paid grant }")
    }
}
fn ready_alias(input: &PreparedMailboxHostInput, slot: Arc<ReadySlot>) -> PreparedMailboxHostReady {
    PreparedMailboxHostReady {
        input: input_alias(&input.clock, input.slot.clone()),
        slot,
    }
}
impl PreparedMailboxHostInput {
    pub fn local_ready_phase(&self) -> MailboxHostReadyPhase {
        match self.slot.ready.get() {
            None => MailboxHostReadyPhase::Unclaimed,
            Some(slot) if slot.received.load(Ordering::Acquire) => MailboxHostReadyPhase::Received,
            Some(_) => MailboxHostReadyPhase::Claimed,
        }
    }
    /// Alias only a complete actual receipt; no current gate or new receive.
    pub fn retained_ready(&self) -> Option<PreparedMailboxHostReady> {
        let slot = self.slot.ready.get()?;
        slot.received
            .load(Ordering::Acquire)
            .then(|| ready_alias(self, slot.clone()))
    }
    /// Claim before awaits and retain actual raw read/parsed DATA before further
    /// waits. Accept no supplied bytes/cut/descriptor as receiver provenance.
    pub async fn receive_ready(&self) -> Result<PreparedMailboxHostReady, MailboxHostError> {
        let slot = Arc::new(ReadySlot {
            received: AtomicBool::new(false),
            native: OnceLock::new(),
            data: OnceLock::new(),
            calls: Mutex::new(Vec::new()),
            next: Mutex::new(Vec::new()),
            #[cfg(test)]
            next_pause: Mutex::new(None),
            execution: OnceLock::new(),
        });
        {
            let _gate = self
                .clock
                .child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ReadyIncomplete)?;
            open(&self.clock.child.slot)?;
            self.slot
                .ready
                .set(slot.clone())
                .map_err(|_| MailboxHostError::ReadyClaimed)?;
        }
        self.check_local().await?;
        let physical = self
            .clock
            .child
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
                .clock
                .child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ReadyIncomplete)?;
            open(&self.clock.child.slot)?;
            let actual = physical.clone();
            slot.native.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-ready", move || actual.receive_ready(cut))
                    .map_err(Arc::new)
            });
        }
        wait(&slot.native)
            .await
            .map_err(|error| failure(error, None))?;
        self.check_local().await?;
        let raw = physical.ready_payload().map_err(MailboxHostError::Source)?;
        let startup = &self.clock.child.launch.channel.environment.sources.startup;
        let data = startup.startup.parse_readiness(&startup.host, &raw).await?;
        slot.data
            .set(data)
            .map_err(|_| MailboxHostError::ReadyIncomplete)?;
        self.check_local().await?;
        {
            let _gate = self
                .clock
                .child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ReadyIncomplete)?;
            open(&self.clock.child.slot)?;
            physical
                .check_ready(cut)
                .map_err(MailboxHostError::Source)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            slot.received.store(true, Ordering::Release);
        }
        Ok(ready_alias(self, slot))
    }
}
impl PreparedMailboxHostReady {
    /// Already received bounded labels, never a continuing runtime/paid grant.
    pub fn data(&self) -> &MailboxStartupReadyData {
        self.slot.data.get().expect("sealed complete Ready")
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.received.load(Ordering::Acquire)
            || !self
                .input
                .slot
                .ready
                .get()
                .is_some_and(|actual| Arc::ptr_eq(actual, &self.slot))
        {
            return Err(MailboxHostError::ReadyIncomplete);
        }
        self.input.check_local().await?;
        self.input
            .clock
            .child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .check_ready(self.monotonic_deadline())
            .map_err(MailboxHostError::Source)?;
        let startup = &self
            .input
            .clock
            .child
            .launch
            .channel
            .environment
            .sources
            .startup;
        startup.startup.check_source_and_cut(&startup.host.context)
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.input.monotonic_deadline()
    }
    pub fn is_same_ready(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.input.finish_child_cleanup().await
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_missing_ready(
    input: PreparedMailboxHostInput,
) {
    assert_eq!(input.local_ready_phase(), MailboxHostReadyPhase::Unclaimed);
    let cut = input.monotonic_deadline();
    let error = input.receive_ready().await.unwrap_err();
    assert!(
        matches!(&error, MailboxHostError::Source(error) if error.kind() == std::io::ErrorKind::UnexpectedEof)
    );
    assert_eq!(input.local_ready_phase(), MailboxHostReadyPhase::Claimed);
    assert!(input.retained_ready().is_none());
    assert!(matches!(
        input.receive_ready().await,
        Err(MailboxHostError::ReadyClaimed)
    ));
    let error = input.finish_child_cleanup().await.unwrap_err();
    assert!(
        matches!(&error, MailboxHostError::Source(error) if error.kind() == std::io::ErrorKind::UnexpectedEof)
    );
    let physical = input.clock.child.launch.channel.slot.channel.get().unwrap();
    assert_eq!(physical.native_exit_code_for_test(), Some(1));
    assert_eq!(input.monotonic_deadline(), cut);
    assert!(input.retained_ready().is_none());
    println!("mailbox Ready-refusal witness: actual original fixed worker/full-input preparation control yields actual pipe EOF, not Ready; once claim/no alias/retry, original EOF/direct wait and all native jobs consumed with first EOF error retained. Full hold/cut unchanged, no Ready/VM/provider/paid/accounting proof");
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_actual_ready(
    input: PreparedMailboxHostInput,
    writer: &sqlx::SqlitePool,
) -> PreparedMailboxHostReady {
    use std::time::Duration;
    let cut = input.monotonic_deadline();
    let (left, right) = tokio::join!(input.receive_ready(), input.receive_ready());
    assert_ne!(
        left.is_ok(),
        right.is_ok(),
        "original Ready results: {left:?}, {right:?}"
    );
    let (ready, error) = if let Ok(ready) = left {
        (ready, right.unwrap_err())
    } else {
        (right.unwrap(), left.unwrap_err())
    };
    assert!(matches!(error, MailboxHostError::ReadyClaimed));
    assert_eq!(input.local_ready_phase(), MailboxHostReadyPhase::Received);
    let recovered = input.retained_ready().unwrap();
    assert!(ready.is_same_ready(&recovered));
    drop(ready);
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
    let recovered = input.retained_ready().unwrap();
    recovered.check_local().await.unwrap();
    assert_eq!(recovered.monotonic_deadline(), cut);
    assert_eq!(Arc::strong_count(&recovered.slot), 2);
    println!("mailbox actual-Ready witness: same actual original fixed child/channel/native bounded read and closed scope decode; concurrent claim/complete alias/handle loss/canceled current SQL check preserve actual receipt and first cut. File-preparation DATA only, no Call/VM/provider/spend or continuing runtime permission");
    recovered
}

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use mailbox_execution_publish::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
