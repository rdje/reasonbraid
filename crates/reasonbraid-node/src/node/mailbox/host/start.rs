//! Compose actual retained startup owners through one current Node handoff.
use super::{
    MailboxHostError, MailboxHostLocalIntent, MailboxHostLocalPhase, Node,
    PreparedMailboxHostExecutionPublication, PreparedMailboxHostOperatorSources,
    PreparedMailboxHostReady, PreparedMailboxHostStartup,
};
use std::sync::Arc;

/// Actual startup, operator, Ready and published-frame custody from one Node
/// operation. No Clone, serde or public constructor. A joined publication proves
/// neither VM acceptance nor source/provider use, completion or budget release.
#[must_use = "retain actual startup owners through Call handling and original cleanup"]
pub struct StartedMailboxHost {
    startup: PreparedMailboxHostStartup,
    operator: PreparedMailboxHostOperatorSources,
    ready: PreparedMailboxHostReady,
    publication: PreparedMailboxHostExecutionPublication,
}
impl StartedMailboxHost {
    pub fn startup(&self) -> &PreparedMailboxHostStartup {
        &self.startup
    }
    pub fn operator_sources(&self) -> &PreparedMailboxHostOperatorSources {
        &self.operator
    }
    pub fn ready(&self) -> &PreparedMailboxHostReady {
        &self.ready
    }
    pub fn publication(&self) -> &PreparedMailboxHostExecutionPublication {
        &self.publication
    }
}
impl std::fmt::Debug for StartedMailboxHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "StartedMailboxHost { original startup and execution handoff; no completion proof }",
        )
    }
}

impl Node {
    /// Start this runtime's actual once-claimed local intent through the fixed
    /// host chain and fresh server/local execution boundary. The profile path
    /// is trusted operator input, never supplied by the mailbox participant.
    ///
    /// Serialize with preparation and terminal reporting on the original slot.
    /// Every factory retains its actual slot/native jobs before waits; cancel
    /// or error cannot reset startup or create another owner. Use the retained
    /// host for conservative unknown reporting and original cleanup afterward.
    /// No new reservation/cut, source grant or continuing permission is returned.
    pub async fn start_mailbox_host(
        &self,
        intent: &MailboxHostLocalIntent,
        startup_profile: &str,
    ) -> Result<StartedMailboxHost, MailboxHostError> {
        let host = intent.attachment();
        if !host.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let c = &intent.host.context;
        let original = c.original.upgrade().ok_or(MailboxHostError::RuntimeGone)?;
        let state = original.preparation.lock().await;
        if !state
            .host
            .as_ref()
            .is_some_and(|actual| Arc::ptr_eq(actual, &intent.host))
            || !Arc::ptr_eq(&original.receive, &c.receive)
        {
            return Err(MailboxHostError::History);
        }
        c.check_open()?;
        if *intent.host.phase.lock().await != MailboxHostLocalPhase::IntentRecorded {
            return Err(MailboxHostError::History);
        }
        // Keep the original guard through the final publication result. No
        // called factory reacquires it; cleanup can still stop actual native
        // owners without requiring current admission or this original lock.
        let startup = intent.prepare_local_startup(startup_profile).await?;
        let operator = startup.prepare_operator_sources().await?;
        let sources = startup.prepare_source_files().await?;
        let environment = sources.prepare_environment().await?;
        let channel = environment.prepare_channel().await?;
        let launch = channel.prepare_launch().await?;
        let child = launch.start_child().await?;
        let clock = child.receive_startup_clock().await?;
        let input = clock.send_startup_input().await?;
        let ready = input.receive_ready().await?;
        let publication = self.publish_mailbox_execution(&ready, &operator).await?;
        Ok(StartedMailboxHost {
            startup,
            operator,
            ready,
            publication,
        })
    }
}
