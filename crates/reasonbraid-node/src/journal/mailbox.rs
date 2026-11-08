//! Immutable local mailbox DATA. No provider/host owner or permission methods.
use super::Journal;
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    AgentRoleId, MailboxCommandData, MailboxCommandId, RequestId, TenantId,
    MAX_MAILBOX_COMMAND_JSON_BYTES,
};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqliteConnection, Transaction};

mod attempt;
mod budget;
pub use budget::{
    MailboxBudgetError, MailboxBudgetRefusal, MailboxHostCallHold, MailboxLocalHold,
    MailboxLocalRoot,
};
mod delivery;
mod recovery;
mod report;
pub use delivery::{
    MailboxPendingReports, MailboxReportAcceptance, MailboxReportAcceptanceState,
    MailboxReportDeliveryReceipt,
};
pub use report::{MailboxReportDisposition, MailboxSavedReport};
mod storage;
pub use attempt::{MailboxAttemptSnapshot, MailboxAttemptTransition};

/// Fixed prepared writer context; this does not activate a channel reader.
pub const MAILBOX_JOURNAL_CHANNEL_VERSION: i64 = 9;
/// Local immutable scope restriction/correlation, never node authentication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxClaimContext {
    pub tenant_id: TenantId,
    pub recipient_role: AgentRoleId,
    pub node_id: String,
    pub lease_epoch: i64,
}
impl MailboxClaimContext {
    fn valid(&self) -> bool {
        self.lease_epoch > 0
            && self.node_id.len() <= 128
            && (self.node_id.parse::<reasonbraid_core::NodeId>().is_ok()
                || self.node_id.parse::<AgentRoleId>().is_ok())
    }
}
/// Insertion DATA only; New carries no original host or execution owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxRecorded {
    New,
    Existing,
}
/// Historical request context; a command marker requires its complete child.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxClaimSnapshot {
    pub request_id: RequestId,
    pub context: MailboxClaimContext,
    pub channel_version: i64,
    pub created_at: DateTime<Utc>,
    pub command_id: Option<MailboxCommandId>,
}
/// Full retained participant data, deliberately omitted from Debug. Reading
/// this value neither authenticates current session nor creates original custody.
#[derive(Clone, PartialEq, Eq)]
pub struct MailboxCommandSnapshot {
    pub claim: MailboxClaimSnapshot,
    pub command: MailboxCommandData,
    pub recorded_at: DateTime<Utc>,
}
impl std::fmt::Debug for MailboxCommandSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailboxCommandSnapshot")
            .field("request_id", &self.claim.request_id)
            .field("command_id", &self.command.as_parts().command_id)
            .finish_non_exhaustive()
    }
}
/// Exact server receipt data, independent of input ACK or dispatch permission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxTransportReceipt {
    pub command_id: MailboxCommandId,
    pub exposed_at: DateTime<Utc>,
    pub received_at: DateTime<Utc>,
    pub recorded_at: DateTime<Utc>,
}
/// Fixed domain diagnostics omit participant data; retain native storage cause.
#[derive(Debug)]
pub enum MailboxJournalError {
    Storage(sqlx::Error),
    InvalidContext,
    Conflict,
    Incomplete,
    InvalidTransition(reasonbraid_core::TransitionError),
}
impl From<sqlx::Error> for MailboxJournalError {
    fn from(value: sqlx::Error) -> Self {
        Self::Storage(value)
    }
}
impl std::fmt::Display for MailboxJournalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Storage(_) => "mailbox journal storage failed",
            Self::InvalidContext => "invalid mailbox journal context",
            Self::Conflict => "mailbox journal identity conflicts",
            Self::Incomplete => "original mailbox journal data is incomplete",
            Self::InvalidTransition(_) => "invalid mailbox attempt transition",
        })
    }
}
impl std::error::Error for MailboxJournalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            Self::InvalidTransition(error) => Some(error),
            _ => None,
        }
    }
}
fn parsed<T: std::str::FromStr>(value: &str) -> Result<T, MailboxJournalError> {
    value.parse().map_err(|_| MailboxJournalError::Incomplete)
}
async fn finish(
    tx: Transaction<'_, Sqlite>,
    value: MailboxRecorded,
) -> Result<MailboxRecorded, MailboxJournalError> {
    tx.commit().await?;
    Ok(value)
}

impl Journal {
    /// Persist original claim intent before transport. This is a local scope
    /// restriction/correlation, not authentication, authority or body permission.
    pub async fn prepare_mailbox_claim(
        &self,
        key: RequestId,
        context: &MailboxClaimContext,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        if !context.valid() {
            return Err(MailboxJournalError::InvalidContext);
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(row) = storage::claim(&mut tx, key).await? {
            let original = row.snapshot()?;
            if original.context != *context {
                return Err(MailboxJournalError::Conflict);
            }
            // A missing already-bound body is not a reusable fresh request.
            if let Some(command) = original.command_id {
                storage::complete_command(&mut tx, command)
                    .await?
                    .ok_or(MailboxJournalError::Incomplete)?;
            }
            return finish(tx, MailboxRecorded::Existing).await;
        }
        sqlx::query("INSERT INTO mailbox_claims(request_id,tenant_id,recipient_role,node_id,lease_epoch,channel_version,created_at) VALUES(?,?,?,?,?,?,?)")
            .bind(key.to_string()).bind(context.tenant_id.to_string()).bind(context.recipient_role.to_string())
            .bind(&context.node_id).bind(context.lease_epoch).bind(MAILBOX_JOURNAL_CHANNEL_VERSION)
            .bind(at.to_rfc3339()).execute(&mut *tx).await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Commit the complete original command before acknowledging transport.
    /// Exact duplicates retain first instants; no stored metadata creates an
    /// execution owner and no changed payload refreshes original authority.
    pub async fn record_mailbox_original(
        &self,
        key: RequestId,
        command: &MailboxCommandData,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let bytes = serde_json::to_vec(command).map_err(|_| MailboxJournalError::Incomplete)?;
        if bytes.len() > MAX_MAILBOX_COMMAND_JSON_BYTES {
            return Err(MailboxJournalError::Incomplete);
        }
        let p = command.as_parts();
        let input = p.input.as_parts();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let claim = storage::claim(&mut tx, key)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?
            .snapshot()?;
        if input.tenant_id != claim.context.tenant_id
            || input.recipient_role != claim.context.recipient_role
            || p.lease_epoch != claim.context.lease_epoch
        {
            return Err(MailboxJournalError::Conflict);
        }
        if let Some(bound) = claim.command_id {
            if bound != p.command_id {
                return Err(MailboxJournalError::Conflict);
            }
            let previous = storage::complete_command(&mut tx, bound)
                .await?
                .ok_or(MailboxJournalError::Incomplete)?;
            if previous.command != *command {
                return Err(MailboxJournalError::Conflict);
            }
            return finish(tx, MailboxRecorded::Existing).await;
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_commands WHERE command_id=?)")
                .bind(p.command_id.to_string())
                .fetch_one(&mut *tx)
                .await?;
        if exists {
            return Err(MailboxJournalError::Conflict);
        }
        sqlx::query(
            "UPDATE mailbox_claims SET command_id=? WHERE request_id=? AND command_id IS NULL",
        )
        .bind(p.command_id.to_string())
        .bind(key.to_string())
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO mailbox_commands(command_id,request_id,tenant_id,recipient_role,input_message_id,root_message_id,reservation_id,lease_epoch,command_json,command_sha256,body_sha256,recorded_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(p.command_id.to_string()).bind(key.to_string()).bind(input.tenant_id.to_string())
            .bind(input.recipient_role.to_string()).bind(input.message_id.as_str()).bind(p.root.root_message_id.as_str())
            .bind(p.reservation.reservation_id.to_string()).bind(p.lease_epoch)
            .bind(std::str::from_utf8(&bytes).map_err(|_|MailboxJournalError::Incomplete)?)
            .bind(Sha256::digest(&bytes).to_vec()).bind(Sha256::digest(input.body.as_str().as_bytes()).to_vec())
            .bind(at.to_rfc3339()).execute(&mut *tx).await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Save fixed server receipt instants only after the complete local command.
    /// A late receipt never renews the original dispatch window or ACKs an input.
    pub async fn record_mailbox_transport_receipt(
        &self,
        command: MailboxCommandId,
        exposed_at: DateTime<Utc>,
        received_at: DateTime<Utc>,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let original = storage::complete_command(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        let window = &original.command.as_parts().reservation;
        if exposed_at < window.issued_at
            || exposed_at >= window.expires_at
            || received_at < exposed_at
        {
            return Err(MailboxJournalError::Conflict);
        }
        if let Some(row) = storage::receipt(&mut tx, command).await? {
            let previous = row.snapshot()?;
            if previous.exposed_at != exposed_at || previous.received_at != received_at {
                return Err(MailboxJournalError::Conflict);
            }
            return finish(tx, MailboxRecorded::Existing).await;
        }
        sqlx::query("INSERT INTO mailbox_transport_receipts(command_id,exposed_at,received_at,recorded_at) VALUES(?,?,?,?)")
            .bind(command.to_string()).bind(exposed_at.to_rfc3339()).bind(received_at.to_rfc3339())
            .bind(at.to_rfc3339()).execute(&mut *tx).await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Coherent historical DATA, including expired originals. No current allow.
    pub async fn mailbox_claim(
        &self,
        key: RequestId,
    ) -> Result<Option<MailboxClaimSnapshot>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let Some(row) = storage::claim(&mut tx, key).await? else {
            return Ok(None);
        };
        let snapshot = row.snapshot()?;
        if let Some(command) = snapshot.command_id {
            storage::complete_command(&mut tx, command)
                .await?
                .ok_or(MailboxJournalError::Incomplete)?;
        }
        tx.commit().await?;
        Ok(Some(snapshot))
    }
    /// Full immutable historical DATA; Debug omits the participant body.
    pub async fn mailbox_command(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxCommandSnapshot>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let result = storage::complete_command(&mut tx, command).await?;
        tx.commit().await?;
        Ok(result)
    }
    /// Historical transport bookkeeping only; requires complete original history.
    pub async fn mailbox_transport_receipt(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxTransportReceipt>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let row = storage::receipt(&mut tx, command).await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let command_data = storage::complete_command(&mut tx, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        let receipt = row.snapshot()?;
        let window = &command_data.command.as_parts().reservation;
        if receipt.exposed_at < window.issued_at
            || receipt.exposed_at >= window.expires_at
            || receipt.received_at < receipt.exposed_at
        {
            return Err(MailboxJournalError::Incomplete);
        }
        tx.commit().await?;
        Ok(Some(receipt))
    }
}

#[cfg(test)]
mod tests;
