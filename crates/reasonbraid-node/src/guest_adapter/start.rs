//! Fixed original-host start on an owned thread; no guest or SDK invocation.
use std::io;
use std::thread;

use super::execution::{Control, Execution, Returned, Stop};
use crate::GuestFixtureAttachment;

/// One start/stop channel bound to the original execution. Cloning this control
/// cannot create a second execution, reservation, deadline or dispatch allowance.
#[derive(Clone)]
pub struct GuestFixtureStartControl(Control);
impl GuestFixtureStartControl {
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
pub struct GuestFixtureStartResult {
    attachment: GuestFixtureAttachment,
    error: Option<io::Error>,
}
impl GuestFixtureStartResult {
    pub fn attachment(&self) -> &GuestFixtureAttachment {
        &self.attachment
    }
    pub fn error(&self) -> Option<&io::Error> {
        self.error.as_ref()
    }
    pub fn into_parts(self) -> (Option<io::Error>, GuestFixtureAttachment) {
        (self.error, self.attachment)
    }
}

/// Thread creation refused without consuming the original attachment.
#[derive(Debug)]
pub struct GuestFixtureStartError {
    error: io::Error,
    attachment: Box<GuestFixtureAttachment>,
}
impl GuestFixtureStartError {
    pub fn into_parts(self) -> (io::Error, GuestFixtureAttachment) {
        (self.error, *self.attachment)
    }
}
impl std::fmt::Display for GuestFixtureStartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "guest fixture start thread refused: {}", self.error)
    }
}
impl std::error::Error for GuestFixtureStartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

type OriginalThread = Execution<GuestFixtureAttachment, GuestFixtureStartResult>;

/// Fixed start execution, retaining its actual handle and original result.
/// No supplied function/script is accepted. This component starts only the
/// original host turn; guest/source/SDK execution is not connected yet.
/// Drop requests stop and joins; unresolved execution has no detached fallback.
#[must_use = "consume original start join/result before handoff"]
pub struct GuestFixtureStartExecution {
    execution: Option<OriginalThread>,
    joined: Option<thread::Result<GuestFixtureStartResult>>,
}
impl std::fmt::Debug for GuestFixtureStartExecution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestFixtureStartExecution { private original thread custody }")
    }
}
impl GuestFixtureStartExecution {
    /// Create one thread waiting for its original start signal. Opens no
    /// runtime profile, launches no child and writes no host boundary yet.
    pub fn spawn(attachment: GuestFixtureAttachment) -> Result<Self, GuestFixtureStartError> {
        match Execution::spawn(attachment, start_original) {
            Ok(execution) => Ok(Self {
                execution: Some(execution),
                joined: None,
            }),
            Err(error) => Err(GuestFixtureStartError {
                error: error.error,
                attachment: Box::new(error.owner),
            }),
        }
    }

    pub fn control(&self) -> Option<GuestFixtureStartControl> {
        self.execution
            .as_ref()
            .map(|execution| GuestFixtureStartControl(execution.control()))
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
    pub fn joined_result(&self) -> Option<&thread::Result<GuestFixtureStartResult>> {
        self.joined.as_ref()
    }

    /// Blocking actual join. Keep this off an async reactor thread while the
    /// execution may still be waiting. A native panic remains a join error.
    pub fn join(&mut self) -> &thread::Result<GuestFixtureStartResult> {
        if self.joined.is_none() {
            let execution = self.execution.take().expect("original execution retained");
            self.joined = Some(execution.into_result().map(|returned| match returned {
                Returned::NotStarted(attachment) => GuestFixtureStartResult {
                    attachment,
                    error: None,
                },
                Returned::Value(result) => result,
            }));
        }
        self.joined.as_ref().expect("actual original join consumed")
    }

    /// Transfer actual result custody after join, with no accounting side effect.
    pub fn into_result(mut self) -> thread::Result<GuestFixtureStartResult> {
        self.join();
        self.joined.take().expect("actual original result retained")
    }
}

fn start_original(mut attachment: GuestFixtureAttachment, stop: Stop) -> GuestFixtureStartResult {
    if stop.requested() {
        return GuestFixtureStartResult {
            attachment,
            error: None,
        };
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let error = match runtime {
        Err(error) => Some(error),
        Ok(runtime) => {
            if stop.requested() {
                return GuestFixtureStartResult {
                    attachment,
                    error: None,
                };
            }
            // Use the original absolute cut, including time already spent queued.
            // The timeout borrows attachment; it cannot strand the prepared owner.
            let remaining = (attachment.run().deadline() - chrono::Utc::now())
                .to_std()
                .unwrap_or_default();
            runtime.block_on(async {
                tokio::time::timeout(remaining, attachment.begin())
                    .await
                    .err()
                    .map(|_| {
                        io::Error::new(io::ErrorKind::TimedOut, "original host start cut expired")
                    })
            })
        }
    };
    GuestFixtureStartResult { attachment, error }
}
