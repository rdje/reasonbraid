//! Fixed original report DATA. No host proof, publication or delivery authority.
use super::*;
use reasonbraid_core::{
    EventId, MailboxFailureReason, MailboxOutcome, MailboxReport, ProviderAttemptState,
    ProviderAttemptTransition, MAX_MAILBOX_REPORT_JSON_BYTES,
};

/// Immutable delivery intent DATA. CompletionUncertain never becomes ordinary
/// success from an archived answer or parsed usage. Actual transport/host proof
/// remain separate, and current public8 does not carry this prepared shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxReportDisposition {
    Ordinary,
    CompletionUncertain,
}
impl MailboxReportDisposition {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::CompletionUncertain => "completion_uncertain",
        }
    }
    fn parse(value: &str) -> Result<Self, MailboxJournalError> {
        match value {
            "ordinary" => Ok(Self::Ordinary),
            "completion_uncertain" => Ok(Self::CompletionUncertain),
            _ => Err(MailboxJournalError::Incomplete),
        }
    }
}
/// Full immutable outgoing intent; Debug omits participant text. Original scope
/// resolves through the complete command/attempt, not participant selectors.
#[derive(Clone, PartialEq, Eq)]
pub struct MailboxSavedReport {
    pub event_id: EventId,
    pub report: MailboxReport,
    pub channel_version: i64,
    pub disposition: MailboxReportDisposition,
    pub recorded_at: DateTime<Utc>,
}
impl std::fmt::Debug for MailboxSavedReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailboxSavedReport")
            .field("event_id", &self.event_id)
            .field("command_id", &self.report.command_id)
            .field("attempt_id", &self.report.attempt_id)
            .field("channel_version", &self.channel_version)
            .field("disposition", &self.disposition)
            .finish_non_exhaustive()
    }
}
#[derive(sqlx::FromRow)]
struct Row {
    event_id: String,
    command_id: String,
    attempt_id: String,
    channel_version: i64,
    disposition: String,
    report_json: String,
    report_sha256: Vec<u8>,
    recorded_at: String,
}

#[derive(sqlx::FromRow)]
struct Binding {
    command_id: String,
    attempt_id: String,
    event_id: String,
}
pub(super) async fn bound_event(
    conn: &mut SqliteConnection,
    original: &MailboxAttemptSnapshot,
) -> Result<Option<EventId>, MailboxJournalError> {
    let rows: Vec<Binding> = sqlx::query_as("SELECT command_id,attempt_id,event_id FROM mailbox_report_bindings WHERE command_id=? OR attempt_id=? LIMIT 2")
        .bind(original.command_id.to_string()).bind(original.attempt_id.to_string()).fetch_all(conn).await?;
    if rows.len() > 1 {
        return Err(MailboxJournalError::Incomplete);
    }
    let Some(row) = rows.into_iter().next() else {
        return Ok(None);
    };
    let event: EventId = parsed(&row.event_id)?;
    if row.command_id != original.command_id.to_string()
        || row.attempt_id != original.attempt_id.to_string()
        || row.event_id != event.to_string()
    {
        return Err(MailboxJournalError::Incomplete);
    }
    Ok(Some(event))
}

fn state_matches(
    state: ProviderAttemptState,
    report: &MailboxReport,
    disposition: MailboxReportDisposition,
) -> bool {
    use ProviderAttemptState::*;
    if disposition == MailboxReportDisposition::CompletionUncertain {
        return state == OutcomeUnknown;
    }
    match report.outcome {
        MailboxOutcome::Answer { .. } | MailboxOutcome::Nonpublishable { .. } => state == Completed,
        MailboxOutcome::OutcomeUnknown { .. } => state == OutcomeUnknown,
        MailboxOutcome::KnownFailure { reason } => {
            state == FailedKnown
                || (state == FailedBeforeDispatch
                    && reason != MailboxFailureReason::ExecutionFailed)
        }
    }
}

/// Validate against an already-read complete original attempt. Never calls its
/// reader recursively or reenters the one-connection pool.
pub(super) async fn load(
    conn: &mut SqliteConnection,
    original: &MailboxAttemptSnapshot,
) -> Result<Option<MailboxSavedReport>, MailboxJournalError> {
    let row: Option<Row> = sqlx::query_as("SELECT event_id,command_id,attempt_id,channel_version,disposition,report_json,report_sha256,recorded_at FROM mailbox_outgoing_reports WHERE command_id=?")
        .bind(original.command_id.to_string()).fetch_optional(&mut *conn).await?;
    let Some(row) = row else {
        return if original.report_event_id.is_some()
            || matches!(
                original.status,
                ProviderAttemptState::Completed
                    | ProviderAttemptState::FailedKnown
                    | ProviderAttemptState::Reconciled
            ) {
            Err(MailboxJournalError::Incomplete)
        } else {
            Ok(None)
        };
    };
    let report = MailboxReport::from_json_slice(row.report_json.as_bytes())
        .map_err(|_| MailboxJournalError::Incomplete)?;
    let canonical = serde_json::to_vec(&report).map_err(|_| MailboxJournalError::Incomplete)?;
    let saved = MailboxSavedReport {
        event_id: parsed(&row.event_id)?,
        report,
        channel_version: row.channel_version,
        disposition: MailboxReportDisposition::parse(&row.disposition)?,
        recorded_at: parsed(&row.recorded_at)?,
    };
    if original.report_event_id != Some(saved.event_id)
        || saved.event_id.to_string() != row.event_id
        || saved.report.command_id != original.command_id
        || saved.report.attempt_id != original.attempt_id
        || row.command_id != original.command_id.to_string()
        || row.attempt_id != original.attempt_id.to_string()
        || saved.channel_version != MAILBOX_JOURNAL_CHANNEL_VERSION
        || canonical != row.report_json.as_bytes()
        || Sha256::digest(&canonical).to_vec() != row.report_sha256
        || !state_matches(original.status, &saved.report, saved.disposition)
    {
        return Err(MailboxJournalError::Incomplete);
    }
    delivery::load(conn, &saved).await?;
    Ok(Some(saved))
}

fn transition(
    original: &MailboxAttemptSnapshot,
    report: &MailboxReport,
    disposition: MailboxReportDisposition,
) -> Result<Option<ProviderAttemptTransition>, MailboxJournalError> {
    use ProviderAttemptState::*;
    use ProviderAttemptTransition::*;
    // Missing reports for known post-dispatch terminals are not repaired into
    // new intent. Prepared-only closure and recovery unknown are explicit prior
    // data APIs, so their first report may be added without changing the time.
    if matches!(original.status, Completed | FailedKnown | Reconciled) {
        return Err(MailboxJournalError::Incomplete);
    }
    let change = if disposition == MailboxReportDisposition::CompletionUncertain {
        MarkOutcomeUnknown
    } else {
        match report.outcome {
            MailboxOutcome::Answer { .. } | MailboxOutcome::Nonpublishable { .. } => Complete,
            MailboxOutcome::OutcomeUnknown { .. } => MarkOutcomeUnknown,
            MailboxOutcome::KnownFailure { reason } => {
                if matches!(original.status, Prepared | FailedBeforeDispatch) {
                    if reason == MailboxFailureReason::ExecutionFailed {
                        return Err(MailboxJournalError::InvalidContext);
                    }
                    FailBeforeDispatch
                } else {
                    FailKnown
                }
            }
        }
    };
    if state_matches(original.status, report, disposition) {
        return Ok(None);
    }
    // Validate using the same core machine as the actual transition writer.
    original
        .status
        .apply(change)
        .map_err(MailboxJournalError::InvalidTransition)?;
    Ok(Some(change))
}

impl Journal {
    /// Atomically freeze the original report/event, delivery disposition and
    /// version9 with its state/history. These are assertions, not host completion
    /// or usage proof: the later actual producer must separately establish that
    /// authority. This method sends nothing and releases no budget/input ACK.
    pub async fn record_mailbox_report(
        &self,
        event: EventId,
        report: &MailboxReport,
        disposition: MailboxReportDisposition,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        self.record_report(event, report, disposition, at, false)
            .await
    }

    /// Freeze only a named pre-dispatch failure and its complete event/report
    /// chain. The state restriction shares the write transaction, including on
    /// replay; a racing Dispatch cannot become a known-zero completion here.
    /// This is DATA, not proof of nondispatch, resource credit or live custody.
    pub async fn record_mailbox_before_dispatch_report(
        &self,
        event: EventId,
        report: &MailboxReport,
        at: DateTime<Utc>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        if !matches!(report.outcome, MailboxOutcome::KnownFailure { reason }
            if reason != MailboxFailureReason::ExecutionFailed)
        {
            return Err(MailboxJournalError::InvalidContext);
        }
        self.record_report(event, report, MailboxReportDisposition::Ordinary, at, true)
            .await
    }

    async fn record_report(
        &self,
        event: EventId,
        report: &MailboxReport,
        disposition: MailboxReportDisposition,
        at: DateTime<Utc>,
        before_dispatch: bool,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = write(&mut tx, event, report, disposition, at, before_dispatch).await?;
        finish(tx, result).await
    }

    /// Only an original known choice whose retained native owners have joined
    /// can enter this mode. The unconstructible borrow is minted by that owner;
    /// public report/hold DATA and reopened journals cannot request settlement.
    pub(crate) async fn record_completed_mailbox_report(
        &self,
        completion: &crate::node::JoinedMailboxCompletion<'_>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let (event, report, at, hold) = completion.parts();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = write_completed(&mut tx, event, report, at, hold).await?;
        finish(tx, result).await
    }

    /// Actual never-hosted original only; public pre-dispatch report DATA stays
    /// ineligible for local credit. The private borrow is minted under its lock.
    pub(crate) async fn record_unused_mailbox_report(
        &self,
        original: &crate::node::NeverStartedMailboxOriginal<'_>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let (event, report, at, hold) = original.parts();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = write_unused(&mut tx, event, report, at, hold).await?;
        finish(tx, result).await
    }

    /// A distinct original attached-host proof, never a report/phase conversion.
    pub(crate) async fn record_unused_mailbox_host_report(
        &self,
        host: &crate::node::NeverStartedMailboxHost<'_>,
    ) -> Result<MailboxRecorded, MailboxJournalError> {
        let (event, report, at, hold) = host.parts();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = write_unused(&mut tx, event, report, at, Some(hold)).await?;
        finish(tx, result).await
    }

    /// Historical fixed intent, even after expiry. No current delivery permit.
    pub async fn mailbox_report(
        &self,
        command: MailboxCommandId,
    ) -> Result<Option<MailboxSavedReport>, MailboxJournalError> {
        let mut tx = self.pool.begin().await?;
        let Some(original) = attempt::read(&mut tx, command).await? else {
            return Ok(None);
        };
        let saved = load(&mut tx, &original).await?;
        tx.commit().await?;
        Ok(saved)
    }
}

// Caller owns the write transaction. Keeping report and settlement mechanics on
// one connection makes every terminal/history/binding/accounting write atomic.
pub(super) async fn write(
    conn: &mut Transaction<'_, Sqlite>,
    event: EventId,
    report: &MailboxReport,
    disposition: MailboxReportDisposition,
    at: DateTime<Utc>,
    before_dispatch: bool,
) -> Result<MailboxRecorded, MailboxJournalError> {
    let bytes = serde_json::to_vec(report).map_err(|_| MailboxJournalError::Incomplete)?;
    if bytes.len() > MAX_MAILBOX_REPORT_JSON_BYTES {
        return Err(MailboxJournalError::InvalidContext);
    }
    let original = attempt::read(conn, report.command_id)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    if original.attempt_id != report.attempt_id {
        return Err(MailboxJournalError::Conflict);
    }
    if before_dispatch
        && !matches!(
            original.status,
            ProviderAttemptState::Prepared | ProviderAttemptState::FailedBeforeDispatch
        )
    {
        return Err(MailboxJournalError::Conflict);
    }
    if let Some(saved) = load(conn, &original).await? {
        if saved.event_id != event || saved.report != *report || saved.disposition != disposition {
            return Err(MailboxJournalError::Conflict);
        }
        return Ok(MailboxRecorded::Existing);
    }
    let used: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mailbox_report_bindings WHERE event_id=?)")
            .bind(event.to_string())
            .fetch_one(&mut **conn)
            .await?;
    if used {
        return Err(MailboxJournalError::Conflict);
    }
    if let Some(change) = transition(&original, report, disposition)? {
        attempt::write(conn, &original, change, at.into()).await?;
    }
    sqlx::query(
        "INSERT INTO mailbox_report_bindings(command_id,attempt_id,event_id) VALUES(?,?,?)",
    )
    .bind(report.command_id.to_string())
    .bind(report.attempt_id.to_string())
    .bind(event.to_string())
    .execute(&mut **conn)
    .await?;
    sqlx::query("INSERT INTO mailbox_outgoing_reports(event_id,command_id,attempt_id,channel_version,disposition,report_json,report_sha256,recorded_at) VALUES(?,?,?,?,?,?,?,?)")
            .bind(event.to_string()).bind(report.command_id.to_string()).bind(report.attempt_id.to_string())
            .bind(MAILBOX_JOURNAL_CHANNEL_VERSION).bind(disposition.as_str())
            .bind(std::str::from_utf8(&bytes).map_err(|_|MailboxJournalError::Incomplete)?)
            .bind(Sha256::digest(&bytes).to_vec()).bind(at.to_rfc3339()).execute(&mut **conn).await?;
    // Check the complete frozen chain before committing; storage failure or
    // later consistency failure rolls state/history/marker/payload back.
    attempt::read(conn, report.command_id)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    Ok(MailboxRecorded::New)
}

// Mechanical transaction core. The only production caller above requires the
// original owner's joined-completion borrow; this helper issues no authority.
pub(super) async fn write_completed(
    conn: &mut Transaction<'_, Sqlite>,
    event: EventId,
    report: &MailboxReport,
    at: DateTime<Utc>,
    hold: &super::MailboxLocalHold,
) -> Result<MailboxRecorded, MailboxJournalError> {
    let result = write(
        conn,
        event,
        report,
        MailboxReportDisposition::Ordinary,
        at,
        false,
    )
    .await?;
    let attempt = attempt::read(conn, report.command_id)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    let saved = load(conn, &attempt)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    if saved.recorded_at != at {
        return Err(MailboxJournalError::Conflict);
    }
    let accounting = match result {
        MailboxRecorded::New => budget::settlement::record(conn, hold, &saved).await,
        MailboxRecorded::Existing => budget::settlement::check_recorded(conn, hold).await,
    };
    accounting.map_err(budget::settlement::journal_error)?;
    Ok(result)
}

// The production caller requires actual never-started original custody.
pub(super) async fn write_unused(
    conn: &mut Transaction<'_, Sqlite>,
    event: EventId,
    report: &MailboxReport,
    at: DateTime<Utc>,
    hold: Option<&super::MailboxLocalHold>,
) -> Result<MailboxRecorded, MailboxJournalError> {
    if !budget::settlement::unused_report(report) {
        return Err(MailboxJournalError::InvalidContext);
    }
    let result = write(
        conn,
        event,
        report,
        MailboxReportDisposition::Ordinary,
        at,
        true,
    )
    .await?;
    let attempt = attempt::read(conn, report.command_id)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    let saved = load(conn, &attempt)
        .await?
        .ok_or(MailboxJournalError::Incomplete)?;
    if saved.recorded_at != at {
        return Err(MailboxJournalError::Conflict);
    }
    if let Some(hold) = hold {
        let accounting = match result {
            MailboxRecorded::New => budget::settlement::record_unused(conn, hold, &saved).await,
            MailboxRecorded::Existing => {
                budget::settlement::check_unused_recorded(conn, hold).await
            }
        };
        accounting.map_err(budget::settlement::journal_error)?;
    } else {
        let (budget, settlement): (Option<i64>, Option<i64>) = sqlx::query_as(
            "SELECT local_budget_recorded,local_settlement_recorded FROM mailbox_attempts WHERE command_id=?")
            .bind(report.command_id.to_string()).fetch_one(&mut **conn).await?;
        let rows: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM mailbox_local_holds WHERE command_id=? OR attempt_id=?) + (SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=? OR attempt_id=?)")
            .bind(report.command_id.to_string()).bind(report.attempt_id.to_string())
            .bind(report.command_id.to_string()).bind(report.attempt_id.to_string())
            .fetch_one(&mut **conn).await?;
        if budget.is_some() || settlement.is_some() || rows != 0 {
            return Err(MailboxJournalError::Incomplete);
        }
    }
    Ok(result)
}
