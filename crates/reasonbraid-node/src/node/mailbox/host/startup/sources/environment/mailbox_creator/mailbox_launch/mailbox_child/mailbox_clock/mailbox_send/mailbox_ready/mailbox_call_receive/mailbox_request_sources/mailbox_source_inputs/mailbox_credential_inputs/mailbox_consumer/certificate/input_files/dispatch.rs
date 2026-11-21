//! Same original consumer's once source publication, not a portable use permit.
use super::super::super::{native, MailboxSourceJobs};
use super::*;
use crate::channel::MailboxLeasePin;
use crate::{
    MailboxWireMetadata, MailboxWireMetadataResult, MailboxWireOperation, PreparedMailboxExchange,
};
use std::sync::Mutex;

// Root-retained before SQL/network waits. No reverse original owner reference;
// actual native handles remain registered on the same terminal job owner.
pub(super) struct DispatchSlot {
    jobs: Arc<MailboxSourceJobs>,
    pin: OnceLock<Arc<MailboxLeasePin>>,
    metadata: OnceLock<Arc<MailboxWireMetadata>>,
    first: Mutex<Option<Arc<MailboxHostError>>>,
    published: AtomicBool,
}
impl DispatchSlot {
    pub(super) fn check_completion_origin(
        &self,
        jobs: &Arc<MailboxSourceJobs>,
    ) -> Result<(), MailboxHostError> {
        self.check_completion_binding(jobs)?;
        jobs.check_completion_dispatch(
            self.pin
                .get()
                .ok_or(MailboxHostError::SourceDispatchIncomplete)?,
        )
        .map_err(native)
    }
    /// Original once publication binding only; no current source-use check.
    pub(super) fn check_completion_binding(
        &self,
        jobs: &Arc<MailboxSourceJobs>,
    ) -> Result<(), MailboxHostError> {
        if !Arc::ptr_eq(&self.jobs, jobs) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        if let Some(first) = self.first() {
            return Err(MailboxHostError::SourceDispatchFailed(first));
        }
        if !self.published.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceDispatchIncomplete);
        }
        self.check_metadata()
    }
    fn first(&self) -> Option<Arc<MailboxHostError>> {
        self.first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }
    fn remember(&self, error: MailboxHostError) -> Arc<MailboxHostError> {
        let mut first = self
            .first
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        first.get_or_insert_with(|| Arc::new(error)).clone()
    }
    fn fail(&self, error: MailboxHostError) -> MailboxHostError {
        let cause = self.remember(error);
        let kind = match &*cause {
            MailboxHostError::Source(error) => error.kind(),
            MailboxHostError::Expired => std::io::ErrorKind::TimedOut,
            MailboxHostError::SourceDispatchRefused => std::io::ErrorKind::PermissionDenied,
            _ => std::io::ErrorKind::Other,
        };
        // Preserve this exact original cause through coordinated root cleanup.
        // Stop admission/EOF only; actual jobs still join before key retirement.
        self.jobs
            .process()
            .remember(std::io::Error::new(kind, cause.clone()));
        let _ = self.jobs.request_stop();
        MailboxHostError::SourceDispatchFailed(cause)
    }
    fn check_metadata(&self) -> Result<(), MailboxHostError> {
        if !matches!(
            self.metadata.get().map(|data| data.result()),
            Some(MailboxWireMetadataResult::StartChecked { .. })
        ) {
            return Err(MailboxHostError::SourceDispatchRefused);
        }
        Ok(())
    }
}
impl InputFilesSlot {
    fn claim_dispatch(
        &self,
        jobs: &Arc<MailboxSourceJobs>,
    ) -> Result<Arc<DispatchSlot>, MailboxHostError> {
        if !self.held.load(Ordering::Acquire) || !self.ready_held.load(Ordering::Acquire) {
            return Err(MailboxHostError::SourceDispatchIncomplete);
        }
        let slot = Arc::new(DispatchSlot {
            jobs: jobs.clone(),
            pin: OnceLock::new(),
            metadata: OnceLock::new(),
            first: Mutex::new(None),
            published: AtomicBool::new(false),
        });
        self.dispatch
            .set(slot.clone())
            .map_err(|_| MailboxHostError::SourceDispatchClaimed)?;
        Ok(slot)
    }
    fn check_dispatch_slot(
        &self,
        slot: &Arc<DispatchSlot>,
        jobs: &Arc<MailboxSourceJobs>,
    ) -> Result<(), MailboxHostError> {
        if !self
            .dispatch
            .get()
            .is_some_and(|actual| Arc::ptr_eq(actual, slot))
            || !Arc::ptr_eq(&slot.jobs, jobs)
        {
            return Err(MailboxHostError::ForeignOriginal);
        }
        Ok(())
    }
}
impl PreparedMailboxHostConsumer {
    /// Passive test observation of the original publisher's completed checks;
    /// never a current-use check, replacement owner or permission to dispatch.
    #[cfg(test)]
    pub(in crate::node::mailbox) fn source_dispatch_accepted_for_test(&self) -> bool {
        self.dispatch_inputs()
            .ok()
            .and_then(|inputs| inputs.dispatch.get())
            .is_some_and(|slot| slot.published.load(Ordering::Acquire))
    }
    pub(super) fn dispatch_inputs(&self) -> Result<&Arc<InputFilesSlot>, MailboxHostError> {
        self.input_certificate()?
            .inputs
            .get()
            .filter(|inputs| {
                inputs.held.load(Ordering::Acquire) && inputs.ready_held.load(Ordering::Acquire)
            })
            .ok_or(MailboxHostError::SourceDispatchIncomplete)
    }
    fn check_dispatch_resources(&self, slot: &Arc<DispatchSlot>) -> Result<(), MailboxHostError> {
        self.dispatch_inputs()?
            .check_dispatch_slot(slot, &self.jobs)?;
        if let Some(first) = slot.first() {
            return Err(MailboxHostError::SourceDispatchFailed(first));
        }
        slot.check_metadata()?;
        self.check_input_resources(self.dispatch_inputs()?)?;
        let pin = slot
            .pin
            .get()
            .ok_or(MailboxHostError::SourceDispatchIncomplete)?;
        slot.jobs.check_dispatch(pin).map_err(native)
    }
    /// Inspect actual fresh exchange DATA, including after a refused/canceled
    /// publication. Metadata cannot reconstruct or complete the original claim.
    pub fn source_dispatch_server_check_data(&self) -> Option<&MailboxWireMetadata> {
        self.dispatch_inputs()
            .ok()?
            .dispatch
            .get()?
            .metadata
            .get()
            .map(Arc::as_ref)
    }
    /// Retain the same first actual error after observer loss. A native failure
    /// is already retained on the job even when its observer was canceled.
    pub fn source_dispatch_failure(&self) -> Option<Arc<MailboxHostError>> {
        let slot = self.dispatch_inputs().ok()?.dispatch.get()?;
        if !slot.published.load(Ordering::Acquire) {
            if let Some(error) = slot.jobs.process().first_error() {
                let _ = slot.remember(native(error));
            }
        }
        slot.first()
    }
    /// As-of original/current custody after publication, never renewed server
    /// authorization, continuing provider permission or an unused/refund proof.
    pub async fn check_source_dispatch(&self) -> Result<(), MailboxHostError> {
        let slot = self
            .dispatch_inputs()?
            .dispatch
            .get()
            .ok_or(MailboxHostError::SourceDispatchIncomplete)?;
        if !slot.published.load(Ordering::Acquire) {
            return Err(slot.first().map_or(
                MailboxHostError::SourceDispatchIncomplete,
                MailboxHostError::SourceDispatchFailed,
            ));
        }
        self.check_ready().await?;
        self.check_dispatch_resources(slot)
    }
}
impl crate::Node {
    /// Once publication through this Node's actual original consumer only.
    /// Claim before SQL/network waits, use a fresh actual CheckStart capture
    /// and current original custody, then retain/join the registered writer.
    /// No caller Ready, metadata, channel, pin, key, frame or cut is accepted.
    pub async fn publish_mailbox_source_dispatch(
        &self,
        consumer: &PreparedMailboxHostConsumer,
    ) -> Result<(), MailboxHostError> {
        let child = &consumer
            .credential
            .inputs
            .request
            .received
            .ready
            .input
            .clock
            .child;
        let startup = &child.launch.channel.environment.sources.startup;
        if !startup.attachment().is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let slot = {
            let _startup = startup.startup.lifecycle.preparing()?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| MailboxHostError::SourceDispatchIncomplete)?;
            super::super::super::super::super::super::super::open(&child.slot)?;
            consumer.dispatch_inputs()?.claim_dispatch(&consumer.jobs)?
        };
        consumer
            .check_ready()
            .await
            .map_err(|error| slot.fail(error))?;
        let command = startup.host.context.receive.data().command().as_parts();
        let input = command.input.as_parts();
        let captured = self
            .channel
            .prepare_mailbox_exchange(
                MailboxWireOperation::CheckStart {
                    command_id: command.command_id,
                },
                input.tenant_id,
                input.recipient_role,
            )
            .map_err(|error| slot.fail(MailboxHostError::Exchange(error)))?;
        let context = captured.context_data();
        if context.node_id != self.node_id || context.lease_epoch < command.lease_epoch {
            return Err(slot.fail(MailboxHostError::ForeignOriginal));
        }
        slot.pin
            .set(Arc::new(captured.lease_pin()))
            .map_err(|_| slot.fail(MailboxHostError::SourceDispatchIncomplete))?;
        let reply = self
            .channel
            .send_prepared_mailbox_exchange(captured)
            .await
            .map_err(|error| slot.fail(MailboxHostError::Exchange(error)))?;
        let PreparedMailboxExchange::Metadata(metadata) = reply else {
            return Err(slot.fail(MailboxHostError::SourceDispatchIncomplete));
        };
        slot.metadata
            .set(Arc::new(*metadata))
            .map_err(|_| slot.fail(MailboxHostError::SourceDispatchIncomplete))?;
        slot.check_metadata().map_err(|error| slot.fail(error))?;
        consumer
            .check_ready()
            .await
            .map_err(|error| slot.fail(error))?;
        {
            let _startup = startup
                .startup
                .lifecycle
                .preparing()
                .map_err(|error| slot.fail(error))?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| slot.fail(MailboxHostError::SourceDispatchIncomplete))?;
            super::super::super::super::super::super::super::open(&child.slot)
                .map_err(|error| slot.fail(error))?;
            consumer
                .dispatch_inputs()
                .map_err(|error| slot.fail(error))?
                .check_dispatch_slot(&slot, &consumer.jobs)
                .map_err(|error| slot.fail(error))?;
            consumer
                .check_input_resources(
                    consumer
                        .dispatch_inputs()
                        .map_err(|error| slot.fail(error))?,
                )
                .map_err(|error| slot.fail(error))?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)
                .map_err(|error| slot.fail(error))?;
            slot.jobs
                .start_dispatch(
                    slot.pin
                        .get()
                        .expect("actual captured pin retained")
                        .clone(),
                )
                .map_err(|error| slot.fail(native(error)))?;
        }
        slot.jobs
            .wait_dispatch()
            .await
            .map_err(|error| slot.fail(native(error)))?;
        consumer
            .check_ready()
            .await
            .map_err(|error| slot.fail(error))?;
        {
            let _startup = startup
                .startup
                .lifecycle
                .preparing()
                .map_err(|error| slot.fail(error))?;
            let _child = child
                .slot
                .gate
                .lock()
                .map_err(|_| slot.fail(MailboxHostError::SourceDispatchIncomplete))?;
            super::super::super::super::super::super::super::open(&child.slot)
                .map_err(|error| slot.fail(error))?;
            consumer
                .check_dispatch_resources(&slot)
                .map_err(|error| slot.fail(error))?;
            startup
                .startup
                .check_source_and_cut(&startup.host.context)
                .map_err(|error| slot.fail(error))?;
            slot.published.store(true, Ordering::Release);
        }
        Ok(())
    }
}
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests;
