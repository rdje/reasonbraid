//! Fixed original-host start on an owned thread; no guest or SDK invocation.
use std::io;
use std::thread;

use super::execution::{Control, Execution, Returned, Stop};
use crate::GuestTaskAttachment;

/// One start/stop channel bound to the original execution. Cloning this control
/// cannot create a second execution, reservation, deadline or dispatch allowance.
#[derive(Clone)]
pub struct GuestTaskStartControl(Control);
impl GuestTaskStartControl {
    /// Claim the one original start signal. Fresh admission still runs on the
    /// owning thread; successful publication is not a committed start receipt.
    pub fn start(&self) -> io::Result<()> {
        self.0.start()
    }
    /// Intent only. This neither interrupts a native wait nor confirms cleanup.
    pub fn request_stop(&self) {
        self.0.request_stop();
    }
}

/// Actual original attachment returned by the fixed start thread.
/// Root start status/error remains on the attachment; runtime/cut errors are
/// separate and cannot establish provider contact, unused work or a refund.
#[derive(Debug)]
pub struct GuestTaskStartResult {
    attachment: GuestTaskAttachment,
    error: Option<io::Error>,
}
impl GuestTaskStartResult {
    pub fn attachment(&self) -> &GuestTaskAttachment {
        &self.attachment
    }
    pub fn error(&self) -> Option<&io::Error> {
        self.error.as_ref()
    }
    pub fn into_parts(self) -> (Option<io::Error>, GuestTaskAttachment) {
        (self.error, self.attachment)
    }
}

/// Thread creation refused without consuming the original attachment.
#[derive(Debug)]
pub struct GuestTaskStartError {
    error: io::Error,
    attachment: Box<GuestTaskAttachment>,
}
impl GuestTaskStartError {
    pub fn into_parts(self) -> (io::Error, GuestTaskAttachment) {
        (self.error, *self.attachment)
    }
}
impl std::fmt::Display for GuestTaskStartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "guest task start thread refused: {}", self.error)
    }
}
impl std::error::Error for GuestTaskStartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

type OriginalThread = Execution<GuestTaskAttachment, GuestTaskStartResult>;

/// Fixed start execution, retaining its actual handle and original result.
/// No supplied function/script is accepted. This component starts only the
/// original host turn; guest/source/SDK execution is not connected yet.
/// Drop requests stop and joins; unresolved execution has no detached fallback.
#[must_use = "consume original start join/result before handoff"]
pub struct GuestTaskStartExecution {
    execution: Option<OriginalThread>,
    joined: Option<thread::Result<GuestTaskStartResult>>,
}
impl std::fmt::Debug for GuestTaskStartExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestTaskStartExecution { private original thread custody }")
    }
}
impl GuestTaskStartExecution {
    /// Create one thread waiting for its original start signal. Opens no
    /// runtime profile, launches no child and writes no host boundary yet.
    pub fn spawn(attachment: GuestTaskAttachment) -> Result<Self, GuestTaskStartError> {
        match Execution::spawn(attachment, start_original) {
            Ok(execution) => Ok(Self {
                execution: Some(execution),
                joined: None,
            }),
            Err(error) => Err(GuestTaskStartError {
                error: error.error,
                attachment: Box::new(error.owner),
            }),
        }
    }

    pub fn control(&self) -> Option<GuestTaskStartControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestTaskStartControl(execution.control()))
    }

    /// Nonblocking body-finished hint only. Thread-local destruction may still
    /// be pending, so this cannot establish cleanup or make join nonblocking.
    pub fn body_finished(&self) -> bool {
        self.joined.is_some()
            || self
                .execution
                .as_ref()
                .is_some_and(Execution::body_finished)
    }

    /// Nonblocking observation of an already consumed native join. This never
    /// attempts a join and cannot transfer the original result out of its owner.
    pub fn joined_result(&self) -> Option<&thread::Result<GuestTaskStartResult>> {
        self.joined.as_ref()
    }

    /// Blocking actual join. Keep this off an async reactor thread while the
    /// execution may still be waiting. A native panic remains a join error.
    pub fn join(&mut self) -> &thread::Result<GuestTaskStartResult> {
        if self.joined.is_none() {
            let execution = self.execution.take().expect("original execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(attachment) => GuestTaskStartResult {
                    attachment,
                    error: None,
                },
                Returned::Value(result) => result,
            }));
        }
        self.joined.as_ref().expect("actual original join consumed")
    }

    /// Transfer actual result custody after join, with no accounting side effect.
    pub fn into_result(mut self) -> thread::Result<GuestTaskStartResult> {
        self.join();
        self.joined.take().expect("actual original result retained")
    }
}

fn start_original(attachment: GuestTaskAttachment, stop: Stop) -> GuestTaskStartResult {
    let (attachment, error) = super::start_body::start_original(attachment, stop);
    GuestTaskStartResult { attachment, error }
}
