//! Once-only accounting under the report transaction, never a public DATA API.
use super::super::{report, MailboxSavedReport};
use super::*;
use reasonbraid_core::MailboxOutcome;

pub(super) struct Accounting {
    pub retained: MailboxResources,
    pub measured: MailboxResources,
}

#[derive(sqlx::FromRow)]
struct Row {
    command_id: String,
    attempt_id: String,
    event_id: String,
    charged: String,
    recorded_at: String,
}

fn amounts(saved: &MailboxSavedReport, maximum: MailboxResources) -> Accounting {
    let usage = saved.report.reported_usage();
    Accounting {
        retained: MailboxResources {
            calls: if usage.calls.is_none() {
                maximum.calls
            } else {
                0
            },
            input_tokens: if usage.input_tokens.is_none() {
                maximum.input_tokens
            } else {
                0
            },
            output_tokens: if usage.output_tokens.is_none() {
                maximum.output_tokens
            } else {
                0
            },
            wall_clock_seconds: if usage.wall_clock_seconds.is_none() {
                maximum.wall_clock_seconds
            } else {
                0
            },
        },
        measured: MailboxResources {
            calls: usage.calls.unwrap_or(0),
            input_tokens: usage.input_tokens.unwrap_or(0),
            output_tokens: usage.output_tokens.unwrap_or(0),
            wall_clock_seconds: usage.wall_clock_seconds.unwrap_or(0),
        },
    }
}

fn known(saved: &MailboxSavedReport) -> bool {
    saved.disposition == super::super::MailboxReportDisposition::Ordinary
        && matches!(
            saved.report.outcome,
            MailboxOutcome::Answer { .. } | MailboxOutcome::Nonpublishable { .. }
        )
}

pub(super) async fn load(
    conn: &mut SqliteConnection,
    attempt: &MailboxAttemptSnapshot,
    maximum: MailboxResources,
) -> Result<Option<Accounting>, MailboxBudgetError> {
    let marker: Option<i64> = sqlx::query_scalar(
        "SELECT local_settlement_recorded FROM mailbox_attempts WHERE command_id=?",
    )
    .bind(attempt.command_id.to_string())
    .fetch_one(&mut *conn)
    .await?;
    let rows: Vec<Row> = sqlx::query_as("SELECT command_id,attempt_id,event_id,charged,recorded_at FROM mailbox_local_settlements WHERE command_id=? OR attempt_id=? LIMIT 2")
        .bind(attempt.command_id.to_string()).bind(attempt.attempt_id.to_string()).fetch_all(&mut *conn).await?;
    if marker.is_none() && rows.is_empty() {
        return Ok(None);
    }
    if marker != Some(1) || rows.len() != 1 || attempt.status != ProviderAttemptState::Completed {
        return Err(incomplete());
    }
    let row = &rows[0];
    let saved = report::load(conn, attempt).await?.ok_or_else(incomplete)?;
    let charge: MailboxResources = decode(row.charged.as_bytes())?;
    let expected = MailboxResources::try_from(
        saved
            .report
            .reported_usage()
            .unknown_charged_at(&maximum.dimensions()),
    )
    .map_err(|_| incomplete())?;
    if !known(&saved)
        || row.command_id != attempt.command_id.to_string()
        || row.attempt_id != attempt.attempt_id.to_string()
        || row.event_id != saved.event_id.to_string()
        || row.recorded_at != saved.recorded_at.to_rfc3339()
        || charge != expected
        || serde_json::to_string(&charge).map_err(|_| incomplete())? != row.charged
    {
        return Err(incomplete());
    }
    Ok(Some(amounts(&saved, maximum)))
}

// Preserve the native storage cause; arithmetic/consistency failures are fixed
// domain diagnostics and cannot be repaired from a supplied report copy.
pub(in crate::journal::mailbox) fn journal_error(error: MailboxBudgetError) -> MailboxJournalError {
    match error {
        MailboxBudgetError::Journal(error) => error,
        _ => MailboxJournalError::Incomplete,
    }
}

async fn original(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
) -> Result<(), MailboxBudgetError> {
    let command = super::super::storage::complete_command(conn, hold.command_id)
        .await?
        .ok_or_else(incomplete)?;
    let state = storage::read(conn, &Key::of(&command.command), Some(hold.command_id))
        .await?
        .ok_or_else(incomplete)?;
    if state.selected.as_ref() != Some(hold) {
        return Err(incomplete());
    }
    Ok(())
}

/// Called only by the private joined-completion report mode. An already saved
/// DATA report without a settlement is deliberately ineligible for promotion.
pub(in crate::journal::mailbox) async fn check_recorded(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
) -> Result<(), MailboxBudgetError> {
    original(conn, hold).await?;
    let attempt = super::super::attempt::read(conn, hold.command_id)
        .await?
        .ok_or_else(incomplete)?;
    load(conn, &attempt, hold.held)
        .await?
        .ok_or_else(incomplete)?;
    Ok(())
}

/// Caller owns the original completion borrow and report write transaction.
/// This helper is crate-private ledger mechanics; it supplies no live authority.
pub(in crate::journal::mailbox) async fn record(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
    saved: &MailboxSavedReport,
) -> Result<(), MailboxBudgetError> {
    original(conn, hold).await?;
    if !known(saved)
        || saved.report.command_id != hold.command_id
        || saved.report.attempt_id != hold.attempt_id
    {
        return Err(incomplete());
    }
    let charged = MailboxResources::try_from(
        saved
            .report
            .reported_usage()
            .unknown_charged_at(&hold.held.dimensions()),
    )
    .map_err(|_| incomplete())?;
    let changed = sqlx::query("UPDATE mailbox_attempts SET local_settlement_recorded=1 WHERE command_id=? AND attempt_id=? AND status='completed' AND local_budget_recorded=1 AND local_settlement_recorded IS NULL")
        .bind(hold.command_id.to_string()).bind(hold.attempt_id.to_string()).execute(&mut *conn).await?;
    if changed.rows_affected() != 1 {
        return Err(incomplete());
    }
    sqlx::query("INSERT INTO mailbox_local_settlements(command_id,attempt_id,event_id,charged,recorded_at) VALUES(?,?,?,?,?)")
        .bind(hold.command_id.to_string()).bind(hold.attempt_id.to_string()).bind(saved.event_id.to_string())
        .bind(serde_json::to_string(&charged).map_err(|_| incomplete())?).bind(saved.recorded_at.to_rfc3339())
        .execute(&mut *conn).await?;
    check_recorded(conn, hold).await
}
