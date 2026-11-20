//! Cleanup of the same retained startup, including incomplete preparation.
use super::{MailboxHostAttachment, MailboxHostError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
pub(super) struct Lifecycle {
    gate: Mutex<()>,
    closing: AtomicBool,
    joined: AtomicBool,
}
impl Lifecycle {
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

    /// Recover only this host's actual claimed startup, including incomplete
    /// factories. No current admission or live work cut is needed to stop it.
    /// Cancellation retains the closing state/jobs for this same method to join.
    /// Joined is not successful preparation, dropped file guards or a refund.
    pub async fn finish_local_startup_cleanup(&self) -> Result<(), MailboxHostError> {
        let startup = self
            .host
            .startup
            .get()
            .ok_or(MailboxHostError::StartupIncomplete)?;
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
        result
    }
}
