//! PostgreSQL transactions (`SIGNOFF-REPAIR.11.2.12`) and stored-value conversion.
//!
//! ⛔ WHY NOT `pool.begin()`. SQLx 0.8.6 counts a transaction only once its
//! `BEGIN` is acknowledged (`sqlx-postgres-0.8.6/src/transaction.rs`), and its
//! rollback guard rolls back only a counted one. A caller dropped in between,
//! such as a handler whose client disconnected, returns a connection that is
//! still inside a transaction, and the pool's ping on return succeeds there.
//! Measured by `a_begin_cancelled_before_its_acknowledgement_leaves_no_transaction_behind`
//! (`crates/reasonbraid-server/tests/atomic_transaction.rs`): the backend stayed
//! `idle in transaction`, and the next request's acknowledged write was undone
//! by an unrelated rollback on that connection.
//!
//! So `BEGIN` runs on its own task. A caller that gives up abandons the task,
//! not the `BEGIN`: the task finishes, the transaction it returns is counted,
//! and dropping it queues the driver's own `ROLLBACK` before the connection is
//! reused. The normal path costs one task spawn and no extra round trip.
//! `authority::transaction`'s guarded runner solves the same window its own way,
//! by closing a connection whose commit was not confirmed.

use reasonbraid_core::{InvalidUtcTimestamp, UtcTimestamp};
use sqlx::{PgPool, Postgres, Transaction};
use time::OffsetDateTime;

/// PostgreSQL's finite timestamp floor, Julian day 0 at midnight UTC
/// (Gregorian 4714-11-24 BC, astronomical year -4713).
pub(crate) const PG_MIN_TIMESTAMP_UNIX_SECONDS: i64 = -210_866_803_200;

/// Begin a transaction on a connection from `pool`, safely against the caller
/// being cancelled while `BEGIN` is in flight. Use this, never `pool.begin()`.
pub async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let pool = pool.clone();
    match tokio::spawn(async move { pool.begin().await }).await {
        Ok(result) => result,
        Err(join) if join.is_panic() => std::panic::resume_unwind(join.into_panic()),
        // Only a runtime shutting down cancels the task, and the pool goes with it.
        Err(_) => Err(sqlx::Error::WorkerCrashed),
    }
}

/// Check a PostgreSQL result against the public UTC calendar.
pub(crate) fn decode_utc_timestamp(
    at: OffsetDateTime,
    column: &str,
) -> Result<UtcTimestamp, sqlx::Error> {
    UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond()).ok_or_else(|| {
        sqlx::Error::ColumnDecode {
            index: column.to_owned(),
            source: Box::new(InvalidUtcTimestamp),
        }
    })
}

/// Keep the full fraction until the PostgreSQL driver encodes its signed
/// distance from the database epoch in whole microseconds.
pub(crate) fn encode_utc_timestamp(at: UtcTimestamp) -> Result<OffsetDateTime, sqlx::Error> {
    OffsetDateTime::from_unix_timestamp_nanos(at.unix_nanoseconds())
        .map_err(|error| sqlx::Error::Encode(Box::new(error)))
}

/// Reconstruct UTC from a whole-microsecond Unix count.
pub(crate) fn from_timestamp_micros(micros: i128) -> Option<UtcTimestamp> {
    let seconds = i64::try_from(micros.div_euclid(1_000_000)).ok()?;
    let nanos = (micros.rem_euclid(1_000_000) * 1_000) as u32;
    UtcTimestamp::from_unix_parts(seconds, nanos)
}
