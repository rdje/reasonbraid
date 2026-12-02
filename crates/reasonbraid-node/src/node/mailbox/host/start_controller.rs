//! Keep the actual startup future outside a cancelable worker tick.
use super::start::OriginalMailboxHandoff;
use super::{
    MailboxHostAttachment, MailboxHostError, MailboxHostLocalIntent, Node,
    PreparedMailboxHostStartup, PreparedSystemMailboxHostStartup, StartedMailboxHost,
};
use std::sync::Arc;
mod retained;
pub(in crate::node::mailbox) use retained::Retained;
mod call_controller;
mod host_cycle;
mod next_controller;
pub use call_controller::{
    MailboxHostCallController, MailboxHostReportController, ReadyMailboxHostCall,
};
pub use host_cycle::{MailboxHostCycleController, MailboxHostCyclePhase};
pub use next_controller::{MailboxHostNextController, MailboxHostNextKind, MailboxHostNextStep};

/// One real intent and its once-only startup future. Canceling a borrowed start
/// observer preserves the future here; it never re-enters a claimed factory.
/// No Clone, serde or history constructor. Keep this owner through Call handling
/// and original cleanup. Node retains the actual native owners independently.
#[must_use = "retain the original controller through startup and cleanup"]
pub struct MailboxHostStartupController<S = PreparedMailboxHostStartup> {
    // Keep the actual registry alive even after the startup future completes.
    _node: Node,
    intent: Arc<MailboxHostLocalIntent>,
    startup: Retained<Arc<StartedMailboxHost<S>>>,
}
impl<S> std::fmt::Debug for MailboxHostStartupController<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostStartupController { retained original startup; no terminal proof }")
    }
}
impl<S> MailboxHostStartupController<S> {
    pub fn intent(&self) -> &MailboxHostLocalIntent {
        &self.intent
    }
    pub fn host(&self) -> MailboxHostAttachment {
        self.intent.attachment()
    }
    /// Borrow only the actual completed first result. Pending is not a terminal
    /// observation or permission to construct another startup.
    pub fn result(&self) -> Option<Result<&StartedMailboxHost<S>, &MailboxHostError>> {
        self.startup.result().map(|result| result.map(Arc::as_ref))
    }

    /// Await the same original future. Dropping this borrowed observer does not
    /// drop that future. Once finished, return the same borrowed result, including
    /// its first failure; no new attempt, lifetime, hold or permission is created.
    pub async fn start(&mut self) -> Result<&StartedMailboxHost<S>, &MailboxHostError> {
        self.startup.wait().await.map(Arc::as_ref)
    }

    /// Cancel an unfinished observer before joining the original startup owners.
    /// That explicit stop closes this controller; it is not a producer outcome.
    /// A previously completed first result stays exact. Cleanup errors/cancellation
    /// retain the same actual host for another cleanup call, never another start.
    pub async fn finish_cleanup(&mut self) -> Result<(), MailboxHostError> {
        self.startup.close_pending();
        self.host().finish_local_startup_cleanup().await
    }
    pub(in crate::node::mailbox) async fn join_cleanup(
        &mut self,
    ) -> Result<super::startup::JoinedMailboxStartup, MailboxHostError> {
        self.startup.close_pending();
        self.host().join_local_startup_cleanup().await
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
        self.retain_mailbox_startup(intent, startup_profile, |node, intent, profile| {
            Retained::new(async move {
                node.start_mailbox_host(&intent, &profile)
                    .await
                    .map(Arc::new)
            })
        })
    }

    /// Retain the original system startup using its protected version 2 profile.
    /// The first startup future and cleanup owners follow the same controller rules.
    pub fn system_mailbox_host_startup_controller(
        &self,
        intent: MailboxHostLocalIntent,
        startup_profile: &str,
    ) -> Result<MailboxHostStartupController<PreparedSystemMailboxHostStartup>, MailboxHostError>
    {
        self.retain_mailbox_startup(intent, startup_profile, |node, intent, profile| {
            Retained::new(async move {
                node.start_system_mailbox_host(&intent, &profile)
                    .await
                    .map(Arc::new)
            })
        })
    }

    fn mailbox_worker_startup_controller(
        &self,
        intent: MailboxHostLocalIntent,
        settings: &crate::MailboxWorkerConfig,
    ) -> Result<MailboxHostStartupController<()>, MailboxHostError> {
        self.retain_mailbox_startup(
            intent,
            settings.startup_profile(),
            |node, intent, profile| {
                if settings.system_trust() {
                    Retained::new(async move {
                        let started = node.start_system_mailbox_host(&intent, &profile).await?;
                        Ok(Arc::new(started.into_worker_handoff()))
                    })
                } else {
                    Retained::new(async move {
                        let started = node.start_mailbox_host(&intent, &profile).await?;
                        Ok(Arc::new(started.into_worker_handoff()))
                    })
                }
            },
        )
    }

    fn retain_mailbox_startup<S>(
        &self,
        intent: MailboxHostLocalIntent,
        startup_profile: &str,
        start: impl FnOnce(
            Node,
            Arc<MailboxHostLocalIntent>,
            String,
        ) -> Retained<Arc<StartedMailboxHost<S>>>,
    ) -> Result<MailboxHostStartupController<S>, MailboxHostError> {
        if !intent.attachment().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        crate::configuration_path::relative(startup_profile).map_err(MailboxHostError::Source)?;
        let intent = Arc::new(intent);
        let startup = start(self.clone(), intent.clone(), startup_profile.to_owned());
        Ok(MailboxHostStartupController {
            _node: self.clone(),
            intent,
            startup,
        })
    }
}
