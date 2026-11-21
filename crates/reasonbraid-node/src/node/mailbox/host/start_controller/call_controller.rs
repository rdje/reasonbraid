//! Original Call/source preparation only; Ready supplies no source-use grant.
use super::{
    MailboxHostError, MailboxHostLocalIntent, MailboxHostStartupController, Node, Retained,
    StartedMailboxHost,
};
use crate::{
    HostBudgetLimits, PreparedMailboxHostCallSource, PreparedMailboxHostConsumer,
    PreparedMailboxHostReceivedCall, PreparedMailboxHostRequestSources,
    PreparedMailboxHostSourceInputs,
};
use std::sync::Arc;

/// Actual objects from one original Call and finite local allocation. No Clone,
/// serde or public constructor. Source Dispatch and completion remain separate.
pub struct ReadyMailboxHostCall {
    received: PreparedMailboxHostReceivedCall,
    request: PreparedMailboxHostRequestSources,
    binding: PreparedMailboxHostCallSource,
    inputs: PreparedMailboxHostSourceInputs,
    consumer: PreparedMailboxHostConsumer,
}
impl ReadyMailboxHostCall {
    pub fn received(&self) -> &PreparedMailboxHostReceivedCall {
        &self.received
    }
    pub fn request_sources(&self) -> &PreparedMailboxHostRequestSources {
        &self.request
    }
    pub fn source_binding(&self) -> &PreparedMailboxHostCallSource {
        &self.binding
    }
    pub fn source_inputs(&self) -> &PreparedMailboxHostSourceInputs {
        &self.inputs
    }
    pub fn consumer(&self) -> &PreparedMailboxHostConsumer {
        &self.consumer
    }
}
impl std::fmt::Debug for ReadyMailboxHostCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReadyMailboxHostCall { actual original source Ready; no source-use grant }")
    }
}

/// One retained original Call/source preparation, outside cancelable observers.
/// The maximum is trusted operator DATA, checked against actual local/root gates.
#[must_use = "retain actual Call and source owners through completion and root cleanup"]
pub struct MailboxHostCallController {
    _node: Node,
    _startup: Arc<StartedMailboxHost>,
    intent: Arc<MailboxHostLocalIntent>,
    maximum: HostBudgetLimits,
    preparation: Retained<ReadyMailboxHostCall>,
}
impl std::fmt::Debug for MailboxHostCallController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostCallController { retained original source preparation }")
    }
}
impl MailboxHostCallController {
    pub fn maximum(&self) -> HostBudgetLimits {
        self.maximum
    }
    pub fn result(&self) -> Option<Result<&ReadyMailboxHostCall, &MailboxHostError>> {
        self.preparation.result()
    }
    pub async fn prepare(&mut self) -> Result<&ReadyMailboxHostCall, &MailboxHostError> {
        self.preparation.wait().await
    }
    /// Stop an unfinished observer and join the entire original startup root,
    /// including any earlier Calls. This closes further root work; it is not
    /// merely per-Call cleanup, completion evidence or accounting credit.
    pub async fn finish_root_cleanup(&mut self) -> Result<(), MailboxHostError> {
        self.preparation.close_pending();
        self.intent
            .attachment()
            .finish_local_startup_cleanup()
            .await
    }
}
impl MailboxHostStartupController {
    /// Prepare the next actual Call with one caller's fixed finite maximum.
    /// A pending/failed startup cannot create this owner. Construction starts no
    /// native work; prepare runs all original current scope/policy/budget gates.
    pub fn call_controller(
        &self,
        maximum: HostBudgetLimits,
    ) -> Result<MailboxHostCallController, MailboxHostError> {
        crate::MailboxHostCallHold::checked_maximum(maximum)?;
        let started = self
            .startup
            .result()
            .and_then(Result::ok)
            .ok_or(MailboxHostError::StartupIncomplete)?
            .clone();
        if self.host().local_startup_cleanup_phase()
            != crate::MailboxHostStartupCleanupPhase::Unclaimed
        {
            return Err(MailboxHostError::StartupClosed);
        }
        let actual = started.clone();
        let intent = self.intent.clone();
        let original = intent.clone();
        let preparation = Retained::new(async move {
            // Recheck the actual startup before claiming a local allocation,
            // including when cleanup happened after this future was constructed.
            actual.ready().check_local().await?;
            let call = original
                .reserve_local_call(maximum)
                .await?
                .record_local_intent()
                .await?;
            let binding = call.prepare_source_binding().await?;
            let received = actual.ready().receive_call().await?;
            let request = received
                .prepare_request_sources(actual.operator_sources())
                .await?;
            let inputs = request.prepare_source_inputs(&binding).await?;
            let _endpoint = inputs.prepare_source_endpoint().await?;
            let credential = inputs.prepare_credential_inputs().await?;
            credential.prepare_consumer_sources().await?;
            credential.prepare_consumer_environment().await?;
            let consumer = credential.prepare_consumer().await?;
            consumer.receive_clock().await?;
            consumer.send_preparation().await?;
            consumer.bind_work_certificate().await?;
            consumer.prepare_input_files().await?;
            consumer.receive_ready().await?;
            consumer.check_ready().await?;
            Ok(ReadyMailboxHostCall {
                received,
                request,
                binding,
                inputs,
                consumer,
            })
        });
        Ok(MailboxHostCallController {
            _node: self._node.clone(),
            _startup: started,
            intent,
            maximum,
            preparation,
        })
    }
}
