//! Once-only accounting under the report transaction, never a public DATA API.
use super::super::{report, MailboxSavedReport};
use super::*;
use reasonbraid_core::{MailboxFailureReason, MailboxOutcome, MailboxReport};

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

pub(in crate::journal::mailbox) fn unused_report(report: &MailboxReport) -> bool {
    matches!(report.outcome, MailboxOutcome::KnownFailure { reason }
        if reason != MailboxFailureReason::ExecutionFailed)
        && report.usage.as_ref().is_some_and(|usage| {
            usage.calls == Some(0)
                && usage.input_tokens == Some(0)
                && usage.output_tokens == Some(0)
                && usage.wall_clock_seconds == Some(0)
        })
}

fn unused(saved: &MailboxSavedReport) -> bool {
    saved.disposition == super::super::MailboxReportDisposition::Ordinary
        && unused_report(&saved.report)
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
    if marker != Some(1) || rows.len() != 1 {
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
    let valid_terminal = match attempt.status {
        ProviderAttemptState::Completed => known(&saved),
        ProviderAttemptState::FailedBeforeDispatch => unused(&saved),
        _ => false,
    };
    if !valid_terminal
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
    check_recorded_for(conn, hold, false).await
}

pub(in crate::journal::mailbox) async fn check_unused_recorded(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
) -> Result<(), MailboxBudgetError> {
    check_recorded_for(conn, hold, true).await
}

async fn check_recorded_for(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
    unused: bool,
) -> Result<(), MailboxBudgetError> {
    original(conn, hold).await?;
    let attempt = super::super::attempt::read(conn, hold.command_id)
        .await?
        .ok_or_else(incomplete)?;
    let expected = if unused {
        ProviderAttemptState::FailedBeforeDispatch
    } else {
        ProviderAttemptState::Completed
    };
    if attempt.status != expected {
        return Err(incomplete());
    }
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
    record_for(conn, hold, saved, false).await
}

pub(in crate::journal::mailbox) async fn record_unused(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
    saved: &MailboxSavedReport,
) -> Result<(), MailboxBudgetError> {
    record_for(conn, hold, saved, true).await
}

async fn record_for(
    conn: &mut SqliteConnection,
    hold: &MailboxLocalHold,
    saved: &MailboxSavedReport,
    before_dispatch: bool,
) -> Result<(), MailboxBudgetError> {
    original(conn, hold).await?;
    if !(if before_dispatch {
        unused(saved)
    } else {
        known(saved)
    }) || saved.report.command_id != hold.command_id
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
    let status = if before_dispatch {
        "failed_before_dispatch"
    } else {
        "completed"
    };
    let changed = sqlx::query("UPDATE mailbox_attempts SET local_settlement_recorded=1 WHERE command_id=? AND attempt_id=? AND status=? AND local_budget_recorded=1 AND local_settlement_recorded IS NULL")
        .bind(hold.command_id.to_string()).bind(hold.attempt_id.to_string()).bind(status).execute(&mut *conn).await?;
    if changed.rows_affected() != 1 {
        return Err(incomplete());
    }
    sqlx::query("INSERT INTO mailbox_local_settlements(command_id,attempt_id,event_id,charged,recorded_at) VALUES(?,?,?,?,?)")
        .bind(hold.command_id.to_string()).bind(hold.attempt_id.to_string()).bind(saved.event_id.to_string())
        .bind(serde_json::to_string(&charged).map_err(|_| incomplete())?).bind(saved.recorded_at.to_rfc3339())
        .execute(&mut *conn).await?;
    check_recorded_for(conn, hold, before_dispatch).await
}
