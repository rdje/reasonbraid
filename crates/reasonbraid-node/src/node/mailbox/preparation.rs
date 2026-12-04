//! Actual retained preparation. No dispatch/producer or continuing permission.
use super::{Node, RetainedMailboxOriginal};
use crate::{
    MailboxBudgetError, MailboxDeliveryError, MailboxDeliveryProgress, MailboxExchangeError,
    MailboxJournalError, MailboxLocalHold, MailboxWireMetadata, MailboxWireMetadataResult,
    MailboxWireOperation, PreparedMailboxExchange,
};
use chrono::{DateTime, Utc};
use reasonbraid_core::{ProviderAttemptId, ProviderAttemptState, UtcTimestamp};

#[derive(Clone, Copy, Default)]
pub(super) enum Binding {
    #[default]
    Unchosen,
    Chosen(ProviderAttemptId),
    Recorded(ProviderAttemptId),
}
#[derive(Default)]
pub(super) struct State {
    pub(super) binding: Binding,
    pub(super) hold: Option<MailboxLocalHold>,
    pub(super) closure: Option<super::closure::Intent>,
    // Historical replay DATA only, after actual never-hosted retirement.
    pub(super) closed_controller_retirement: Option<crate::MailboxSavedReport>,
    pub(super) host_terminal: Option<super::host::terminal::Intent>,
    pub(super) host: Option<std::sync::Arc<super::host::Host>>,
}
/// Sealed live alias of one actual preparation, never another execution owner.
/// Read-only hold/check facts are as-of preparation, not a launch permission.
/// Actual host startup must recheck current eligibility and claim start once.
#[must_use = "retain actual mailbox preparation until resolved or handed off"]
pub struct PreparedMailboxOriginal {
    original: RetainedMailboxOriginal,
    hold: MailboxLocalHold,
    checked_at: DateTime<Utc>,
}
impl PreparedMailboxOriginal {
    pub fn original(&self) -> &RetainedMailboxOriginal {
        &self.original
    }
    pub fn local_hold(&self) -> &MailboxLocalHold {
        &self.hold
    }
    pub fn server_checked_at(&self) -> DateTime<Utc> {
        self.checked_at
    }
}
impl std::fmt::Debug for PreparedMailboxOriginal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedMailboxOriginal { actual live preparation; no launch permit }")
    }
}
pub enum MailboxPreparationError {
    ForeignOriginal,
    Closing,
    HostAttached,
    NotSchedulable,
    ReceiptPending,
    ContextChanged,
    History,
    Journal(Box<MailboxJournalError>),
    Budget(Box<MailboxBudgetError>),
    Channel(MailboxExchangeError),
    Delivery(Box<MailboxDeliveryError>),
    Refused(Box<MailboxWireMetadata>),
}
impl From<MailboxJournalError> for MailboxPreparationError {
    fn from(error: MailboxJournalError) -> Self {
        Self::Journal(Box::new(error))
    }
}
impl From<MailboxBudgetError> for MailboxPreparationError {
    fn from(error: MailboxBudgetError) -> Self {
        Self::Budget(Box::new(error))
    }
}
impl From<MailboxExchangeError> for MailboxPreparationError {
    fn from(error: MailboxExchangeError) -> Self {
        Self::Channel(error)
    }
}
impl From<MailboxDeliveryError> for MailboxPreparationError {
    fn from(error: MailboxDeliveryError) -> Self {
        Self::Delivery(Box::new(error))
    }
}
impl std::fmt::Display for MailboxPreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ForeignOriginal => "mailbox original belongs to another Node runtime",
            Self::Closing => "mailbox original is closing or already closed",
            Self::HostAttached => "mailbox original already has actual host custody",
            Self::NotSchedulable => "mailbox Node is not schedulable",
            Self::ReceiptPending => "mailbox original transport receipt remains pending",
            Self::ContextChanged => "mailbox preparation context changed",
            Self::History => "mailbox preparation history is incomplete or conflicts",
            Self::Journal(_) => "mailbox preparation journal did not complete",
            Self::Budget(_) => "mailbox full local reservation or fresh preparation check refused",
            Self::Channel(_) => "mailbox preparation exchange did not complete",
            Self::Delivery(_) => "mailbox preparation original delivery remains pending",
            Self::Refused(_) => "mailbox current server preparation check refused",
        })
    }
}
impl std::fmt::Debug for MailboxPreparationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxPreparationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(&**error),
            Self::Budget(error) => Some(&**error),
            Self::Channel(error) => Some(error),
            Self::Delivery(error) => Some(&**error),
            _ => None,
        }
    }
}

impl Node {
    /// Prepare only this Node's actual retained original. The live slot chooses
    /// one attempt BEFORE its first journal await and retains that fact/hold
    /// across cancellation. Rows or local hold DATA never construct this alias.
    /// No possible-dispatch marker or producer is started. As-of preparation
    /// checks must be repeated at the actual host boundary, not reused as permit.
    pub async fn prepare_mailbox_original(
        &self,
        original: &RetainedMailboxOriginal,
        policy_file: &str,
    ) -> Result<PreparedMailboxOriginal, MailboxPreparationError> {
        if !original.is_retained_by(self) {
            return Err(MailboxPreparationError::ForeignOriginal);
        }
        let mut state = original.original.preparation.lock().await;
        if state.closure.is_some() {
            return Err(MailboxPreparationError::Closing);
        }
        if state.host.is_some() {
            return Err(MailboxPreparationError::HostAttached);
        }
        if !matches!(
            self.record_mailbox_delivery(original).await?,
            MailboxDeliveryProgress::Recorded(_)
        ) {
            return Err(MailboxPreparationError::ReceiptPending);
        }
        if !self.is_schedulable().await {
            return Err(MailboxPreparationError::NotSchedulable);
        }
        let command = original.data().command().as_parts();
        let input = command.input.as_parts();
        let captured = self.channel.prepare_mailbox_exchange(
            MailboxWireOperation::CheckStart {
                command_id: command.command_id,
            },
            input.tenant_id,
            input.recipient_role,
        )?;
        let context = captured.context_data();
        if context.node_id != self.node_id || context.lease_epoch < command.lease_epoch {
            return Err(MailboxPreparationError::ContextChanged);
        }
        let attempt = match state.binding {
            Binding::Unchosen => {
                let id = ProviderAttemptId::new();
                state.binding = Binding::Chosen(id);
                id
            }
            Binding::Chosen(id) | Binding::Recorded(id) => id,
        };
        if !matches!(state.binding, Binding::Recorded(_)) {
            self.journal
                .prepare_mailbox_attempt(command.command_id, attempt, UtcTimestamp::now())
                .await?;
            state.binding = Binding::Recorded(attempt);
        }
        let recorded = self
            .journal
            .mailbox_attempt(command.command_id)
            .await?
            .ok_or(MailboxPreparationError::History)?;
        if recorded.attempt_id != attempt || recorded.status != ProviderAttemptState::Prepared {
            return Err(MailboxPreparationError::History);
        }
        let hold = if let Some(expected) = &state.hold {
            let stored = self
                .journal
                .mailbox_local_hold(command.command_id)
                .await?
                .ok_or(MailboxPreparationError::History)?;
            if stored != *expected {
                return Err(MailboxPreparationError::History);
            }
            stored
        } else {
            let (_, hold) = self
                .journal
                .reserve_mailbox_local_budget(command.command_id, policy_file)
                .await?;
            if hold.attempt_id != attempt || hold.command_id != command.command_id {
                return Err(MailboxPreparationError::History);
            }
            state.hold = Some(hold.clone());
            hold
        };
        // The actual server check follows reservation/history waits. Captured
        // credentials cannot silently become another pair while those wait.
        let reply = self
            .channel
            .send_prepared_mailbox_exchange(captured)
            .await?;
        let PreparedMailboxExchange::Metadata(metadata) = reply else {
            return Err(MailboxPreparationError::History);
        };
        let MailboxWireMetadataResult::StartChecked { checked_at, .. } = metadata.result() else {
            return Err(MailboxPreparationError::Refused(metadata));
        };
        self.journal
            .check_mailbox_budget_preparation(&hold, policy_file)
            .await?;
        if !self.is_schedulable().await {
            return Err(MailboxPreparationError::NotSchedulable);
        }
        let current = self
            .channel
            .prepare_mailbox_exchange(
                MailboxWireOperation::CheckStart {
                    command_id: command.command_id,
                },
                input.tenant_id,
                input.recipient_role,
            )?
            .context_data();
        if current != context {
            return Err(MailboxPreparationError::ContextChanged);
        }
        Ok(PreparedMailboxOriginal {
            original: RetainedMailboxOriginal {
                runtime: self.mailbox.clone(),
                original: original.original.clone(),
            },
            hold,
            checked_at: (*checked_at).into(),
        })
    }
}

#[cfg(test)]
mod tests;
