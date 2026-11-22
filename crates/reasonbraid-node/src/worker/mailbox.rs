//! Serialized original mailbox progress; no execution owner belongs to a tick.
use super::{Node, NodeError, WorkerError};
use crate::{
    HeldMailboxWorkerConfig, MailboxHostError, MailboxWorkerController, MailboxWorkerProgress,
};
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use tokio::sync::Mutex;

pub(super) struct MailboxRuntime {
    controller: Mutex<MailboxWorkerController>,
}
impl MailboxRuntime {
    pub(super) fn new(node: &Node, settings: HeldMailboxWorkerConfig) -> Self {
        Self {
            controller: Mutex::new(node.mailbox_worker_controller(settings)),
        }
    }
    pub(super) async fn progress(&self) -> Option<MailboxWorkerProgress> {
        self.controller.lock().await.progress()
    }
    #[cfg(test)]
    pub(super) async fn failure_for_test(&self) -> Option<std::sync::Arc<MailboxHostError>> {
        self.controller.lock().await.first_failure_for_test()
    }
    // Erase this scheduling observer at the normal Worker boundary. Its deeply
    // nested cycle future remains inside the same retained native controller;
    // callers do not inherit its layout or own its pending operations.
    pub(super) fn progress_tick<'a>(
        &'a self,
        node: &'a Node,
    ) -> Pin<Box<dyn Future<Output = Result<(), WorkerError>> + Send + 'a>> {
        Box::pin(async move {
            let mut controller = self.controller.lock().await;
            let result = controller.advance().await.map_err(|_| ());
            let progress = match result {
                Ok(progress) => progress,
                Err(()) => {
                    return Err(WorkerError::Mailbox(
                        controller.last_error_arc().expect("actual retained error"),
                    ))
                }
            };
            if matches!(
                progress,
                MailboxWorkerProgress::Deferred | MailboxWorkerProgress::ReportDeferred
            ) && !node.is_schedulable().await
            {
                // Current native state requests reconciliation, never unused credit
                // or a retry of execution. The same actual cycle remains retained.
                return Err(WorkerError::Node(NodeError::NotSchedulable));
            }
            Ok(())
        })
    }
}

pub(super) fn calls_for_reconcile(error: &MailboxHostError) -> bool {
    // Follow actual typed causes, including Claim/Receipt/Report wrappers. A
    // source/policy/version/wire/storage failure is not repaired by a handshake.
    let mut cause: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(error) = cause {
        if let Some(exchange) = error.downcast_ref::<crate::MailboxExchangeError>() {
            return matches!(
                exchange,
                crate::MailboxExchangeError::NotAuthenticated
                    | crate::MailboxExchangeError::SessionChanged
                    | crate::MailboxExchangeError::Transport
                    | crate::MailboxExchangeError::Timeout
                    | crate::MailboxExchangeError::Http { .. }
            );
        }
        cause = error.source();
    }
    false
}
