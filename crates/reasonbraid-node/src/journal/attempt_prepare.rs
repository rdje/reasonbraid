//! Canonical attempt preparation on the caller's connection.
use reasonbraid_core::UtcTimestamp;
use sqlx::SqliteConnection;

use super::JournalError;

pub(super) async fn write(
    conn: &mut SqliteConnection,
    attempt_id: &str,
    operation_id: &str,
    at: UtcTimestamp,
) -> Result<(), JournalError> {
    let exists: Option<String> =
        sqlx::query_scalar("SELECT operation_id FROM operations WHERE operation_id = ?")
            .bind(operation_id)
            .fetch_optional(&mut *conn)
            .await?;
    if exists.is_none() {
        return Err(JournalError::NotFound {
            what: "operation",
            id: operation_id.to_string(),
        });
    }
    let at_s = at.to_rfc3339();
    let res = sqlx::query(
        "INSERT OR IGNORE INTO attempts \
         (attempt_id, operation_id, status, created_at, updated_at) \
         VALUES (?, ?, 'prepared', ?, ?)",
    )
    .bind(attempt_id)
    .bind(operation_id)
    .bind(&at_s)
    .bind(&at_s)
    .execute(&mut *conn)
    .await?;
    if res.rows_affected() == 0 {
        return Err(JournalError::AlreadyExists {
            what: "attempt",
            id: attempt_id.to_string(),
        });
    }
    Ok(())
}
