//! Actual Claim intent/transport/original handoff, never paid admission.
use super::{Node, RetainedMailboxOriginal};
use crate::{
    MailboxClaimContext, MailboxClaimSnapshot, MailboxDeliveryError, MailboxDeliveryProgress,
    MailboxExchangeError, MailboxJournalError, MailboxPolicy, MailboxRetainError,
    MailboxWireMetadata, MailboxWireOperation, PreparedMailboxExchange,
};
use reasonbraid_core::{RequestId, UtcTimestamp};

#[derive(Debug)]
pub enum MailboxClaimProgress {
    Disabled,
    Deferred,
    RecoveryRequired(Box<MailboxClaimSnapshot>),
    Metadata(Box<MailboxWireMetadata>),
    Original {
        original: RetainedMailboxOriginal,
        delivery: MailboxDeliveryProgress,
    },
}
/// Outer diagnostics omit file/driver/participant text; native causes remain
/// available explicitly. Every acquired actual original stays in Node or Retain.
pub enum MailboxClaimError {
    Policy(std::io::Error),
    Journal(Box<MailboxJournalError>),
    Channel(MailboxExchangeError),
    Retain(Box<MailboxRetainError>),
    Delivery(Box<MailboxDeliveryError>),
    Retirement(Box<crate::MailboxHostError>),
    HistoryConflict,
}
impl From<MailboxJournalError> for MailboxClaimError {
    fn from(error: MailboxJournalError) -> Self {
        Self::Journal(Box::new(error))
    }
}
impl From<MailboxExchangeError> for MailboxClaimError {
    fn from(error: MailboxExchangeError) -> Self {
        Self::Channel(error)
    }
}
impl From<MailboxRetainError> for MailboxClaimError {
    fn from(error: MailboxRetainError) -> Self {
        Self::Retain(Box::new(error))
    }
}
impl From<MailboxDeliveryError> for MailboxClaimError {
    fn from(error: MailboxDeliveryError) -> Self {
        Self::Delivery(Box::new(error))
    }
}
impl std::fmt::Display for MailboxClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Policy(_) => "protected mailbox policy could not be read",
            Self::Journal(_) => "mailbox claim journal did not complete",
            Self::Channel(_) => {
                "mailbox claim exchange did not complete; reconcile original identifiers"
            }
            Self::Retain(_) => "mailbox actual original could not be retained",
            Self::Delivery(_) => "mailbox original delivery remains pending in Node",
            Self::Retirement(_) => "mailbox original retirement remains pending in Node",
            Self::HistoryConflict => {
                "mailbox claim intent history changed; reconcile original identifiers"
            }
        })
    }
}
impl std::fmt::Debug for MailboxClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxClaimError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Policy(error) => Some(error),
            Self::Journal(error) => Some(&**error),
            Self::Channel(error) => Some(error),
            Self::Retain(error) => Some(&**error),
            Self::Delivery(error) => Some(&**error),
            Self::Retirement(error) => Some(&**error),
            Self::HistoryConflict => None,
        }
    }
}

impl Node {
    fn live_mailbox_request(&self, key: RequestId) -> Option<RetainedMailboxOriginal> {
        let entries = self
            .mailbox
            .entries
            .lock()
            .expect("the mailbox retention lock is not poisoned");
        let command = entries.requests.get(&key)?;
        let original = entries
            .commands
            .get(command)
            .expect("live mailbox request has its original")
            .clone();
        Some(RetainedMailboxOriginal {
            runtime: self.mailbox.clone(),
            original,
        })
    }
    async fn finish_mailbox_delivery(
        &self,
        original: RetainedMailboxOriginal,
    ) -> Result<MailboxClaimProgress, MailboxClaimError> {
        let delivery = self.record_mailbox_delivery(&original).await?;
        Ok(MailboxClaimProgress::Original { original, delivery })
    }

    /// Explicit prepared orchestration, never an automatic worker/paid start.
    /// Resume only actual live custody. Historical rows/metadata cannot recreate
    /// it. New Claim requires current schedulability and protected local opt-in.
    pub async fn claim_mailbox_delivery(
        &self,
        key: RequestId,
        policy_file: &str,
    ) -> Result<MailboxClaimProgress, MailboxClaimError> {
        if let Some(original) = self.live_mailbox_request(key) {
            return self.finish_mailbox_delivery(original).await;
        }
        let history = self.journal.mailbox_claim(key).await?;
        if let Some(history) = history
            .as_ref()
            .filter(|history| history.command_id.is_some())
        {
            return Ok(MailboxClaimProgress::RecoveryRequired(Box::new(
                history.clone(),
            )));
        }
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
        let captured = self.channel.prepare_mailbox_exchange(
            MailboxWireOperation::Claim { request_id: key },
            policy.tenant_id(),
            policy.recipient_role(),
        )?;
        let context: MailboxClaimContext = captured.context_data();
        if let Some(history) = history.filter(|history| history.context != context) {
            return Ok(MailboxClaimProgress::RecoveryRequired(Box::new(history)));
        }
        self.journal
            .prepare_mailbox_claim(key, &context, UtcTimestamp::now())
            .await?;
        if let Some(original) = self.live_mailbox_request(key) {
            return self.finish_mailbox_delivery(original).await;
        }
        let current = self
            .journal
            .mailbox_claim(key)
            .await?
            .ok_or(MailboxClaimError::HistoryConflict)?;
        if current.context != context {
            return Err(MailboxClaimError::HistoryConflict);
        }
        if current.command_id.is_some() {
            return Ok(MailboxClaimProgress::RecoveryRequired(Box::new(current)));
        }
        if !self.is_schedulable().await {
            return Ok(MailboxClaimProgress::Deferred);
        }
        match self
            .channel
            .send_prepared_mailbox_exchange(captured)
            .await?
        {
            PreparedMailboxExchange::Metadata(metadata) => {
                Ok(MailboxClaimProgress::Metadata(metadata))
            }
            PreparedMailboxExchange::Original(receive) => {
                // No await separates actual creating receive from registration.
                let original = self.retain_mailbox_original(receive)?;
                self.finish_mailbox_delivery(original).await
            }
        }
    }
}

#[cfg(test)]
mod tests;
