//! Actual live original journal/body before transport receipt. No paid start.
use super::{Node, RetainedMailboxOriginal};
use crate::{
    MailboxExchangeError, MailboxJournalError, MailboxTransportReceipt, MailboxWireMetadata,
    MailboxWireMetadataResult, MailboxWireOperation, PreparedMailboxExchange,
};
use reasonbraid_core::UtcTimestamp;

/// Transport bookkeeping DATA only, never input ACK or permission to execute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MailboxDeliveryProgress {
    Recorded(MailboxTransportReceipt),
    Deferred,
}
/// Fixed outer diagnostics preserve local native causes without printing them.
/// Actual live original custody remains in Node on every error/cancellation.
pub enum MailboxDeliveryError {
    ForeignOriginal,
    Journal(Box<MailboxJournalError>),
    Channel(MailboxExchangeError),
    Refused(Box<MailboxWireMetadata>),
    Incomplete,
}
impl From<MailboxJournalError> for MailboxDeliveryError {
    fn from(error: MailboxJournalError) -> Self {
        Self::Journal(Box::new(error))
    }
}
impl From<MailboxExchangeError> for MailboxDeliveryError {
    fn from(error: MailboxExchangeError) -> Self {
        Self::Channel(error)
    }
}
impl std::fmt::Display for MailboxDeliveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ForeignOriginal => "mailbox original belongs to another Node runtime",
            Self::Journal(_) => "mailbox delivery journal did not complete",
            Self::Channel(_) => {
                "mailbox receipt exchange did not complete; reconcile original identifiers"
            }
            Self::Refused(_) => "mailbox transport receipt was refused",
            Self::Incomplete => "mailbox delivery receipt history is incomplete",
        })
    }
}
impl std::fmt::Debug for MailboxDeliveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxDeliveryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(&**error),
            Self::Channel(error) => Some(error),
            _ => None,
        }
    }
}

impl Node {
    /// Persist this Node's ACTUAL retained full original before acknowledging
    /// transport. Existing claim intent is required, never synthesized here.
    /// Cancellation drops only the delivery lock, never the retained receive.
    /// Offline can save the body and defer transport. No attempt/hold/paid gate,
    /// producer or generic message ACK is performed by this method.
    pub async fn record_mailbox_delivery(
        &self,
        original: &RetainedMailboxOriginal,
    ) -> Result<MailboxDeliveryProgress, MailboxDeliveryError> {
        if !original.is_retained_by(self) {
            return Err(MailboxDeliveryError::ForeignOriginal);
        }
        let _delivery = original.original.delivery.lock().await;
        let command = original.command_id();
        self.journal
            .record_mailbox_original(
                original.request_id(),
                original.data().command(),
                UtcTimestamp::now(),
            )
            .await?;
        if let Some(receipt) = self.journal.mailbox_transport_receipt(command).await? {
            return Ok(MailboxDeliveryProgress::Recorded(receipt));
        }
        if !self.is_schedulable().await {
            return Ok(MailboxDeliveryProgress::Deferred);
        }
        let input = original.data().command().as_parts().input.as_parts();
        let reply = self
            .channel
            .prepared_mailbox_exchange(
                MailboxWireOperation::Receipt {
                    command_id: command,
                },
                input.tenant_id,
                input.recipient_role,
            )
            .await?;
        let PreparedMailboxExchange::Metadata(metadata) = reply else {
            return Err(MailboxDeliveryError::Incomplete);
        };
        let MailboxWireMetadataResult::Received {
            command_id,
            exposed_at,
            received_at,
            ..
        } = metadata.result()
        else {
            return Err(MailboxDeliveryError::Refused(metadata));
        };
        self.journal
            .record_mailbox_transport_receipt(
                *command_id,
                *exposed_at,
                *received_at,
                UtcTimestamp::now(),
            )
            .await?;
        let receipt = self
            .journal
            .mailbox_transport_receipt(command)
            .await?
            .ok_or(MailboxDeliveryError::Incomplete)?;
        Ok(MailboxDeliveryProgress::Recorded(receipt))
    }
}

#[cfg(test)]
mod tests;
