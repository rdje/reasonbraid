//! Original Call/source preparation and explicit retained guarded source use.
use super::{
    MailboxHostError, MailboxHostLocalIntent, MailboxHostStartupController, Node,
    OriginalMailboxHandoff, Retained,
};
use crate::{
    HostBudgetLimits, PreparedMailboxHostCallSource, PreparedMailboxHostConsumer,
    PreparedMailboxHostReceivedCall, PreparedMailboxHostRequestSources,
    PreparedMailboxHostSourceInputs,
};
use std::sync::Arc;
mod report_controller;
pub use report_controller::MailboxHostReportController;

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
    node: Node,
    _startup: Arc<OriginalMailboxHandoff>,
    intent: Arc<MailboxHostLocalIntent>,
    maximum: HostBudgetLimits,
    preparation: Retained<Arc<ReadyMailboxHostCall>>,
    source: Option<Retained<()>>,
    worker: Option<Retained<()>>,
}
impl std::fmt::Debug for MailboxHostCallController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostCallController { retained original Call and source operations }")
    }
}
impl MailboxHostCallController {
    pub(super) fn preparation_failure(&self) -> Option<Arc<MailboxHostError>> {
        self.preparation.error_arc()
    }
    pub(super) fn source_failure(&self) -> Option<Arc<MailboxHostError>> {
        self.source
            .as_ref()
            .and_then(Retained::error_arc)
            .or_else(|| self.preparation_failure())
    }
    pub(super) fn worker_failure(&self) -> Option<Arc<MailboxHostError>> {
        self.worker
            .as_ref()
            .and_then(Retained::error_arc)
            .or_else(|| self.preparation_failure())
    }
    pub(super) fn close_observers(&mut self) {
        if let Some(worker) = self.worker.as_mut() {
            worker.close_pending();
        }
        self.preparation.close_pending();
        if let Some(source) = self.source.as_mut() {
            source.close_pending();
        }
    }
    pub fn maximum(&self) -> HostBudgetLimits {
        self.maximum
    }
    pub fn result(&self) -> Option<Result<&ReadyMailboxHostCall, &MailboxHostError>> {
        self.preparation
            .result()
            .map(|result| result.map(Arc::as_ref))
    }
    pub async fn prepare(&mut self) -> Result<&ReadyMailboxHostCall, &MailboxHostError> {
        self.preparation.wait().await.map(Arc::as_ref)
    }
    /// First result of this controller's source operation, including an original
    /// preparation failure. Historical success is no continuing use permission,
    /// worker completion, terminal report or budget credit.
    pub fn source_result(&self) -> Option<Result<(), &MailboxHostError>> {
        match self.source.as_ref() {
            Some(source) => source.result().map(|result| result.map(|_| ())),
            None => self
                .preparation
                .result()
                .and_then(|result| result.err().map(Err)),
        }
    }
    /// Explicit source use through the original Node's guarded Dispatch, then
    /// original completion acceptance. Prepare if necessary, retain both once
    /// operations across canceled observers, and borrow the same first failure.
    /// No caller metadata, grant, body, key, pin or replacement cut is accepted.
    pub async fn dispatch_and_complete_source(&mut self) -> Result<(), &MailboxHostError> {
        if self.source.is_none() {
            let ready = self.preparation.wait().await?.clone();
            let node = self.node.clone();
            self.source = Some(Retained::new(async move {
                node.publish_mailbox_source_dispatch(ready.consumer())
                    .await?;
                node.receive_mailbox_source_completion(ready.consumer())
                    .await
            }));
        }
        self.source
            .as_mut()
            .expect("original source future retained above")
            .wait()
            .await
            .map(|_| ())
    }
    /// First worker observation, including a preparation failure. This is
    /// historical DATA, not a terminal report, continuing use or budget credit.
    pub fn worker_result(&self) -> Option<Result<(), &MailboxHostError>> {
        match self.worker.as_ref() {
            Some(worker) => worker.result().map(|result| result.map(|_| ())),
            None => self
                .preparation
                .result()
                .and_then(|result| result.err().map(Err)),
        }
    }
    /// Receive the original final worker once, retaining its future across lost
    /// borrowed observers. Original source acceptance must already exist; this
    /// method prepares if necessary but never dispatches provider work. A first
    /// refusal remains this controller's first result, including early misuse.
    /// The original Node judges terminal sequence, complete DATA and all joins.
    pub async fn complete_worker(&mut self) -> Result<(), &MailboxHostError> {
        if self.worker.is_none() {
            let ready = self.preparation.wait().await?.clone();
            let node = self.node.clone();
            self.worker = Some(Retained::new(async move {
                node.receive_mailbox_worker_completion(ready.consumer())
                    .await
            }));
        }
        self.worker
            .as_mut()
            .expect("original worker future retained above")
            .wait()
            .await
            .map(|_| ())
    }
    /// Stop an unfinished observer and join the entire original startup root,
    /// including any earlier Calls. This closes further root work; it is not
    /// merely per-Call cleanup, completion evidence or accounting credit.
    pub async fn finish_root_cleanup(&mut self) -> Result<(), MailboxHostError> {
        self.close_observers();
        self.intent
            .attachment()
            .finish_local_startup_cleanup()
            .await
    }
}
impl<S> MailboxHostStartupController<S> {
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
            .handoff()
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
            let system_trust = inputs.system_trust();
            let credential = if system_trust {
                let credential = inputs.prepare_system_credential_inputs().await?;
                credential.prepare_system_input_files().await?;
                credential
            } else {
                inputs.prepare_credential_inputs().await?
            };
            credential.prepare_consumer_sources().await?;
            credential.prepare_consumer_environment().await?;
            let consumer = if system_trust {
                credential.prepare_system_consumer().await?
            } else {
                credential.prepare_consumer().await?
            };
            consumer.receive_clock().await?;
            consumer.send_preparation().await?;
            if !system_trust {
                consumer.bind_work_certificate().await?;
                consumer.prepare_input_files().await?;
            }
            consumer.receive_ready().await?;
            consumer.check_ready().await?;
            Ok(Arc::new(ReadyMailboxHostCall {
                received,
                request,
                binding,
                inputs,
                consumer,
            }))
        });
        Ok(MailboxHostCallController {
            node: self._node.clone(),
            _startup: started,
            intent,
            maximum,
            preparation,
            source: None,
            worker: None,
        })
    }
}
