//! Original once execution publication. Bytes prove no VM or paid source start.
use super::{
    failure, open, ready_alias, wait, Job, NativeJob, PreparedMailboxHostReady, ReadySlot,
};
use crate::channel::MailboxLeasePin;
use crate::node::mailbox::host::startup::mailbox_operator_sources::{
    check as check_operator, OperatorFiles, OperatorSlot,
};
use crate::{
    HeldGuestMailboxProfile, MailboxHostError, MailboxWireMetadata, MailboxWireMetadataResult,
    MailboxWireOperation, PreparedMailboxExchange, PreparedMailboxHostOperatorSources,
};
use sha2::{Digest, Sha256};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

pub(super) struct ExecutionSlot {
    operator: Arc<OperatorSlot>,
    native: Job,
    metadata: OnceLock<Arc<MailboxWireMetadata>>,
    frame: OnceLock<Arc<ExecutionFrame>>,
    published: AtomicBool,
}
// Native closure retains only terminal files/channel/pair/bytes/cut. No Node,
// Host/Startup or slot backreference, including through the shared file guards.
struct ExecutionFrame {
    physical: Arc<crate::node::host_admission::MailboxChannel>,
    profile: Arc<HeldGuestMailboxProfile>,
    operator: Arc<OperatorFiles>,
    pin: Arc<MailboxLeasePin>,
    bytes: Vec<u8>,
    cut: Instant,
}
impl ExecutionFrame {
    fn check(&self) -> io::Result<()> {
        self.profile.check_source()?;
        self.operator.check()?;
        self.pin
            .check_current()
            .map_err(|error| io::Error::new(io::ErrorKind::PermissionDenied, error))?;
        self.physical.check_ready(self.cut)
    }
    fn publish(&self) -> io::Result<()> {
        self.check()?;
        self.physical.send_execution(&self.bytes, self.cut)?;
        self.check()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostExecutionPhase {
    Unclaimed,
    Claimed,
    Published,
}
/// Same actual Ready/once publication/frame/job and fresh exchange data. No
/// Clone/serde/DATA constructor or VM acceptance/source/paid/accounting proof.
#[must_use = "retain actual execution publication and native jobs through cleanup"]
pub struct PreparedMailboxHostExecutionPublication {
    ready: PreparedMailboxHostReady,
    slot: Arc<ExecutionSlot>,
}
impl std::fmt::Debug for PreparedMailboxHostExecutionPublication {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(
            "PreparedMailboxHostExecutionPublication { original bytes; no VM/source proof }",
        )
    }
}
fn alias(
    ready: &PreparedMailboxHostReady,
    slot: Arc<ExecutionSlot>,
) -> PreparedMailboxHostExecutionPublication {
    PreparedMailboxHostExecutionPublication {
        ready: ready_alias(&ready.input, ready.slot.clone()),
        slot,
    }
}
fn frame(ready: &PreparedMailboxHostReady) -> Result<Vec<u8>, MailboxHostError> {
    let startup = &ready
        .input
        .clock
        .child
        .launch
        .channel
        .environment
        .sources
        .startup;
    let payload=serde_json::to_vec(&serde_json::json!({"protocol":5,"kind":"guest_mailbox_execute",
        "scope_id":startup.host.context.scope,"input_sha256":format!("{:x}",Sha256::digest(startup.host.context.run.encoded_payload()))}))
        .map_err(|_|MailboxHostError::StartupData)?;
    if payload.is_empty() || payload.len() > crate::HOST_CONTROL_FRAME_BYTES {
        return Err(MailboxHostError::StartupData);
    }
    let mut bytes = Vec::with_capacity(payload.len() + 4);
    bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&payload);
    Ok(bytes)
}
async fn check(
    ready: &PreparedMailboxHostReady,
    slot: &Arc<ExecutionSlot>,
) -> Result<(), MailboxHostError> {
    if !ready
        .slot
        .execution
        .get()
        .is_some_and(|actual| Arc::ptr_eq(actual, slot))
    {
        return Err(MailboxHostError::ExecutionIncomplete);
    }
    let startup = &ready
        .input
        .clock
        .child
        .launch
        .channel
        .environment
        .sources
        .startup;
    ready.check_local().await?;
    check_operator(startup, &slot.operator).await?;
    ready.check_local().await?;
    let frame = slot
        .frame
        .get()
        .ok_or(MailboxHostError::ExecutionIncomplete)?;
    frame.check().map_err(MailboxHostError::Source)?;
    frame
        .physical
        .check_execution(&frame.bytes, frame.cut)
        .map_err(MailboxHostError::Source)
}
impl crate::Node {
    /// Publish once from this Node's actual Ready and same-original operator
    /// holder, after fresh central/local gates. Worker acceptance/VM/source use
    /// are separate. Failure/cancel retains claimed state and original maximum.
    pub async fn publish_mailbox_execution(
        &self,
        ready: &PreparedMailboxHostReady,
        operator: &PreparedMailboxHostOperatorSources,
    ) -> Result<PreparedMailboxHostExecutionPublication, MailboxHostError> {
        let child = &ready.input.clock.child;
        let startup = &child.launch.channel.environment.sources.startup;
        if !startup.attachment().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let slot = Arc::new(ExecutionSlot {
            operator: operator.source_slot(startup)?,
            native: OnceLock::new(),
            metadata: OnceLock::new(),
            frame: OnceLock::new(),
            published: AtomicBool::new(false),
        });
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ExecutionIncomplete)?;
            open(&child.slot)?;
            ready
                .slot
                .execution
                .set(slot.clone())
                .map_err(|_| MailboxHostError::ExecutionClaimed)?;
        }
        ready.check_local().await?;
        check_operator(startup, &slot.operator).await?;
        let command = startup.host.context.receive.data().command().as_parts();
        let input = command.input.as_parts();
        let captured = self
            .channel
            .prepare_mailbox_exchange(
                MailboxWireOperation::CheckStart {
                    command_id: command.command_id,
                },
                input.tenant_id,
                input.recipient_role,
            )
            .map_err(MailboxHostError::Exchange)?;
        let context = captured.context_data();
        if context.node_id != self.node_id || context.lease_epoch < command.lease_epoch {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let pin = Arc::new(captured.lease_pin());
        let reply = self
            .channel
            .send_prepared_mailbox_exchange(captured)
            .await
            .map_err(MailboxHostError::Exchange)?;
        let PreparedMailboxExchange::Metadata(metadata) = reply else {
            return Err(MailboxHostError::ExecutionIncomplete);
        };
        slot.metadata
            .set(Arc::new(*metadata))
            .map_err(|_| MailboxHostError::ExecutionIncomplete)?;
        if !matches!(
            slot.metadata
                .get()
                .expect("actual metadata retained")
                .result(),
            MailboxWireMetadataResult::StartChecked { .. }
        ) {
            return Err(MailboxHostError::ExecutionRefused);
        }
        ready.check_local().await?;
        check_operator(startup, &slot.operator).await?;
        ready.check_local().await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ExecutionIncomplete)?;
            open(&child.slot)?;
            let physical = child
                .launch
                .channel
                .slot
                .channel
                .get()
                .ok_or(MailboxHostError::ChannelIncomplete)?
                .clone();
            let owned = Arc::new(ExecutionFrame {
                physical,
                profile: startup
                    .startup
                    .profile
                    .get()
                    .ok_or(MailboxHostError::StartupIncomplete)?
                    .clone(),
                operator: slot.operator.terminal_files()?,
                pin,
                bytes: frame(ready)?,
                cut: ready.monotonic_deadline(),
            });
            owned.check().map_err(MailboxHostError::Source)?;
            slot.frame
                .set(owned.clone())
                .map_err(|_| MailboxHostError::ExecutionIncomplete)?;
            slot.native.get_or_init(|| {
                NativeJob::spawn("rb-mailbox-execute", move || owned.publish()).map_err(Arc::new)
            });
        }
        wait(&slot.native)
            .await
            .map_err(|error| failure(error, None))?;
        check(ready, &slot).await?;
        {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::ExecutionIncomplete)?;
            open(&child.slot)?;
            let frame = slot
                .frame
                .get()
                .ok_or(MailboxHostError::ExecutionIncomplete)?;
            frame.check().map_err(MailboxHostError::Source)?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)?;
            slot.published.store(true, Ordering::Release);
        }
        Ok(alias(ready, slot))
    }
}
impl PreparedMailboxHostReady {
    pub fn local_execution_phase(&self) -> MailboxHostExecutionPhase {
        match self.slot.execution.get() {
            None => MailboxHostExecutionPhase::Unclaimed,
            Some(slot) if slot.published.load(Ordering::Acquire) => {
                MailboxHostExecutionPhase::Published
            }
            Some(_) => MailboxHostExecutionPhase::Claimed,
        }
    }
    /// Retained actual exchange DATA even after a later check/write failed.
    pub fn execution_server_check_data(&self) -> Option<&MailboxWireMetadata> {
        self.slot.execution.get()?.metadata.get().map(Arc::as_ref)
    }
    pub fn retained_execution_publication(
        &self,
    ) -> Option<PreparedMailboxHostExecutionPublication> {
        let slot = self.slot.execution.get()?;
        slot.published
            .load(Ordering::Acquire)
            .then(|| alias(self, slot.clone()))
    }
}
impl PreparedMailboxHostExecutionPublication {
    pub fn monotonic_deadline(&self) -> Instant {
        self.ready.monotonic_deadline()
    }
    pub fn is_same_execution_publication(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.slot, &other.slot)
    }
    /// Local/source/pair as-of check only, never renewed central permission.
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        if !self.slot.published.load(Ordering::Acquire) {
            return Err(MailboxHostError::ExecutionIncomplete);
        }
        check(&self.ready, &self.slot).await
    }
    pub async fn finish_child_cleanup(&self) -> Result<(), MailboxHostError> {
        self.ready.finish_child_cleanup().await
    }
}
impl ReadySlot {
    pub(in super::super) async fn join_execution(&self) -> Result<(), Arc<io::Error>> {
        match self.execution.get() {
            Some(slot) if slot.native.get().is_some() => wait(&slot.native).await,
            _ => Ok(()),
        }
    }
    pub(in super::super) fn execution_joined(&self) -> bool {
        self.execution
            .get()
            .is_none_or(|slot| super::super::super::super::joined(&slot.native))
    }
}

#[cfg(test)]
pub(in crate::node::mailbox) async fn assert_execution_data_agreement(
    published: &PreparedMailboxHostExecutionPublication,
    input: &[u8],
) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let bytes = &published.slot.frame.get().unwrap().bytes;
    assert_eq!(
        u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize,
        bytes.len() - 4
    );
    let script="import sys,json;sys.path.insert(0,'scripts');from harness_mailbox_execute_wire import parse_execution;v=parse_execution(sys.stdin.buffer.read());json.dump([v.scope_id,v.input_sha256],sys.stdout)";
    let mut child = Command::new("python3")
        .args([
            "-B",
            "scripts/project_env.py",
            "python3",
            "-B",
            "-c",
            script,
        ])
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&bytes[4..]).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data: Vec<String> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data[0], published.ready.data().scope_id());
    assert_eq!(data[1], format!("{:x}", Sha256::digest(input)));
}
#[cfg(test)]
pub(in crate::node::mailbox) fn assert_execution_native_exit(
    ready: &PreparedMailboxHostReady,
    published: bool,
) {
    let physical = ready
        .input
        .clock
        .child
        .launch
        .channel
        .slot
        .channel
        .get()
        .unwrap();
    assert_eq!(
        physical.native_exit_code_for_test(),
        Some(if published { 1 } else { 0 })
    );
    if let Some(slot) = ready.slot.execution.get() {
        assert!(super::super::super::super::joined(&slot.native));
    }
}
