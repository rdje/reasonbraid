//! Decode durable admission metadata on the caller's existing connection.
use chrono::{DateTime, Utc};
use reasonbraid_core::CachedDecision;
use sqlx::SqliteConnection;

use super::JournalError;

// Columns are absent together for pre-admission/plain channel rows. Preserve
// their missing-decision behavior rather than constructing an implied allow.
type CachedDecisionRow = (Option<String>, Option<String>, Option<i64>);

pub(super) async fn read(
    conn: &mut SqliteConnection,
    command_id: &str,
) -> Result<Option<CachedDecision>, JournalError> {
    let row: Option<CachedDecisionRow> = sqlx::query_as(
        "SELECT policy_digest, decided_at, revocation_epoch FROM commands WHERE command_id = ?",
    )
    .bind(command_id)
    .fetch_optional(conn)
    .await?;
    let Some((Some(policy_digest), Some(decided_at), Some(revocation_epoch))) = row else {
        return Ok(None);
    };
    let decided_at = DateTime::parse_from_rfc3339(&decided_at)
        .map(|date| date.with_timezone(&Utc))
        .map_err(|_| JournalError::CorruptState {
            key: "commands.decided_at",
            value: decided_at,
        })?;
    let revocation_epoch =
        u64::try_from(revocation_epoch).map_err(|_| JournalError::CorruptState {
            key: "commands.revocation_epoch",
            value: revocation_epoch.to_string(),
        })?;
    Ok(Some(CachedDecision::allow(
        decided_at,
        revocation_epoch,
        policy_digest,
    )))
}
