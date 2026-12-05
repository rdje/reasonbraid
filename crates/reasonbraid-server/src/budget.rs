//! The development budget engine, server side (`PHASE-0.5.2`; `ROADMAP.md` §14.3,
//! §14.6): multi-dimensional ceilings, atomic reservations against the CURRENTLY HELD
//! amount, settlement with real usage, release, and recorded denials.
//!
//! # The invariant this enforces
//!
//! **A reservation is only issued when the ceiling covers (held + requested)** —
//! held being every active, unexpired or potentially consumed reservation plus
//! everything settled. The check and the insert are ONE transaction, serialized
//! against other admissions by the ceiling row lock. Denials are rows too — the audit trail
//! covers what was NOT reserved.
//!
//! # Settlement semantics
//!
//! Settling with usage LOWER than the reservation frees the difference implicitly
//! (held = active + settled). Usage HIGHER than the reservation is recorded as an
//! overrun (the §14.3 "estimate error" leg) — never clamped, never dropped.

use reasonbraid_core::{BudgetDimensions, BudgetError, ReservationReference, UtcTimestamp};
use sqlx::PgPool;
use time::Duration;

/// THE rule for whether a reservation row `r` still HOLDS its dimensions at the
/// instant bound to `$2` (`SIGNOFF-REPAIR.4.5.1`). One copy, read by admission,
/// by the spend breaker and by the usage inspection, so what the ledger enforces
/// and what an operator is shown cannot disagree.
///
/// An active hold counts while its window is open, and past it once work was
/// offered or its attempt's outcome is UNKNOWN ([`hold_for_unknown_outcome_in_tx`]):
/// delivery may have led to a call, and §14.6 releases only amounts not
/// potentially consumed. Offering is conservative exposure, not proof of dispatch.
/// Before this rule the window alone decided, so ten minutes after a lost
/// response its allowance was lent again.
macro_rules! holding {
    () => {
        "(r.status = 'active' AND (r.expires_at > $2 OR r.outcome_unknown_at IS NOT NULL OR r.potentially_consumed_at IS NOT NULL))"
    };
}
pub(crate) use holding;

/// The reservation the engine issued (the node verifies it before dispatching).
#[derive(Debug, Clone, PartialEq)]
pub struct Reservation {
    pub reference: ReservationReference,
    pub ceiling_id: String,
    pub tenant_id: String,
    pub thread_id: String,
    pub expires_at: UtcTimestamp,
}

/// The outcome of settling a reservation: actual usage vs the hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Settlement {
    /// True when actual usage exceeded the reserved dimensions (recorded, never clamped).
    pub overrun: bool,
    /// The usage dims the reservation did not cover (the overrun amount).
    pub overrun_dimensions: BudgetDimensions,
}

/// Create a ceiling for one thread (the dev profile's scoping unit).
pub async fn create_ceiling(
    pool: &PgPool,
    ceiling_id: &str,
    tenant_id: &str,
    thread_id: &str,
    dimensions: &BudgetDimensions,
) -> Result<(), sqlx::Error> {
    let mut conn = pool.acquire().await?;
    create_ceiling_in_tx(&mut *conn, ceiling_id, tenant_id, thread_id, dimensions).await
}

/// The transactional body of [`create_ceiling`] — shared with the `.6.1` thread-create
/// handler so the ceiling row commits in the SAME transaction as the thread's event
/// (`BUDGET-003`: a thread exists with its ceiling, not without one).
pub(crate) async fn create_ceiling_in_tx<'e, E>(
    mut tx: E,
    ceiling_id: &str,
    tenant_id: &str,
    thread_id: &str,
    dimensions: &BudgetDimensions,
) -> Result<(), sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO budget_ceilings (ceiling_id, tenant_id, thread_id, dimensions, policy_version) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(ceiling_id)
    .bind(tenant_id)
    .bind(thread_id)
    .bind(serde_json::to_value(dimensions).expect("dimensions serialize"))
    .bind("dev-budget-1")
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Reserve `requested` against a ceiling, atomically, for `held_for`. The result is a
/// typed [`BudgetError::Unavailable`] when the ceiling does not cover it — and the
/// denial row is committed either way.
pub async fn create_reservation(
    pool: &PgPool,
    ceiling_id: &str,
    tenant_id: &str,
    thread_id: &str,
    requested: &BudgetDimensions,
    held_for: Duration,
    at: UtcTimestamp,
) -> Result<Reservation, BudgetError> {
    let mut tx = crate::db::begin(pool)
        .await
        .map_err(reservation_storage_error)?;
    let result = create_reservation_in_tx(
        &mut *tx, ceiling_id, tenant_id, thread_id, requested, held_for, at,
    )
    .await;
    // The denial row (when the ceiling refused) must COMMIT even though the call
    // returns an error — denials are audit records too.
    tx.commit().await.map_err(reservation_storage_error)?;
    result
}

fn reservation_storage_error(error: sqlx::Error) -> BudgetError {
    BudgetError::Unavailable {
        detail: error.to_string(),
    }
}

/// The transactional body of [`create_reservation`] — shared with the `.6.2`
/// invite/challenge dispatch so the reservation (or its denial row) commits in the
/// SAME transaction as the thread event and the inbox enqueue. The caller owns
/// `BEGIN`/`COMMIT`. Logical unavailability may record a ceiling denial or a
/// breaker trip; missing/malformed input need not create a reservation row.
/// New compositions use the detailed breaker API to keep storage failure
/// distinct from a logical refusal requiring a committed latch.
pub(crate) async fn create_reservation_in_tx<'e, E>(
    mut tx: E,
    ceiling_id: &str,
    tenant_id: &str,
    thread_id: &str,
    requested: &BudgetDimensions,
    held_for: Duration,
    at: UtcTimestamp,
) -> Result<Reservation, BudgetError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    // The admission LOCKS the ceiling it decides against before summing what it
    // holds (`SIGNOFF-REPAIR.4.5.3`): a concurrent admission waits here, and
    // under READ COMMITTED its later sum sees the hold this one commits. Read
    // unlocked, two admissions each saw room for one call and both held it.
    let ceiling_row: Option<(String, String, serde_json::Value)> = sqlx::query_as(
        "SELECT ceiling_id, tenant_id, dimensions FROM budget_ceilings \
         WHERE ceiling_id = $1 FOR UPDATE",
    )
    .bind(ceiling_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(reservation_storage_error)?;
    let Some((_, _, dimensions)) = ceiling_row else {
        return Err(BudgetError::Unavailable {
            detail: format!("ceiling `{ceiling_id}` does not exist"),
        });
    };
    let ceiling: BudgetDimensions = serde_json::from_value(dimensions).expect("stored dims parse");

    // THE spend circuit breaker (`.3.2`, backlog 23): the per-TENANT latch
    // checks before any ceiling math. While tripped, every NEW reservation
    // is refused with the typed reason; an armed-but-untripped breaker trips
    // (in THIS transaction) the moment the tenant's recorded spend — settled
    // usage + active holds across all its ceilings — crosses the threshold.
    check_spend_breaker_in_tx(&mut *tx, tenant_id, requested, at).await?;

    // held = holding reservations ([`holding!`]) + settled usage, summed in Rust
    // over the stored rows. The ceiling lock above is what makes the sum safe
    // to decide on: no other admission of this ceiling commits between this
    // read and this transaction's insert.
    let held_rows: Vec<serde_json::Value> = sqlx::query_scalar(concat!(
        "SELECT COALESCE( \
             CASE WHEN ",
        holding!(),
        " THEN r.dimensions ELSE r.usage END, \
             '{}'::jsonb) \
         FROM budget_reservations r \
         WHERE r.ceiling_id = $1 AND r.status IN ('active', 'settled')",
    ))
    .bind(ceiling_id)
    .bind(crate::db::encode_utc_timestamp(at).map_err(reservation_storage_error)?)
    .fetch_all(&mut *tx)
    .await
    .map_err(reservation_storage_error)?;
    let mut held = BudgetDimensions::default();
    for row in held_rows {
        let dims: BudgetDimensions =
            serde_json::from_value(row).map_err(|e| BudgetError::Unavailable {
                detail: format!("stored held amount is malformed: {e}"),
            })?;
        // A sum past `u64` fails closed: a ledger that cannot be summed cannot
        // vouch for room (`SIGNOFF-REPAIR.4.5.2`).
        held = held.add(&dims).map_err(|e| BudgetError::Unavailable {
            detail: format!("the ceiling's held sum cannot be counted: {e}"),
        })?;
    }

    let remaining = ceiling
        .subtract(&held)
        .map_err(|e| BudgetError::Unavailable {
            detail: format!("the ceiling's ledger is inconsistent: {e}"),
        })?;

    if !remaining.covers(requested) {
        // The denial is itself the audit record (the id is server-generated).
        sqlx::query(
            "INSERT INTO budget_reservations \
             (reservation_id, ceiling_id, tenant_id, thread_id, dimensions, status, reason, created_at) \
             VALUES (gen_random_uuid()::text, $1, $2, $3, $4, 'denied', $5, $6)",
        )
        .bind(ceiling_id)
        .bind(tenant_id)
        .bind(thread_id)
        .bind(serde_json::to_value(requested).expect("dims serialize"))
        .bind(format!(
            "the ceiling does not cover the requested dimensions (held: {held:?})"
        ))
        .bind(crate::db::encode_utc_timestamp(at).map_err(reservation_storage_error)?)
        .execute(&mut *tx)
        .await
        .map_err(reservation_storage_error)?;
        return Err(BudgetError::Unavailable {
            detail: "the ceiling does not cover the requested dimensions".to_string(),
        });
    }

    let duration = held_for.unsigned_abs();
    let requested_expires_at = if held_for.is_negative() {
        at.checked_sub_duration(duration)
    } else {
        at.checked_add_duration(duration)
    }
    .ok_or_else(|| BudgetError::Unavailable {
        detail: "the reservation expiry is outside the UTC range".to_string(),
    })?;
    // `SIGNOFF-REPAIR.11.30` — RETURNING, not the Rust-side value. `TIMESTAMPTZ`
    // is MICROSECOND precision, so the row truncates whatever nanosecond instant
    // was bound to it; the held-amount query above then lends against the
    // truncated column. Reading the stored instants back is what makes the proof
    // and the ledger one value instead of two that agree to within a microsecond.
    let (reservation_id, expires_at, issued_at) =
        sqlx::query_as::<_, (String, time::OffsetDateTime, time::OffsetDateTime)>(
            "INSERT INTO budget_reservations \
         (reservation_id, ceiling_id, tenant_id, thread_id, dimensions, status, expires_at, created_at) \
         VALUES (gen_random_uuid()::text, $1, $2, $3, $4, 'active', $5, $6) \
         RETURNING reservation_id, expires_at, created_at",
        )
    .bind(ceiling_id)
    .bind(tenant_id)
    .bind(thread_id)
    .bind(serde_json::to_value(requested).expect("dims serialize"))
        .bind(crate::db::encode_utc_timestamp(requested_expires_at).map_err(reservation_storage_error)?)
        .bind(crate::db::encode_utc_timestamp(at).map_err(reservation_storage_error)?)
        .fetch_one(&mut *tx)
        .await
        .and_then(|(reservation_id, expires_at, issued_at)| {
            Ok((
                reservation_id,
                crate::db::decode_utc_timestamp(expires_at, "expires_at")?,
                crate::db::decode_utc_timestamp(issued_at, "created_at")?,
            ))
        })
        .map_err(reservation_storage_error)?;

    Ok(Reservation {
        reference: ReservationReference {
            reservation_id: reservation_id.clone(),
            dimensions: *requested,
            // The ledger's own `created_at`, for the same reason as the window
            // below: a proof that dates itself from a second clock is a second
            // derivation of a value the row already holds.
            issued_at,
            // The stored server-clock dispatch boundary, not a second
            // derivation. Offered/unknown potentially consumed allowance may
            // remain counted beyond it; window closure is not release proof.
            expires_at,
        },
        ceiling_id: ceiling_id.to_string(),
        tenant_id: tenant_id.to_string(),
        thread_id: thread_id.to_string(),
        expires_at,
    })
}

/// Settle a reservation with ACTUAL usage: the row records the usage (which may
/// overrun the hold — reported, never clamped) and stops holding anything.
pub async fn settle_reservation(
    pool: &PgPool,
    reservation_id: &str,
    usage: &BudgetDimensions,
    at: UtcTimestamp,
) -> Result<Option<Settlement>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    settle_reservation_in_tx(&mut *conn, reservation_id, usage, at).await
}

/// Keep a hold counted past its window because its attempt's outcome is UNKNOWN
/// (`SIGNOFF-REPAIR.4.5.1`; see [`holding!`]). Called when the node dead-letters
/// the work item as `retry_requires_authorization`, which is its report that a
/// provider response was lost; `reservation_id` is the one the SERVER stored on
/// that item, and `tenant_id` binds it to the tenant whose guard is held.
///
/// A hold whose window has already closed is stamped too, which can take the
/// ledger over its ceiling: that errs toward counting a possible charge, never
/// toward lending it again. The first stamp stands; a settled or released row is
/// terminal and untouched. Returns whether a row was stamped.
///
/// `attempt` is the `(node, attempt)` the dead letter names
/// (`SIGNOFF-REPAIR.4.5.1.1`), recorded so an operator's verdict on that
/// attempt settles this hold ([`settle_adjudicated_hold_in_tx`]). A dead letter
/// from before the node named its attempt stamps without one; its hold stays
/// counted until an operator settles it otherwise.
pub(crate) async fn hold_for_unknown_outcome_in_tx<'e, E>(
    mut tx: E,
    reservation_id: &str,
    tenant_id: &str,
    attempt: Option<(&str, &str)>,
    at: UtcTimestamp,
) -> Result<bool, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let stamped = sqlx::query(
        "UPDATE budget_reservations SET outcome_unknown_at = $3, \
                outcome_unknown_node_id = $4, outcome_unknown_attempt_id = $5 \
         WHERE reservation_id = $1 AND tenant_id = $2 \
           AND status = 'active' AND outcome_unknown_at IS NULL",
    )
    .bind(reservation_id)
    .bind(tenant_id)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .bind(attempt.map(|(node, _)| node))
    .bind(attempt.map(|(_, attempt)| attempt))
    .execute(&mut *tx)
    .await?;
    Ok(stamped.rows_affected() == 1)
}

/// Settle the hold an unknown outcome kept counted when the server prepares
/// the handshake directive carrying an operator's ruling
/// (`SIGNOFF-REPAIR.4.5.1.1`, §11.3's fourth option, §14.6). `failed_known`
/// proves the call did not charge, so the hold is RELEASED. `completed` says
/// it did, by an amount nobody measured, so the hold is SETTLED at its full
/// held dimensions, the most it was allowed to cost. Any other verdict settles
/// nothing. Idempotent: only an `active` hold stamped for this `(node,
/// attempt)` moves. Returns the reservation settled, if any.
pub(crate) async fn settle_adjudicated_hold_in_tx<'e, E>(
    mut tx: E,
    node_id: &str,
    attempt_id: &str,
    verdict: &str,
    at: UtcTimestamp,
) -> Result<Option<String>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let held: Option<(String, serde_json::Value)> = sqlx::query_as(
        "SELECT reservation_id, dimensions FROM budget_reservations \
         WHERE outcome_unknown_node_id = $1 AND outcome_unknown_attempt_id = $2 \
           AND status = 'active' FOR UPDATE",
    )
    .bind(node_id)
    .bind(attempt_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((reservation_id, dimensions)) = held else {
        return Ok(None);
    };
    match verdict {
        "failed_known" => {
            sqlx::query(
                "UPDATE budget_reservations SET status = 'released', settled_at = $2 \
                 WHERE reservation_id = $1 AND status = 'active'",
            )
            .bind(&reservation_id)
            .bind(crate::db::encode_utc_timestamp(at)?)
            .execute(&mut *tx)
            .await?;
        }
        "completed" => {
            let held: BudgetDimensions = serde_json::from_value(dimensions)
                .map_err(|e| sqlx::Error::Protocol(format!("the stored hold is malformed: {e}")))?;
            settle_reservation_in_tx(&mut *tx, &reservation_id, &held, at).await?;
        }
        _ => return Ok(None),
    }
    Ok(Some(reservation_id))
}

/// The transactional body of [`settle_reservation`] — shared with the `.6.2`
/// work-result path so a node's reported usage settles the reservation in the SAME
/// transaction as the contribution it produced. Idempotent: a settled/released/
/// denied row is terminal, so a duplicate event or an idempotency replay settles
/// nothing twice.
pub(crate) async fn settle_reservation_in_tx<'e, E>(
    tx: E,
    reservation_id: &str,
    usage: &BudgetDimensions,
    at: UtcTimestamp,
) -> Result<Option<Settlement>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    settle_charging_in_tx(tx, reservation_id, at, |_| *usage).await
}

/// Settle a reported terminal attempt's reservation (`SIGNOFF-REPAIR.11.62`): each
/// dimension the hold metered and the reported usage leaves unknown is charged
/// at the held amount ([`BudgetDimensions::unknown_charged_at`]), read from the
/// ledger's own row rather than from anything the node sent. A missing count,
/// or one that is not a whole number, used to settle as nothing spent.
pub(crate) async fn settle_reported_in_tx<'e, E>(
    tx: E,
    reservation_id: &str,
    reported: &BudgetDimensions,
    at: UtcTimestamp,
) -> Result<Option<Settlement>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    settle_charging_in_tx(tx, reservation_id, at, |held| {
        reported.unknown_charged_at(held)
    })
    .await
}

/// The one settlement: `charge` turns the reservation's held dimensions into
/// what the attempt is charged.
async fn settle_charging_in_tx<'e, E>(
    mut tx: E,
    reservation_id: &str,
    at: UtcTimestamp,
    charge: impl FnOnce(&BudgetDimensions) -> BudgetDimensions,
) -> Result<Option<Settlement>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let row: Option<(String, serde_json::Value, String)> = sqlx::query_as(
        "SELECT ceiling_id, dimensions, status FROM budget_reservations WHERE reservation_id = $1",
    )
    .bind(reservation_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((_, reserved_json, status)) = row else {
        return Ok(None);
    };
    if status != "active" {
        return Ok(None); // settled/released/denied rows are terminal — idempotent no-op
    }
    let reserved: BudgetDimensions =
        serde_json::from_value(reserved_json).expect("stored dims parse");
    let usage = &charge(&reserved);

    // The overrun = usage minus reserved, per dimension, floored at 0.
    fn overrun_of(held: Option<u64>, used: Option<u64>) -> Option<u64> {
        let held = held.unwrap_or(0);
        let used = used.unwrap_or(0);
        (used > held).then(|| used - held)
    }
    let overrun_dimensions = BudgetDimensions {
        calls: overrun_of(reserved.calls, usage.calls),
        input_tokens: overrun_of(reserved.input_tokens, usage.input_tokens),
        output_tokens: overrun_of(reserved.output_tokens, usage.output_tokens),
        wall_clock_seconds: overrun_of(reserved.wall_clock_seconds, usage.wall_clock_seconds),
    };
    let overrun = overrun_dimensions != BudgetDimensions::default();

    sqlx::query(
        "UPDATE budget_reservations SET status = 'settled', usage = $2, settled_at = $3 \
         WHERE reservation_id = $1 AND status = 'active'",
    )
    .bind(reservation_id)
    .bind(serde_json::to_value(usage).expect("dims serialize"))
    .bind(crate::db::encode_utc_timestamp(at)?)
    .execute(&mut *tx)
    .await?;

    Ok(Some(Settlement {
        overrun,
        overrun_dimensions,
    }))
}

/// Release a reservation: it stops holding; the unused remainder returns to the pool.
pub async fn release_reservation(
    pool: &PgPool,
    reservation_id: &str,
    at: UtcTimestamp,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE budget_reservations SET status = 'released', settled_at = $2 \
         WHERE reservation_id = $1 AND status = 'active'",
    )
    .bind(reservation_id)
    .bind(crate::db::encode_utc_timestamp(at)?)
    .execute(pool)
    .await?;
    Ok(())
}

// ── Spend circuit breakers (`.3.2`; backlog 23) ─────────────────────────────

/// The per-tenant spend latch check, IN the caller's reservation transaction.
///
/// A tripped breaker refuses every new reservation with the typed reason; an
/// armed breaker trips the moment the tenant's recorded spend (settled usage
/// plus active thread holds and conservative mailbox amounts) plus the REQUESTED reservation
/// crosses the declared threshold. The trip and the refusal commit with the
/// caller's transaction — the latch never lags the ledger it guards.
pub(crate) async fn check_spend_breaker_in_tx<'e, E>(
    tx: E,
    tenant_id: &str,
    requested: &BudgetDimensions,
    at: UtcTimestamp,
) -> Result<(), BudgetError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    check_spend_breaker_detailed_in_tx(tx, tenant_id, requested, at)
        .await
        .map_err(|error| BudgetError::Unavailable {
            detail: match error {
                SpendError::Storage(error) => error.to_string(),
                SpendError::Unavailable { detail } => detail,
            },
        })
}

/// A logical refusal leaves the transaction usable. Actual SQL/storage failure
/// requires the caller to roll back its WHOLE transaction, never commit a guessed
/// logical trip or partial reservation/publication.
#[derive(Debug)]
pub(crate) enum SpendError {
    Storage(sqlx::Error),
    Unavailable { detail: String },
}

/// Retain this ACTUAL row lock on the caller's original transaction before its
/// final fresh authority/window checks. Caller already holds its actual tenant
/// coordination (also ordering creation when the breaker row is absent). This
/// returns no permission/lock token or cached admission snapshot.
pub(crate) async fn prelock_spend_breaker_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT tenant_id FROM spend_breakers WHERE tenant_id=$1 FOR UPDATE")
        .bind(tenant)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(())
}

/// Same projection and retained row lock as the compatibility wrapper above,
/// preserving storage failure for actual whole-transaction compositions.
pub(crate) async fn check_spend_breaker_detailed_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    requested: &BudgetDimensions,
    at: UtcTimestamp,
) -> Result<(), SpendError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let breaker: Option<(serde_json::Value, Option<time::OffsetDateTime>, Option<String>)> =
        // Locked for the same reason as the ceiling (`SIGNOFF-REPAIR.4.5.3`), and
        // it is the lock that matters across ceilings: two admissions against
        // different ceilings of one tenant share no ceiling lock, and the spend
        // below sums both. Taken after the ceiling, in every admission.
        sqlx::query_as(
            "SELECT threshold, tripped_at, tripped_reason FROM spend_breakers \
             WHERE tenant_id = $1 FOR UPDATE",
        )
        .bind(tenant_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(SpendError::Storage)?;
    let Some((threshold, tripped_at, tripped_reason)) = breaker else {
        return Ok(()); // no breaker armed
    };
    if let Some(tripped_at) = tripped_at {
        crate::db::decode_utc_timestamp(tripped_at, "tripped_at").map_err(SpendError::Storage)?;
        return Err(SpendError::Unavailable {
            detail: format!(
                "the tenant's spend circuit breaker is tripped{} — reset it before new work",
                tripped_reason
                    .as_deref()
                    .map(|r| format!(" ({r})"))
                    .unwrap_or_default()
            ),
        });
    }
    let threshold: BudgetDimensions =
        serde_json::from_value(threshold).map_err(|e| SpendError::Unavailable {
            detail: format!("the stored breaker threshold is malformed: {e}"),
        })?;

    // The tenant's recorded spend: settled usage + active holds, across every
    // ceiling (the breaker is tenant-scoped, unlike the per-thread ceilings).
    let spend_rows: Vec<serde_json::Value> = sqlx::query_scalar(concat!(
        "SELECT COALESCE( \
             CASE WHEN ",
        holding!(),
        " THEN r.dimensions ELSE r.usage END, \
             '{}'::jsonb) \
         FROM budget_reservations r \
         WHERE r.tenant_id = $1 AND r.status IN ('active', 'settled')",
    ))
    .bind(tenant_id)
    .bind(crate::db::encode_utc_timestamp(at).map_err(SpendError::Storage)?)
    .fetch_all(&mut *tx)
    .await
    .map_err(SpendError::Storage)?;
    let mut spend = BudgetDimensions::default();
    for row in spend_rows {
        let dims: BudgetDimensions =
            serde_json::from_value(row).map_err(|e| SpendError::Unavailable {
                detail: format!("stored spend is malformed: {e}"),
            })?;
        spend = spend.add(&dims).map_err(|e| SpendError::Unavailable {
            detail: format!("the tenant's recorded spend cannot be counted: {e}"),
        })?;
    }
    // SAME tenant latch already retained above. Count all original mailbox
    // commands using the exact conservative amount rules of recipient/root
    // admission; no thread reservation is fabricated for mailbox work.
    let mailbox = crate::mailbox::ledger::tenant_total_in_tx(&mut *tx, tenant_id)
        .await
        .map_err(|error| match error {
            crate::mailbox::ledger::Failure::Overflow(error) => SpendError::Unavailable {
                detail: format!("the tenant's mailbox spend cannot be counted: {error}"),
            },
            crate::mailbox::ledger::Failure::Storage(error) => SpendError::Storage(error),
        })?;
    spend = spend
        .add(&mailbox.dimensions())
        .map_err(|error| SpendError::Unavailable {
            detail: format!("the tenant's recorded spend cannot be counted: {error}"),
        })?;
    let projected = spend.add(requested).map_err(|e| SpendError::Unavailable {
        detail: format!("the tenant's recorded spend cannot be counted: {e}"),
    })?;

    // A dimension the threshold does not meter is NOT constrained by it (the
    // breaker is an addition to the ceiling, not a second ceiling).
    // `covers` fails closed on an unmetered dimension, which is right for a
    // ceiling and made a partial breaker trip on any work item at all
    // (`SIGNOFF-REPAIR.4.5.6`): compare only what the threshold meters.
    if threshold.covers(&projected.restricted_to(&threshold)) {
        return Ok(());
    }

    // THE trip: the latch flips in the caller's transaction, with the reason.
    sqlx::query(
        "UPDATE spend_breakers SET tripped_at = $2, tripped_reason = $3 \
         WHERE tenant_id = $1",
    )
    .bind(tenant_id)
    .bind(crate::db::encode_utc_timestamp(at).map_err(SpendError::Storage)?)
    .bind(format!(
        "the recorded spend {spend:?} plus the requested {requested:?} crossed the threshold {threshold:?}"
    ))
    .execute(&mut *tx)
    .await
    .map_err(SpendError::Storage)?;
    Err(SpendError::Unavailable {
        detail: format!(
            "the tenant's spend circuit breaker tripped: {spend:?} + {requested:?} crossed {threshold:?}"
        ),
    })
}

#[cfg(test)]
pub(crate) mod tests;
