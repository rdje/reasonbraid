//! Bounded controller Claim selection, before any original producer admission.
use super::Node;
use crate::{
    MailboxClaimError, MailboxClaimProgress, MailboxPolicy, MailboxWireMetadataResult,
    MailboxWireOperation,
};
use reasonbraid_core::{RequestId, UtcTimestamp};

impl Node {
    /// Poll one durable controller Claim. Clones serialize; cancellation/error
    /// keeps the same request across the next tick or process reopen. Only an
    /// actual checked Empty or guarded original terminal retirement retires a
    /// cycle. Pending retirement reconciles on its actual original before Claim.
    /// All other metadata/recovery stays
    /// on its original key; no producer or paid admission is performed here.
    pub async fn poll_mailbox_delivery(
        &self,
        policy_file: &str,
    ) -> Result<MailboxClaimProgress, MailboxClaimError> {
        let _controller = self.mailbox.controller.lock().await;
        self.reconcile_mailbox_controller_retirements()
            .await
            .map_err(|error| MailboxClaimError::Retirement(Box::new(error)))?;
        let claim = if let Some(claim) = self.journal.mailbox_controller_claim().await? {
            claim
        } else {
            if !self.is_schedulable().await {
                return Ok(MailboxClaimProgress::Deferred);
            }
            let Some(policy) =
                MailboxPolicy::load_optional(policy_file).map_err(MailboxClaimError::Policy)?
            else {
                return Ok(MailboxClaimProgress::Disabled);
            };
            if !policy.enabled()
                || !policy.discloses_full_input()
                || policy.limits().applicable_at(UtcTimestamp::now()).is_err()
            {
                return Ok(MailboxClaimProgress::Disabled);
            }
            let key = RequestId::new();
            let captured = self.channel.prepare_mailbox_exchange(
                MailboxWireOperation::Claim { request_id: key },
                policy.tenant_id(),
                policy.recipient_role(),
            )?;
            self.journal
                .prepare_mailbox_controller_claim(
                    key,
                    &captured.context_data(),
                    UtcTimestamp::now(),
                )
                .await?
        };
        let progress = self
            .claim_mailbox_delivery(claim.request_id, policy_file)
            .await?;
        if let MailboxClaimProgress::Metadata(metadata) = &progress {
            if let MailboxWireMetadataResult::Empty {
                request_id,
                authorization_id,
                decided_at,
                replayed,
            } = metadata.result()
            {
                // The strict channel already checks original request correlation;
                // retain it here as a local transition invariant as well.
                if *request_id != claim.request_id {
                    return Err(MailboxClaimError::HistoryConflict);
                }
                self.journal
                    .record_mailbox_controller_empty(
                        *request_id,
                        *authorization_id,
                        *decided_at,
                        *replayed,
                        UtcTimestamp::now(),
                    )
                    .await?;
            }
        }
        Ok(progress)
    }
}
