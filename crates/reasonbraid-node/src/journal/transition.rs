//! Canonical transition writes inside a transaction owned by the caller.
use chrono::{DateTime, Utc};
use reasonbraid_core::{ProviderAttemptState, ProviderAttemptTransition};
use serde_json::Value;
use sqlx::{Sqlite, Transaction};

use super::{JournalError, ResultEvent};

pub(super) struct Change<'a> {
    pub attempt_id: &'a str,
    pub transition: ProviderAttemptTransition,
    pub provider_request_id: Option<&'a str>,
    pub evidence: Option<&'a Value>,
    pub event: Option<(&'a ResultEvent, u32)>,
    pub at: DateTime<Utc>,
}

/// Validate and write state, optional evidence, history and optional event. The
/// transaction remains with the caller; this function does not begin or commit
/// it. Later accounting/link writes may still fail and must undo all of it.
pub(super) async fn write(
    tx: &mut Transaction<'_, Sqlite>,
    change: Change<'_>,
) -> Result<ProviderAttemptState, JournalError> {
    let Change {
        attempt_id,
        transition,
        provider_request_id,
        evidence,
        event,
        at,
    } = change;
    let current_s: Option<String> =
        sqlx::query_scalar("SELECT status FROM attempts WHERE attempt_id = ?")
            .bind(attempt_id)
            .fetch_optional(&mut **tx)
            .await?;
    let current_s = current_s.ok_or_else(|| JournalError::NotFound {
        what: "attempt",
        id: attempt_id.to_string(),
    })?;
    let current = current_s.parse::<ProviderAttemptState>().map_err(
        |e: reasonbraid_core::UnknownProviderAttemptState| JournalError::UnknownStatus(e.0),
    )?;
    let next = current
        .apply(transition)
        .map_err(JournalError::InvalidTransition)?;

    let at_s = at.to_rfc3339();
    let res = sqlx::query(
        "UPDATE attempts \
         SET status = ?, \
             provider_request_id = COALESCE(?, provider_request_id), \
             evidence = COALESCE(?, evidence), \
             updated_at = ? \
         WHERE attempt_id = ? AND status = ?",
    )
    .bind(next.as_str())
    .bind(provider_request_id)
    .bind(evidence)
    .bind(&at_s)
    .bind(attempt_id)
    .bind(current.as_str())
    .execute(&mut **tx)
    .await?;
    if res.rows_affected() != 1 {
        return Err(JournalError::ConcurrentChange {
            what: "attempt",
            id: attempt_id.to_string(),
        });
    }

    let seq: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM attempt_transitions WHERE attempt_id = ?",
    )
    .bind(attempt_id)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO attempt_transitions (attempt_id, seq, from_status, to_status, at) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(attempt_id)
    .bind(seq)
    .bind(current.as_str())
    .bind(next.as_str())
    .bind(&at_s)
    .execute(&mut **tx)
    .await?;

    if let Some((event, version)) = event {
        sqlx::query(
            "INSERT INTO outgoing_events (event_id, operation_id, payload, emitted_at, channel_version) \
             SELECT ?, operation_id, ?, ?, ? FROM attempts WHERE attempt_id = ?",
        )
        .bind(&event.event_id)
        .bind(&event.payload)
        .bind(&at_s)
        .bind(i64::from(version))
        .bind(attempt_id)
        .execute(&mut **tx)
        .await?;
    }

    Ok(next)
}
