//! Cleanup of the same retained startup, including incomplete preparation.
use super::{MailboxHostAttachment, MailboxHostError, Startup};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
pub(super) struct Lifecycle {
    gate: Mutex<()>,
    closing: AtomicBool,
    joined: AtomicBool,
}
impl Lifecycle {
    fn closed() -> Self {
        Self {
            closing: AtomicBool::new(true),
            ..Self::default()
        }
    }
    pub(super) fn check_open(&self) -> Result<(), MailboxHostError> {
        if self.closing.load(Ordering::Acquire) {
            return Err(MailboxHostError::StartupClosed);
        }
        Ok(())
    }
    /// Serialize registration, synchronous resource construction and completion
    /// with close. Never retain this guard across an await or native job wait.
    pub(super) fn preparing(&self) -> Result<MutexGuard<'_, ()>, MailboxHostError> {
        let guard = self
            .gate
            .lock()
            .map_err(|_| MailboxHostError::StartupIncomplete)?;
        self.check_open()?;
        Ok(guard)
    }
    fn close(&self) -> Result<(), MailboxHostError> {
        let _guard = self
            .gate
            .lock()
            .map_err(|_| MailboxHostError::StartupIncomplete)?;
        self.closing.store(true, Ordering::Release);
        Ok(())
    }
}

/// Actual drain observation only; file guards can remain until owner drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostStartupCleanupPhase {
    Unclaimed,
    Closing,
    Joined,
}

/// Sealed completion of the same actual native cleanup walk, with its retained
/// producer diagnostic kept separate from the completed stop/join. No public
/// constructor, phase conversion, execution permission or resource credit.
#[must_use]
pub(in crate::node::mailbox) struct JoinedMailboxStartup {
    _startup: Arc<Startup>,
    failure: Option<Arc<MailboxHostError>>,
}
impl JoinedMailboxStartup {
    pub(in crate::node::mailbox) fn failure(&self) -> Option<&MailboxHostError> {
        self.failure.as_deref()
    }
    pub(in crate::node::mailbox) fn failure_arc(&self) -> Option<Arc<MailboxHostError>> {
        self.failure.clone()
    }
}

// Only the original closed registration and actual native walk produce this
// internal observation. It is never accepted from a caller or published phase.
struct StartupDrain {
    startup: Arc<Startup>,
    joined: bool,
    result: Result<(), MailboxHostError>,
}

impl MailboxHostAttachment {
    /// Refusal only: close the same registration gate without claiming a join.
    pub(in crate::node::mailbox::host) fn close_startup_registration(
        &self,
    ) -> Result<(), MailboxHostError> {
        if let Some(startup) = self.host.startup.get() {
            startup.lifecycle.close()?;
        }
        Ok(())
    }

    pub fn local_startup_cleanup_phase(&self) -> MailboxHostStartupCleanupPhase {
        match self.host.startup.get() {
            Some(startup) if startup.lifecycle.joined.load(Ordering::Acquire) => {
                MailboxHostStartupCleanupPhase::Joined
            }
            Some(startup) if startup.lifecycle.closing.load(Ordering::Acquire) => {
                MailboxHostStartupCleanupPhase::Closing
            }
            _ => MailboxHostStartupCleanupPhase::Unclaimed,
        }
    }

    /// Close this host's actual startup registration, including before its first
    /// poll. If cleanup wins the once slot, publish a closed native owner that
    /// prevents any later startup factory from registering. Otherwise drain the
    /// existing actual owner. No admission or live work cut is needed to stop it.
    /// Cancellation retains the closing state/jobs for this same method to join.
    /// Joined is not successful preparation, dropped file guards or a refund.
    pub async fn finish_local_startup_cleanup(&self) -> Result<(), MailboxHostError> {
        self.drain_local_startup_cleanup().await?.result
    }

    /// The private cycle integration needs actual join completion separately
    /// from a prior source/job failure preserved by the public cleanup API.
    pub(in crate::node::mailbox) async fn join_local_startup_cleanup(
        &self,
    ) -> Result<JoinedMailboxStartup, MailboxHostError> {
        let drained = self.drain_local_startup_cleanup().await?;
        if !drained.joined {
            return Err(drained
                .result
                .err()
                .unwrap_or(MailboxHostError::StartupCleanupIncomplete));
        }
        Ok(JoinedMailboxStartup {
            _startup: drained.startup,
            failure: drained.result.err().map(Arc::new),
        })
    }

    async fn drain_local_startup_cleanup(&self) -> Result<StartupDrain, MailboxHostError> {
        let startup = self.host.startup.get_or_init(|| {
            Arc::new(Startup {
                lifecycle: Lifecycle::closed(),
                ..Startup::new()
            })
        });
        startup.lifecycle.close()?;
        #[cfg(unix)]
        let (joined, result) = match startup.sources.get() {
            Some(sources) => super::sources::finish_cleanup(sources).await,
            None => (true, Ok(())),
        };
        #[cfg(not(unix))]
        let (joined, result) = (true, Ok(()));
        if joined {
            startup.lifecycle.joined.store(true, Ordering::Release);
        }
        Ok(StartupDrain {
            startup: startup.clone(),
            joined,
            result,
        })
    }
}
