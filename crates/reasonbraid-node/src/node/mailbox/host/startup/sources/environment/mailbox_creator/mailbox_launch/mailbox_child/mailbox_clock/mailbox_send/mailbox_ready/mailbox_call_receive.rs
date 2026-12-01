//! Actual serial Call receive custody; no request/credential or paid permission.
use super::{
    failure, open, ready_alias, wait, Job, MailboxHostError, NativeJob, PreparedMailboxHostReady,
    ReadySlot,
};
use crate::MailboxStartupCallData;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
mod mailbox_request_sources;
mod mailbox_terminal;
pub use mailbox_request_sources::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};

pub(super) struct CallSlot {
    received: AtomicBool,
    native: Job,
    data: OnceLock<MailboxStartupCallData>,
    cut: OnceLock<Instant>,
    // Native terminal reader drops/joins before request/key terminal guards.
    terminal: OnceLock<Arc<mailbox_terminal::TerminalSlot>>,
    #[cfg(test)]
    terminal_pause: std::sync::Mutex<Option<mailbox_terminal::NativePause>>,
    request: OnceLock<Arc<mailbox_request_sources::RequestSlot>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostCallReceivePhase {
    Unclaimed,
    Claimed,
    Received,
}

/// Sealed actual Ready/channel read and decoded labels. No public constructor,
/// Clone/serde, request file, credential, reservation or source-use permission.
#[must_use = "retain original Call read/native custody through actual cleanup"]
pub struct PreparedMailboxHostReceivedCall {
    ready: PreparedMailboxHostReady,
    slot: Arc<CallSlot>,
    sequence: u64,
}
impl std::fmt::Debug for PreparedMailboxHostReceivedCall {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedMailboxHostReceivedCall { original read; no source permit }")
    }
}
fn alias(
    ready: &PreparedMailboxHostReady,
    slot: Arc<CallSlot>,
    sequence: u64,
) -> PreparedMailboxHostReceivedCall {
    PreparedMailboxHostReceivedCall {
        ready: ready_alias(&ready.input, ready.slot.clone()),
        slot,
        sequence,
    }
}
impl PreparedMailboxHostReady {
    /// As-of DATA, never a constructor or permission to issue another read.
    pub fn local_call_receive_phase(
        &self,
        sequence: u64,
    ) -> Result<MailboxHostCallReceivePhase, MailboxHostError> {
        let calls = self
            .slot
            .calls
            .lock()
            .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
        Ok(if !(1..=8).contains(&sequence) {
            MailboxHostCallReceivePhase::Unclaimed
        } else {
            match calls.get(sequence as usize - 1) {
                Some(slot) if slot.received.load(Ordering::Acquire) => {
                    MailboxHostCallReceivePhase::Received
                }
                Some(_) => MailboxHostCallReceivePhase::Claimed,
                None => MailboxHostCallReceivePhase::Unclaimed,
            }
        })
    }
    /// Alias only an actual complete retained receipt, never an incomplete read.
    pub fn retained_received_call(&self, sequence: u64) -> Option<PreparedMailboxHostReceivedCall> {
        if !(1..=8).contains(&sequence) {
            return None;
        }
        let calls = self.slot.calls.lock().ok()?;
        let slot = calls.get(sequence as usize - 1)?;
        slot.received
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone(), sequence))
    }
    pub(super) fn next_call_extent(&self) -> Result<usize, MailboxHostError> {
        let calls = self
            .slot
            .calls
            .lock()
            .map_err(|_| MailboxHostError::NextStepIncomplete)?;
        if calls
            .iter()
            .any(|call| !call.received.load(Ordering::Acquire) || call.terminal.get().is_some())
        {
            return Err(MailboxHostError::NextStepClaimed);
        }
        Ok(calls.len())
    }
    /// Claim the next actual serial read before awaits. An incomplete previous
    /// claim cannot be retried or skipped. Accept no bytes/path/cut/ordinal.
    pub async fn receive_call(&self) -> Result<PreparedMailboxHostReceivedCall, MailboxHostError> {
        let child = &self.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        let slot = Arc::new(CallSlot {
            received: AtomicBool::new(false),
            native: OnceLock::new(),
            data: OnceLock::new(),
            cut: OnceLock::new(),
            terminal: OnceLock::new(),
            #[cfg(test)]
            terminal_pause: std::sync::Mutex::new(None),
            request: OnceLock::new(),
        });
        let sequence;
        {
            let _gate = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
            open(&child.slot)?;
            startup.startup.lifecycle.check_open()?;
            let mut calls = self
                .slot
                .calls
                .lock()
                .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
            if calls.iter().any(|call| call.terminal.get().is_some()) {
                return Err(MailboxHostError::CallReceiveClaimed);
            }
            if calls
                .last()
                .is_some_and(|last| !last.received.load(Ordering::Acquire))
            {
                return Err(MailboxHostError::CallReceiveClaimed);
            }
            if calls.len() as u64 >= startup.host.context.hold.held.calls.min(8) {
                return Err(MailboxHostError::CallCapacity);
            }
            if self.slot.next_blocks_call(calls.len())? {
                return Err(MailboxHostError::CallReceiveClaimed);
            }
            sequence = calls.len() as u64 + 1;
            calls.push(slot.clone());
        }
        self.check_local().await?;
        let physical = child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .clone();
        let cut = self.monotonic_deadline();
        let lifetime = startup.call_lifetime()?;
        {
            let _gate = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
            open(&child.slot)?;
            startup.startup.lifecycle.check_open()?;
            let actual = physical.clone();
            slot.native.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-call", move || {
                    actual.receive_call(sequence, cut, lifetime)
                })
                .map_err(Arc::new)
            });
        }
        wait(&slot.native)
            .await
            .map_err(|error| failure(error, None))?;
        let call_cut = physical
            .call_deadline(sequence)
            .map_err(MailboxHostError::Source)?;
        slot.cut
            .set(call_cut)
            .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
        call_current(call_cut)?;
        self.check_local().await?;
        call_current(call_cut)?;
        let raw = physical
            .call_payload(sequence)
            .map_err(MailboxHostError::Source)?;
        let data = startup
            .startup
            .parse_call_offer(&startup.host, sequence, &raw)
            .await?;
        slot.data
            .set(data)
            .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
        call_current(call_cut)?;
        self.check_local().await?;
        call_current(call_cut)?;
        {
            let _gate = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
            open(&child.slot)?;
            physical
                .check_call(sequence, call_cut)
                .map_err(MailboxHostError::Source)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            slot.received.store(true, Ordering::Release);
        }
        Ok(alias(self, slot, sequence))
    }
}
impl PreparedMailboxHostReceivedCall {
    /// Already received labels; actual request/credential association is separate.
    pub fn data(&self) -> &MailboxStartupCallData {
        self.slot.data.get().expect("sealed complete Call receipt")
    }
    pub fn monotonic_deadline(&self) -> Instant {
        *self.slot.cut.get().expect("sealed actual Call receipt cut")
    }
    pub fn is_same_received_call(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        call_current(self.monotonic_deadline())?;
        {
            let calls = self
                .ready
                .slot
                .calls
                .lock()
                .map_err(|_| MailboxHostError::CallReceiveIncomplete)?;
            if !self.slot.received.load(Ordering::Acquire)
                || !calls
                    .get(self.sequence as usize - 1)
                    .is_some_and(|actual| Arc::ptr_eq(actual, &self.slot))
            {
                return Err(MailboxHostError::CallReceiveIncomplete);
            }
        }
        self.ready.check_local().await?;
        let child = &self.ready.input.clock.child;
        child
            .launch
            .channel
            .slot
            .channel
            .get()
            .ok_or(MailboxHostError::ChannelIncomplete)?
            .check_call(self.sequence, self.monotonic_deadline())
            .map_err(MailboxHostError::Source)?;
        let startup = &child.launch.channel.environment.sources.startup;
        startup.startup.check_source_and_cut(&startup.host.context)
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.ready.finish_child_cleanup().await
    }
}
impl ReadySlot {
    fn call_snapshot(&self) -> (Vec<Arc<CallSlot>>, Option<Arc<io::Error>>) {
        match self.calls.lock() {
            Ok(calls) => (calls.clone(), None),
            Err(poison) => (
                poison.into_inner().clone(),
                Some(Arc::new(io::Error::other(
                    "original mailbox Call bookkeeping poisoned",
                ))),
            ),
        }
    }
    pub(in super::super) fn stop_sources(&self) -> Result<(), Arc<io::Error>> {
        let (calls, poison) = self.call_snapshot();
        let mut result = poison.map_or(Ok(()), Err);
        for slot in calls {
            if let Some(terminal) = slot.terminal.get() {
                result = result.and(terminal.stop());
            }
            if let Some(request) = slot.request.get() {
                let stopped = request.stop_source_jobs();
                result = result.and(stopped);
            }
        }
        result
    }
    pub(in super::super) async fn join_calls(&self) -> Result<(), Arc<io::Error>> {
        // Poison never permits skipping actual retained handles. Recover only
        // bookkeeping to join them, and preserve the conservative error.
        let (calls, poison) = self.call_snapshot();
        let mut result = poison.map_or(Ok(()), Err).and(self.join_next_jobs().await);
        for slot in &calls {
            if slot.native.get().is_some() {
                let joined = wait(&slot.native).await;
                result = result.and(joined);
            }
            if let Some(terminal) = slot.terminal.get() {
                result = result.and(terminal.join().await);
            }
        }
        // All source/native jobs across all retained Calls join before closing
        // any key cell. Child close already stopped registration/key/source EOF;
        // no live cut or complete factory/alias is needed for this drain.
        for slot in &calls {
            if let Some(request) = slot.request.get() {
                let joined = request.join_source_jobs().await;
                result = result.and(joined);
            }
        }
        // A returned failure can include lost direct-wait ownership. Refuse
        // every key retirement unless all actual source joins are confirmed.
        if !calls.iter().all(|slot| {
            slot.terminal.get().is_none_or(|terminal| terminal.joined())
                && slot
                    .request
                    .get()
                    .is_none_or(|request| request.source_jobs_joined())
        }) {
            return result.and(Err(Arc::new(io::Error::new(
                io::ErrorKind::WouldBlock,
                "all original source and worker reader jobs must join before credential storage closes",
            ))));
        }
        for slot in calls {
            if let Some(request) = slot.request.get() {
                let closed = request.close_credentials().map_err(Arc::new);
                result = result.and(closed);
            }
        }
        result
    }
    pub(in super::super) fn calls_joined(&self) -> bool {
        self.next_jobs_joined()
            && self.call_snapshot().0.iter().all(|slot| {
                super::super::super::super::joined(&slot.native)
                    && slot.terminal.get().is_none_or(|terminal| terminal.joined())
                    && slot
                        .request
                        .get()
                        .is_none_or(|request| request.credential_cleanup_joined())
            })
    }
}

#[cfg(test)]
pub(in crate::node::mailbox::host::startup) async fn assert_canceled_call_read(
    ready: PreparedMailboxHostReady,
    host: &crate::MailboxHostAttachment,
) {
    use std::time::Duration;
    let ready = Arc::new(ready);
    let cut = ready.monotonic_deadline();
    let physical = ready
        .input
        .clock
        .child
        .launch
        .channel
        .slot
        .channel
        .get()
        .unwrap()
        .clone();
    assert_eq!(
        ready.local_call_receive_phase(1).unwrap(),
        MailboxHostCallReceivePhase::Unclaimed
    );
    let reading = ready.clone();
    let pending = tokio::spawn(async move { reading.receive_call().await });
    tokio::time::timeout(Duration::from_secs(5), async {
        while !physical.call_read_attempted_for_test() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(
        !pending.is_finished(),
        "fixed file-preparation worker emits no Call"
    );
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    assert_eq!(
        ready.local_call_receive_phase(1).unwrap(),
        MailboxHostCallReceivePhase::Claimed
    );
    assert!(ready.retained_received_call(1).is_none());
    assert!(matches!(
        ready.receive_call().await,
        Err(MailboxHostError::CallReceiveClaimed)
    ));
    let error = host.finish_local_startup_cleanup().await.unwrap_err();
    eprintln!(
        "actual mailbox Call cleanup phase: {:?}",
        host.local_startup_cleanup_phase()
    );
    if let MailboxHostError::Source(cause) = &error {
        eprintln!(
            "actual mailbox Call cleanup native kind/cause: {:?} / {:?}",
            cause.kind(),
            cause
        );
    } else {
        eprintln!("actual mailbox Call cleanup refusal: {error:?}");
    }
    assert!(
        matches!(&error, MailboxHostError::Source(error) if error.kind() == io::ErrorKind::InvalidData)
    );
    let mut actual: &dyn std::error::Error = &error;
    while let Some(source) = actual.source() {
        actual = source;
    }
    assert_eq!(actual.to_string(), "original fixed guest process refused");
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    assert_eq!(physical.native_exit_code_for_test(), Some(0));
    assert!(ready.retained_received_call(1).is_none());
    assert_eq!(ready.monotonic_deadline(), cut);
    let error = host.finish_local_startup_cleanup().await.unwrap_err();
    assert!(
        matches!(&error, MailboxHostError::Source(error) if error.kind() == io::ErrorKind::InvalidData)
    );
    println!("mailbox canceled actual-Call-read witness: real pinned original Ready starts actual native read; fixed worker emits no Call, factory cancellation retains claim/job/no complete alias or retry. Same original attachment EOF/direct wait0 consumes all original native jobs, retains actual transport cancellation refusal on repeat with Joined DATA/full hold/first cut unchanged. No positive Call/source/request/credential/VM/provider/paid/accounting qualification");
}

fn call_current(cut: Instant) -> Result<(), MailboxHostError> {
    if Instant::now() >= cut {
        return Err(MailboxHostError::Expired);
    }
    Ok(())
}
