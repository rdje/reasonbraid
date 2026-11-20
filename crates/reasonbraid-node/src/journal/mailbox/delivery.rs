//! Fixed receipt and bounded pending DATA, never domain or execution authority.
use super::*;
use reasonbraid_core::{EventId, MailboxOutcome};

/// Closed server acceptance status DATA, separate from local attempt status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxReportAcceptanceState {
    Answered,
    ClosedNoReply,
    OutcomeUnknown,
}
impl MailboxReportAcceptanceState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::ClosedNoReply => "closed_no_reply",
            Self::OutcomeUnknown => "outcome_unknown",
        }
    }
    fn parse(value: &str) -> Result<Self, MailboxJournalError> {
        match value {
            "answered" => Ok(Self::Answered),
            "closed_no_reply" => Ok(Self::ClosedNoReply),
            "outcome_unknown" => Ok(Self::OutcomeUnknown),
            _ => Err(MailboxJournalError::Incomplete),
        }
    }
}
/// Actual first server receipt values to retain, not the current delivery lease.
/// Reading or recording this DATA does not authenticate it or ACK an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxReportAcceptance {
    pub event_id: EventId,
    pub command_id: MailboxCommandId,
    pub channel_version: i64,
    pub accepted_lease_epoch: i64,
    pub state: MailboxReportAcceptanceState,
    pub accepted_at: DateTime<Utc>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxReportDeliveryReceipt {
    pub acceptance: MailboxReportAcceptance,
    pub recorded_at: DateTime<Utc>,
}
/// At most sixteen event markers are scanned, including acknowledged entries.
/// An empty pending page can have a continuation. Cursor is DATA, not authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailboxPendingReports {
    pub reports: Vec<MailboxSavedReport>,
    pub next_after: Option<EventId>,
}
fn valid(receipt: &MailboxReportAcceptance, saved: &MailboxSavedReport) -> bool {
    use MailboxReportAcceptanceState::*;
    // A conservative archive may predate an ordinary delivery of the same
    // immutable report. The strict transport must verify replay=true for that
    // response; storing this DATA never promotes unknown to known accounting.
    let state_ok = if receipt.state == OutcomeUnknown {
        true
    } else if saved.disposition == MailboxReportDisposition::CompletionUncertain {
        false
    } else {
        match saved.report.outcome {
            MailboxOutcome::OutcomeUnknown { .. } => receipt.state == OutcomeUnknown,
            MailboxOutcome::Answer { .. } => matches!(receipt.state, Answered | ClosedNoReply),
            MailboxOutcome::KnownFailure { .. } | MailboxOutcome::Nonpublishable { .. } => {
                receipt.state == ClosedNoReply
            }
        }
    };
    receipt.event_id == saved.event_id
        && receipt.command_id == saved.report.command_id
        && receipt.channel_version == saved.channel_version
        && receipt.channel_version == MAILBOX_JOURNAL_CHANNEL_VERSION
        && receipt.accepted_lease_epoch > 0
        && state_ok
}
#[derive(sqlx::FromRow)]
struct Row {
    event_id: String,
    command_id: String,
    channel_version: i64,
    accepted_lease_epoch: i64,
    state: String,
    accepted_at: String,
    recorded_at: String,
}
pub(super) async fn load(
    conn: &mut SqliteConnection,
    saved: &MailboxSavedReport,
) -> Result<Option<MailboxReportDeliveryReceipt>, MailboxJournalError> {
    let row: Option<Row> = sqlx::query_as("SELECT event_id,command_id,channel_version,accepted_lease_epoch,state,accepted_at,recorded_at FROM mailbox_report_acceptances WHERE event_id=?")
        .bind(saved.event_id.to_string()).fetch_optional(conn).await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let receipt = MailboxReportDeliveryReceipt {
        acceptance: MailboxReportAcceptance {
            event_id: parsed(&row.event_id)?,
            command_id: parsed(&row.command_id)?,
            channel_version: row.channel_version,
            accepted_lease_epoch: row.accepted_lease_epoch,
            state: MailboxReportAcceptanceState::parse(&row.state)?,
            accepted_at: parsed(&row.accepted_at)?,
        },
        recorded_at: parsed(&row.recorded_at)?,
    };
    if !valid(&receipt.acceptance, saved)
        || receipt.acceptance.event_id.to_string() != row.event_id
        || receipt.acceptance.command_id.to_string() != row.command_id
    {
        return Err(MailboxJournalError::Incomplete);
    }
    Ok(Some(receipt))
}

#[derive(sqlx::FromRow)]
struct Marker {
    event_id: String,
    command_id: String,
}
pub(super) async fn pending_in_connection(
    conn: &mut SqliteConnection,
    after: Option<EventId>,
    limit: u32,
) -> Result<MailboxPendingReports, MailboxJournalError> {
    if !(1..=16).contains(&limit) {
        return Err(MailboxJournalError::InvalidContext);
    }
    let after = after.map(|id| id.to_string());
    // Start from immutable markers, so a missing full payload is not silently
    // omitted. Include acknowledged entries and validate before excluding them.
    let rows: Vec<Marker> = sqlx::query_as("SELECT event_id,command_id FROM mailbox_report_bindings WHERE (? IS NULL OR event_id>?) ORDER BY event_id LIMIT ?")
        .bind(&after).bind(&after).bind(i64::from(limit) + 1).fetch_all(&mut *conn).await?;
    let has_more = rows.len() > limit as usize;
    let mut result = MailboxPendingReports {
        reports: Vec::new(),
        next_after: None,
    };
    let mut last = None;
    for row in rows.into_iter().take(limit as usize) {
        let command = parsed(&row.command_id)?;
        let original = attempt::read(conn, command)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        let saved = report::load(conn, &original)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if saved.event_id.to_string() != row.event_id {
            return Err(MailboxJournalError::Incomplete);
        }
        last = Some(saved.event_id);
        if load(conn, &saved).await?.is_none() {
            result.reports.push(saved);
        }
    }
    if has_more {
        result.next_after = last;
    }
    Ok(result)
}

impl Journal {
    /// Record exact first server acceptance DATA. A replacement delivery lease
    /// does not replace accepted_lease_epoch. Caller owns actual transport/session
    /// checks; this method publishes nothing, refunds nothing and ACKs no input.
    pub async fn record_mailbox_report_acceptance(
        &self,
        receipt: &MailboxReportAcceptance,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let original = attempt::read(&mut tx, receipt.command_id)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        let saved = report::load(&mut tx, &original)
            .await?
            .ok_or(MailboxJournalError::Incomplete)?;
        if !valid(receipt, &saved) {
            return Err(MailboxJournalError::InvalidContext);
        }
        if let Some(previous) = load(&mut tx, &saved).await? {
            if previous.acceptance != *receipt {
                return Err(MailboxJournalError::Conflict);
            }
            return finish(tx, MailboxRecorded::Existing).await;
        }
        sqlx::query("INSERT INTO mailbox_report_acceptances(event_id,command_id,channel_version,accepted_lease_epoch,state,accepted_at,recorded_at) VALUES(?,?,?,?,?,?,?)")
            .bind(receipt.event_id.to_string()).bind(receipt.command_id.to_string()).bind(receipt.channel_version)
            .bind(receipt.accepted_lease_epoch).bind(receipt.state.as_str()).bind(receipt.accepted_at.to_rfc3339())
            .bind(at.to_rfc3339()).execute(&mut *tx).await?;
        finish(tx, MailboxRecorded::New).await
    }

    /// Checked historical transport bookkeeping only. No new domain authority.
    pub async fn mailbox_report_acceptance(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxReportDeliveryReceipt>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let Some(original) = attempt::read(&mut tx, command).await? else {
            return Ok(None);
        };
        let Some(saved) = report::load(&mut tx, &original).await? else {
            return Ok(None);
        };
        let receipt = load(&mut tx, &saved).await?;
        tx.commit().await?;
        Ok(receipt)
    }

    /// Scan at most limit (1..=16) fixed event markers in one read transaction.
    /// Follow next_after even after an empty page. No current send/work permit.
    pub async fn pending_mailbox_reports(
        &self,
        after: Option<EventId>,
        limit: u32,
    ) -> Result<MailboxPendingReports, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let result = pending_in_connection(&mut tx, after, limit).await?;
        tx.commit().await?;
        Ok(result)
    }
}
