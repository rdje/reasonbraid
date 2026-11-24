//! Anonymous, bounded readiness transport retaining original pending custody.
//! Readiness is data, never worker authentication or permission to dispatch.
use std::io;
use std::net::Shutdown;
use std::os::{fd::OwnedFd, unix::net::UnixStream};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::PendingHostCall;
use crate::HostCallHold;

/// Maximum encoded readiness JSON, excluding its four-byte big-endian length.
pub const HOST_CONTROL_FRAME_BYTES: usize = 4096;
mod transport;
pub(in crate::node::host_admission) use transport::{ControlChannel, ControlIo};
mod completion;
pub(in crate::node::host_admission) use completion::read_completion;
pub use completion::HostFixtureCompletion;
mod custody;
#[cfg(target_os = "macos")]
mod exec_hygiene;
mod offer;
pub(super) use offer::relative as relative_path;
pub(super) use offer::write_until;
mod prepared;
mod process;
pub(super) use process::receive_source_clock;
pub(super) use process::spawn_command;
mod mailbox_channel;
mod mailbox_environment;
pub(in crate::node) use mailbox_channel::{
    MailboxChannel, MailboxNextFrameFamily, MailboxSourceEndpoint, MailboxWorkerTerminalRead,
};
mod program;
pub(in crate::node) use mailbox_environment::{
    MailboxSourceBuilder, MailboxSourceEnvironment, MailboxSourceProcess, MailboxWorkerEnvironment,
};
mod raw_read;
pub(super) use program::WorkerProgram;
mod source;
mod system_source;
pub use offer::HostFixtureConfig;
pub use prepared::{HostFixturePrepareError, PreparedHostFixture};
pub use process::{HostFixtureProcessError, HostFixtureWorker, StoppedHostFixture};
pub(super) use source::{
    GuestWork, WorkerFiles, WorkerSource, GUEST_ACTIONS_BROKER_SCRIPT, GUEST_BROKER_SCRIPT,
    GUEST_SCRIPT, GUEST_SERIAL_BROKER_SCRIPT, GUEST_SOURCE_BROKER_SCRIPT,
    GUEST_SYSTEM_TASK_BROKER_SCRIPT, GUEST_TASK_BROKER_SCRIPT,
};
pub(in crate::node) use source::{
    MailboxInputDirectories, MailboxRequestFiles, MailboxWorkCertificate,
};
pub use system_source::{HostSystemSourceConfig, SystemSourceWorkerSources};

pub(super) const MAX_WAIT: Duration = Duration::from_secs(5);

/// A worker's bounded declaration, not measured usage or authenticated origin.
/// Unknown/duplicate fields, another protocol, kind, scope or call refuse.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HostControlReady {
    protocol: u8,
    kind: ReadyKind,
    scope_id: String,
    call_id: String,
    request_bytes: u64,
    output_tokens: u64,
    response_bytes: u64,
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ReadyKind {
    Ready,
}
impl HostControlReady {
    pub fn request_bytes(&self) -> u64 {
        self.request_bytes
    }
    pub fn output_tokens(&self) -> u64 {
        self.output_tokens
    }
    pub fn response_bytes(&self) -> u64 {
        self.response_bytes
    }
}

/// Node-side controller bound to one original pending call. Its anonymous pair
/// creates no filesystem path/listener and starts no process. No Clone/serde or
/// constructor accepting an arbitrary descriptor can replace this association.
/// Explicit cleanup retains a pending raw helper with this controller/call.
/// Drop attempts stop/cleanup; it supplies no receipt or release of conservative
/// journal/local holds. Retain an errored explicit owner through recovery.
#[must_use = "retain control/call custody until its lifecycle is resolved"]
pub struct HostCallControl<'turn> {
    turn: &'turn super::ActiveHostTurn,
    custody: custody::ControlCustody<'turn>,
    controller: Option<ControlChannel>,
    worker: Option<UnixStream>,
    received: bool,
    offered: bool,
    close_error: Option<io::Error>,
}
impl std::fmt::Debug for HostCallControl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostCallControl { private original-call channel }")
    }
}

/// Pair creation failed before endpoint transfer; the error retains the exact
/// pending call. It authorizes no retry, provider request or automatic refund.
#[derive(Debug)]
pub struct HostControlCreateError<'turn> {
    error: io::Error,
    pending: Box<PendingHostCall<'turn>>,
}
impl<'turn> HostControlCreateError<'turn> {
    pub fn into_parts(self) -> (io::Error, PendingHostCall<'turn>) {
        (self.error, *self.pending)
    }
}
impl std::fmt::Display for HostControlCreateError<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "host control creation failed: {}", self.error)
    }
}
impl std::error::Error for HostControlCreateError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl<'turn> PendingHostCall<'turn> {
    /// Create only the private transport. Fresh admission, a trusted launcher,
    /// actual-boundary checks and a durable Dispatch are separate requirements.
    pub fn prepare_control(self) -> Result<HostCallControl<'turn>, HostControlCreateError<'turn>> {
        match UnixStream::pair() {
            Ok(pair) => Ok(HostCallControl::from_pending_pair(self, pair)),
            Err(error) => Err(HostControlCreateError {
                error,
                pending: Box::new(self),
            }),
        }
    }
}
impl<'turn> HostCallControl<'turn> {
    pub(in crate::node::host_admission) fn from_pending_pair(
        pending: PendingHostCall<'turn>,
        (controller, worker): (UnixStream, UnixStream),
    ) -> Self {
        Self {
            turn: pending.bound_turn(),
            custody: custody::ControlCustody::Pending(pending),
            controller: Some(ControlChannel::legacy(controller)),
            worker: Some(worker),
            received: false,
            offered: false,
            close_error: None,
        }
    }

    pub(in crate::node::host_admission) fn from_pending_pipes(
        pending: PendingHostCall<'turn>,
        pipes: super::data_control::NodePipeControl,
    ) -> Self {
        Self {
            turn: pending.bound_turn(),
            custody: custody::ControlCustody::Pending(pending),
            controller: Some(ControlChannel::Pipes(Box::new(pipes))),
            worker: None,
            received: false,
            offered: false,
            close_error: None,
        }
    }

    fn has_worker_endpoint(&self) -> bool {
        self.worker.is_some()
            || self
                .controller
                .as_ref()
                .is_some_and(ControlChannel::has_pipe_stdin)
    }

    fn take_worker_stdio(&mut self) -> io::Result<std::process::Stdio> {
        // All managed fixed families require original pipes; public raw FD
        // transfer remains explicit and cannot become a managed fallback.
        self.controller
            .as_mut()
            .ok_or_else(|| refused("original managed pipe controller required"))?
            .take_pipe_stdin()
    }

    pub(in crate::node::host_admission) fn bound_turn(&self) -> &super::ActiveHostTurn {
        self.turn
    }
}
impl HostCallControl<'_> {
    pub fn hold(&self) -> &HostCallHold {
        self.custody.hold()
    }

    /// Transfer the original worker endpoint once, for a future trusted launcher.
    /// It is close-on-exec by default; the launcher must explicitly pass only this
    /// endpoint to its owned fixed worker, never to a guest/provider child. This
    /// method neither starts nor authenticates that worker.
    pub fn take_worker_fd(&mut self) -> io::Result<OwnedFd> {
        self.worker
            .take()
            .map(OwnedFd::from)
            .ok_or_else(|| refused("worker endpoint already transferred"))
    }

    /// Read one readiness frame under an absolute deadline no more than five
    /// seconds away. This is blocking I/O: an async launcher must use a blocking
    /// task. Any failure closes/poisons the controller; no second read/retry.
    /// Pending isolated-read cleanup keeps its original controller/call held;
    /// use `finish_control_cleanup` while retaining this owner.
    /// Receipt checks only declared extents against original hold byte/output
    /// caps. It proves no token usage, worker origin, current admission or spend.
    pub fn receive_ready(&mut self, deadline: Instant) -> io::Result<HostControlReady> {
        let result = self.read_ready(deadline);
        match result {
            Ok(ready) => Ok(ready),
            Err(error) => {
                self.close_channel();
                Err(super::data_control::with_cleanup(
                    error,
                    self.close_error.take(),
                ))
            }
        }
    }

    /// Stop this original control and consume any pending isolated raw reader.
    /// On error retain this controller/call and retry cleanup only. No readiness
    /// replay, provider outcome, usage, refund or new admission follows.
    pub fn finish_control_cleanup(&mut self) -> io::Result<()> {
        self.close_channel();
        self.close_error.take().map_or(Ok(()), Err)
    }

    fn close_channel(&mut self) {
        if let Some(stream) = self.controller.as_ref() {
            if let Err(error) = stream.shutdown(Shutdown::Both) {
                self.close_error = Some(match self.close_error.take() {
                    Some(prior) => super::data_control::with_cleanup(prior, Some(error)),
                    None => error,
                });
            }
        }
        if !self
            .controller
            .as_ref()
            .is_some_and(ControlChannel::has_pending_read)
        {
            self.controller.take();
        }
        self.worker.take();
    }

    fn read_ready(&mut self, deadline: Instant) -> io::Result<HostControlReady> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if self.received
            || self.has_worker_endpoint()
            || remaining.is_zero()
            || remaining > MAX_WAIT
        {
            return Err(refused("invalid readiness state or deadline"));
        }
        self.received = true;
        let stream = self
            .controller
            .as_mut()
            .ok_or_else(|| refused("closed host controller"))?;
        let mut prefix = [0; 4];
        read_until(stream, &mut prefix, deadline)?;
        let length = u32::from_be_bytes(prefix) as usize;
        if length == 0 || length > HOST_CONTROL_FRAME_BYTES {
            return Err(refused("invalid readiness extent"));
        }
        let mut bytes = vec![0; length];
        read_until(stream, &mut bytes, deadline)?;
        let ready: HostControlReady =
            serde_json::from_slice(&bytes).map_err(|_| refused("invalid readiness frame"))?;
        let hold = self.custody.hold();
        if ready.protocol != 1
            || ready.scope_id != hold.scope_id
            || ready.call_id != hold.call_id
            || ready.request_bytes == 0
            || ready.request_bytes > hold.maximum.request_bytes()
            || ready.output_tokens == 0
            || Some(ready.output_tokens) > hold.maximum.dimensions().output_tokens
            || ready.response_bytes == 0
            || ready.response_bytes > hold.maximum.response_bytes()
        {
            return Err(refused("readiness does not match original call bounds"));
        }
        Ok(ready)
    }
}

fn refused(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}
fn read_until(stream: &impl ControlIo, bytes: &mut [u8], deadline: Instant) -> io::Result<()> {
    stream.read_startup(bytes, deadline)
}
