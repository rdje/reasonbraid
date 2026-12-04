//! Serialized local budget ledger. No provider/host/session permission is issued.
use super::*;
use crate::{journal::ClockCorrection, MailboxPolicy};
use reasonbraid_core::{
    MailboxLimits, MailboxLimitsParts, MailboxMessageRef, MailboxResources, ProviderAttemptId,
    ProviderAttemptState, UtcTimestamp,
};

mod admission;
mod boundary;
mod calls;
pub use calls::MailboxHostCallHold;
pub(super) mod settlement;
mod storage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxBudgetRefusal {
    MissingPolicy,
    MissingClock,
    InputMismatch,
    NotPrepared,
    WrongAttemptState,
    WindowClosed,
    RootConflict,
    PolicyChanged,
    Headroom,
    Incomplete,
}
#[derive(Debug)]
pub enum MailboxBudgetError {
    Journal(MailboxJournalError),
    Clock(crate::JournalError),
    Policy(std::io::Error),
    Arithmetic(reasonbraid_core::BudgetError),
    Refused(MailboxBudgetRefusal),
}
impl From<MailboxJournalError> for MailboxBudgetError {
    fn from(value: MailboxJournalError) -> Self {
        Self::Journal(value)
    }
}
impl From<sqlx::Error> for MailboxBudgetError {
    fn from(value: sqlx::Error) -> Self {
        Self::Journal(value.into())
    }
}
impl From<crate::JournalError> for MailboxBudgetError {
    fn from(value: crate::JournalError) -> Self {
        Self::Clock(value)
    }
}
impl From<std::io::Error> for MailboxBudgetError {
    fn from(value: std::io::Error) -> Self {
        Self::Policy(value)
    }
}
impl From<reasonbraid_core::BudgetError> for MailboxBudgetError {
    fn from(value: reasonbraid_core::BudgetError) -> Self {
        Self::Arithmetic(value)
    }
}
impl std::fmt::Display for MailboxBudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("local mailbox budget admission did not complete")
    }
}
impl std::error::Error for MailboxBudgetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(error),
            Self::Clock(error) => Some(error),
            Self::Policy(error) => Some(error),
            Self::Arithmetic(error) => Some(error),
            _ => None,
        }
    }
}
fn refused(reason: MailboxBudgetRefusal) -> MailboxBudgetError {
    MailboxBudgetError::Refused(reason)
}
fn incomplete() -> MailboxBudgetError {
    refused(MailboxBudgetRefusal::Incomplete)
}
fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, MailboxBudgetError> {
    if bytes.len() > crate::MAX_MAILBOX_POLICY_JSON_BYTES {
        return Err(incomplete());
    }
    serde_json::from_slice(bytes).map_err(|_| incomplete())
}
fn text(bytes: &[u8]) -> Result<&str, MailboxBudgetError> {
    std::str::from_utf8(bytes).map_err(|_| incomplete())
}
fn zero() -> MailboxResources {
    MailboxResources {
        calls: 0,
        input_tokens: 0,
        output_tokens: 0,
        wall_clock_seconds: 0,
    }
}

async fn recorded_correction(
    conn: &mut SqliteConnection,
) -> Result<ClockCorrection, MailboxBudgetError> {
    let offset: Option<String> =
        sqlx::query_scalar("SELECT value FROM channel_state WHERE key='clock_offset_ms'")
            .fetch_optional(conn)
            .await?;
    let offset = offset
        .ok_or_else(|| refused(MailboxBudgetRefusal::MissingClock))?
        .parse::<i64>()
        .map_err(|_| incomplete())?;
    Ok(ClockCorrection::from_offset_ms(offset)?)
}
fn minimum(a: MailboxResources, b: MailboxResources) -> MailboxResources {
    MailboxResources {
        calls: a.calls.min(b.calls),
        input_tokens: a.input_tokens.min(b.input_tokens),
        output_tokens: a.output_tokens.min(b.output_tokens),
        wall_clock_seconds: a.wall_clock_seconds.min(b.wall_clock_seconds),
    }
}

/// Checked local ledger DATA. Ceilings/window are frozen at founding. Unsettled
/// attempts retain full holds/slots; joined known completions retain unknown
/// dimensions and charge measured dimensions. Report DATA alone earns no credit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxLocalRoot {
    pub tenant_id: TenantId,
    pub recipient_role: AgentRoleId,
    pub root_message_id: MailboxMessageRef,
    pub limits: MailboxLimits,
    pub created_at: DateTime<Utc>,
    pub held: MailboxResources,
    pub charged: MailboxResources,
    pub slots: u64,
    pub admissions: u64,
}
impl MailboxLocalRoot {
    fn burden(&self) -> Result<MailboxResources, MailboxBudgetError> {
        MailboxResources::try_from(self.held.dimensions().add(&self.charged.dimensions())?)
            .map_err(|_| incomplete())
    }
}
/// One immutable full original envelope, not a paid-launch or completion owner.
#[derive(Clone, PartialEq, Eq)]
pub struct MailboxLocalHold {
    pub command_id: MailboxCommandId,
    pub attempt_id: ProviderAttemptId,
    pub held: MailboxResources,
    pub policy: MailboxPolicy,
    pub admitted_at: DateTime<Utc>,
    pub deadline: DateTime<Utc>,
    pub clock_offset_ms: i64,
}
impl std::fmt::Debug for MailboxLocalHold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailboxLocalHold")
            .field("command_id", &self.command_id)
            .field("attempt_id", &self.attempt_id)
            .field("held", &self.held)
            .field("deadline", &self.deadline)
            .finish_non_exhaustive()
    }
}
#[derive(Clone)]
struct Key {
    tenant: TenantId,
    role: AgentRoleId,
    root: MailboxMessageRef,
}
impl Key {
    fn of(command: &MailboxCommandData) -> Self {
        let p = command.as_parts();
        let i = p.input.as_parts();
        Self {
            tenant: i.tenant_id,
            role: i.recipient_role,
            root: p.root.root_message_id.clone(),
        }
    }
}
struct State {
    root: MailboxLocalRoot,
    original: MailboxLimits,
    selected: Option<MailboxLocalHold>,
}

fn root_limits(
    original: &MailboxLimits,
    policy: &MailboxPolicy,
    at: UtcTimestamp,
    cut: UtcTimestamp,
) -> Result<MailboxLimits, MailboxBudgetError> {
    let a = original.as_parts();
    let b = policy.limits().as_parts();
    MailboxLimits::try_from(MailboxLimitsParts {
        per_attempt: minimum(a.per_attempt, b.per_attempt),
        per_root: minimum(a.per_root, b.per_root),
        max_reply_depth: a.max_reply_depth.min(b.max_reply_depth),
        max_concurrent: a.max_concurrent.min(b.max_concurrent),
        issued_at: at,
        expires_at: cut,
    })
    .map_err(|_| incomplete())
}
fn window(
    command: &MailboxCommandData,
    policy: &MailboxPolicy,
    local: DateTime<Utc>,
    correction: ClockCorrection,
) -> Result<(), MailboxBudgetError> {
    let p = command.as_parts();
    let server = correction.server_time_at(local)?;
    let server_timestamp = UtcTimestamp::from(server);
    if policy.limits().applicable_at(local.into()).is_err()
        || p.root.limits.applicable_at(server_timestamp).is_err()
        || server_timestamp < p.reservation.issued_at
        || server_timestamp >= p.reservation.expires_at
    {
        return Err(refused(MailboxBudgetRefusal::WindowClosed));
    }
    Ok(())
}
fn deadline(
    root: &MailboxLocalRoot,
    command: &MailboxCommandData,
    policy: &MailboxPolicy,
    at: DateTime<Utc>,
    correction: ClockCorrection,
) -> Result<DateTime<Utc>, MailboxBudgetError> {
    let p = command.as_parts();
    let seconds = i64::try_from(p.reservation.held.wall_clock_seconds)
        .map_err(|_| refused(MailboxBudgetRefusal::WindowClosed))?;
    let duration = chrono::TimeDelta::try_seconds(seconds)
        .ok_or_else(|| refused(MailboxBudgetRefusal::WindowClosed))?;
    let wall = at
        .checked_add_signed(duration)
        .ok_or_else(|| refused(MailboxBudgetRefusal::WindowClosed))?;
    let cut = root
        .limits
        .as_parts()
        .expires_at
        .min(policy.limits().as_parts().expires_at)
        .min(
            correction
                .local_time_at(p.reservation.expires_at.into())?
                .into(),
        )
        .min(wall.into());
    Ok(cut.into())
}

impl Journal {
    /// Serialize full-envelope local reservation and fresh protected policy read.
    /// New/Existing are ledger DATA, never original Node/session/host permission.
    /// Existing keeps its original data even when policy/clock later changes.
    pub async fn reserve_mailbox_local_budget(
        &self,
        command: MailboxCommandId,
        policy_file: &str,
    ) -> Result<(MailboxRecorded, MailboxLocalHold), MailboxBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = admission::reserve(&mut tx, command, policy_file).await?;
        tx.commit().await?;
        Ok(result)
    }
    /// Checked historical hold DATA; all original root/history remains required.
    pub async fn mailbox_local_hold(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxLocalHold>, MailboxBudgetError> {
        let mut tx = self.pool.begin().await?;
        let Some(original) = super::storage::complete_command(&mut tx, command).await? else {
            return Ok(None);
        };
        let result = storage::read(&mut tx, &Key::of(&original.command), Some(command))
            .await?
            .and_then(|state| state.selected);
        tx.commit().await?;
        Ok(result)
    }
    /// Historical totals/ceilings, not current headroom or launch authority.
    pub async fn mailbox_local_root(
        &self,
        tenant: TenantId,
        recipient: AgentRoleId,
        root: &MailboxMessageRef,
    ) -> Result<Option<MailboxLocalRoot>, MailboxBudgetError> {
        let mut tx = self.pool.begin().await?;
        let result = storage::read(
            &mut tx,
            &Key {
                tenant,
                role: recipient,
                root: root.clone(),
            },
            None,
        )
        .await?
        .map(|state| state.root);
        tx.commit().await?;
        Ok(result)
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests;
