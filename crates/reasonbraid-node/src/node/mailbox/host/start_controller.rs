//! Keep the actual startup future outside a cancelable worker tick.
use super::{
    MailboxHostAttachment, MailboxHostError, MailboxHostLocalIntent, Node, StartedMailboxHost,
};
use std::{future::Future, pin::Pin, sync::Arc};

type Starting = Pin<Box<dyn Future<Output = Result<StartedMailboxHost, MailboxHostError>> + Send>>;
enum State {
    Starting(Starting),
    Finished(Result<StartedMailboxHost, MailboxHostError>),
}

/// One real intent and its once-only startup future. Canceling a borrowed start
/// observer preserves the future here; it never re-enters a claimed factory.
/// No Clone, serde or history constructor. Keep this owner through Call handling
/// and original cleanup. Node retains the actual native owners independently.
#[must_use = "retain the original controller through startup and cleanup"]
pub struct MailboxHostStartupController {
    // Keep the actual registry alive even after the startup future completes.
    _node: Node,
    intent: Arc<MailboxHostLocalIntent>,
    state: State,
}
impl std::fmt::Debug for MailboxHostStartupController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostStartupController { retained original startup; no terminal proof }")
    }
}
impl MailboxHostStartupController {
    pub fn intent(&self) -> &MailboxHostLocalIntent {
        &self.intent
    }
    pub fn host(&self) -> MailboxHostAttachment {
        self.intent.attachment()
    }
    /// Borrow only the actual completed first result. Pending is not a terminal
    /// observation or permission to construct another startup.
    pub fn result(&self) -> Option<Result<&StartedMailboxHost, &MailboxHostError>> {
        match &self.state {
            State::Starting(_) => None,
            State::Finished(result) => Some(result.as_ref()),
        }
    }

    /// Await the same original future. Dropping this borrowed observer does not
    /// drop that future. Once finished, return the same borrowed result, including
    /// its first failure; no new attempt, lifetime, hold or permission is created.
    pub async fn start(&mut self) -> Result<&StartedMailboxHost, &MailboxHostError> {
        if let State::Starting(future) = &mut self.state {
            let result = future.as_mut().await;
            self.state = State::Finished(result);
        }
        match &self.state {
            State::Finished(result) => result.as_ref(),
            State::Starting(_) => unreachable!("the awaited startup result was retained"),
        }
    }

    /// Cancel an unfinished observer before joining the original startup owners.
    /// That explicit stop closes this controller; it is not a producer outcome.
    /// A previously completed first result stays exact. Cleanup errors/cancellation
    /// retain the same actual host for another cleanup call, never another start.
    pub async fn finish_cleanup(&mut self) -> Result<(), MailboxHostError> {
        if matches!(self.state, State::Starting(_)) {
            self.state = State::Finished(Err(MailboxHostError::Closing));
        }
        self.host().finish_local_startup_cleanup().await
    }
}

impl Node {
    /// Retain an actual local intent, not a command ID or copied journal DATA.
    /// Construction validates provenance and the operator's relative profile name;
    /// only start polls the original factory and its fresh admission checks.
    pub fn mailbox_host_startup_controller(
        &self,
        intent: MailboxHostLocalIntent,
        startup_profile: &str,
    ) -> Result<MailboxHostStartupController, MailboxHostError> {
        if !intent.attachment().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        crate::configuration_path::relative(startup_profile).map_err(MailboxHostError::Source)?;
        let intent = Arc::new(intent);
        let original = intent.clone();
        let node = self.clone();
        let profile = startup_profile.to_owned();
        let future = Box::pin(async move { node.start_mailbox_host(&original, &profile).await });
        Ok(MailboxHostStartupController {
            _node: self.clone(),
            intent,
            state: State::Starting(future),
        })
    }
}
