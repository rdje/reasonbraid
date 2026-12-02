//! Retained actual next-frame read; family DATA never supplies completion.
use super::{
    MailboxHostAttachment, MailboxHostError, MailboxHostStartupController, Node,
    OriginalMailboxHandoff, Retained,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostNextKind {
    Call,
    Terminal,
}
/// Sealed observation from one actual read, not a Call or terminal owner.
/// Full original validators and current gates still govern the selected path.
pub struct MailboxHostNextStep {
    kind: MailboxHostNextKind,
}
impl MailboxHostNextStep {
    pub fn kind(&self) -> MailboxHostNextKind {
        self.kind
    }
}
impl std::fmt::Debug for MailboxHostNextStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostNextStep { actual frame family DATA; no completion }")
    }
}
#[must_use = "retain actual next-read operation through receive or original root cleanup"]
pub struct MailboxHostNextController {
    _node: Node,
    _started: Arc<OriginalMailboxHandoff>,
    host: MailboxHostAttachment,
    receive: Retained<MailboxHostNextStep>,
}
impl std::fmt::Debug for MailboxHostNextController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostNextController { actual retained next-frame read }")
    }
}
impl MailboxHostNextController {
    pub(super) fn failure(&self) -> Option<Arc<MailboxHostError>> {
        self.receive.error_arc()
    }
    pub(super) fn close_observers(&mut self) {
        self.receive.close_pending();
    }
    pub fn result(&self) -> Option<Result<&MailboxHostNextStep, &MailboxHostError>> {
        self.receive.result()
    }
    /// Resume this same original read after a borrowed observer is canceled.
    /// Both success and failure remain the first result, without another read.
    pub async fn receive(&mut self) -> Result<&MailboxHostNextStep, &MailboxHostError> {
        self.receive.wait().await
    }
    /// Drop a pending observer before joining the original entire root. This
    /// closes the operation, not a producer outcome or resource-credit proof.
    pub async fn finish_root_cleanup(&mut self) -> Result<(), MailboxHostError> {
        self.close_observers();
        self.host.finish_local_startup_cleanup().await
    }
    #[cfg(test)]
    pub(in crate::node::mailbox) fn pause_after_read_for_test(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<()>,
        std::sync::mpsc::Sender<()>,
    ) {
        self._started.ready().pause_next_after_read_for_test()
    }
}
impl<S> MailboxHostStartupController<S> {
    /// Construct only from successful actual startup, never a phase/row/ordinal.
    /// Starts no native read until receive; duplicate underlying reads refuse.
    pub fn next_step_controller(&self) -> Result<MailboxHostNextController, MailboxHostError> {
        let started = self
            .startup
            .result()
            .and_then(Result::ok)
            .ok_or(MailboxHostError::StartupIncomplete)?
            .handoff()
            .clone();
        let host = self.host();
        if host.local_startup_cleanup_phase() != crate::MailboxHostStartupCleanupPhase::Unclaimed {
            return Err(MailboxHostError::StartupClosed);
        }
        let actual = started.clone();
        Ok(MailboxHostNextController {
            _node: self._node.clone(),
            _started: started,
            host,
            receive: Retained::new(async move {
                let kind = actual.ready().receive_next_step().await?;
                Ok(MailboxHostNextStep { kind })
            }),
        })
    }
}
