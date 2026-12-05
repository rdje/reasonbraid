//! The quota/abuse machinery (`PHASE-7.1.3.2`, ADR-034, §16.11): the per-key
//! WINDOWED ceilings — the tenant, the principal, the resolver, the
//! destination, the initiator — riding the Phase-2 budget pattern. Configured
//! quota uses and ceiling denials are events in the caller's transaction;
//! the caller owns their commit/rollback and the unit being counted. Missing
//! configuration is a typed refusal without a quota event, since no quota row
//! exists to reference. Other caller-owned outcome/audit records are separate.
//!
//! Callers include tenant invites, principal MCP admitted calls, resolver and
//! destination acquisition, role initiation and sender messages. Their counted
//! units differ: an MCP handler refusal does not refund its prior admitted-call
//! use, while message replay consumes no new sender use. Missing configuration
//! is FAIL-CLOSED (`quota_unconfigured`); it never supplies an unlimited bound.
//! Migration 0047 backfilled the original tenant-invite default; enrollment
//! creates the applicable defaults for new tenants and principals.

use std::time::Duration;

use reasonbraid_core::UtcTimestamp;

use crate::db::{encode_utc_timestamp, PG_MIN_TIMESTAMP_UNIX_SECONDS};

/// The scope kinds (ADR-034's vocabulary).
pub const SCOPE_TENANT: &str = "tenant";
pub const SCOPE_PRINCIPAL: &str = "principal";
pub const SCOPE_RESOLVER: &str = "resolver";
pub const SCOPE_DESTINATION: &str = "destination";
/// A ROLE as the initiator of threads nobody asked it to start
/// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.1`, ROADMAP §11.5's rate bound): the
/// `initiator` scope counts `POST /v1/threads/auto` initiations, keyed by the
/// role id. ⛔ Its own scope rather than a second reader of `principal`, because
/// a quota row's scope has ONE meaning per surface and `principal` already
/// counts MCP write calls.
pub const SCOPE_INITIATOR: &str = "initiator";
/// A principal as the SENDER of messages (`PARTICIPATION.2.2`, REASONBRAID-DOC-0255
/// §5): the `sender` scope counts `POST /v1/messages` sends, keyed by the
/// principal id. ⛔ Its own scope for the reason `initiator` is: `principal`
/// already counts MCP write calls.
pub const SCOPE_SENDER: &str = "sender";

/// The complete vocabulary (the check validates its argument against it).
pub const SCOPE_KINDS: [&str; 6] = [
    SCOPE_TENANT,
    SCOPE_PRINCIPAL,
    SCOPE_RESOLVER,
    SCOPE_DESTINATION,
    SCOPE_INITIATOR,
    SCOPE_SENDER,
];

/// The dev-profile default bound (the invite-storm quota): 1000 per hour.
pub const DEV_DEFAULT_INVITE_CEILING: i64 = 1000;
pub const DEV_DEFAULT_WINDOW_SECS: i64 = 3600;

/// The dev-profile default bound for the MCP write gate's per-principal
/// scope (`.3.5.1`): 1000 write calls per hour — the call-volume bound,
/// generous for the demo, still a bound.
pub const DEV_DEFAULT_PRINCIPAL_CEILING: i64 = 1000;

/// The dev-profile default bound for the two ACQUISITION scopes
/// (`SIGNOFF-REPAIR.11.14.3.14`): 1000 acquisitions per hour, per tenant, per
/// resolver and per destination. The same shape as the two above, and the same
/// honesty — ⛔ this is not a measured production figure, and `.11.6` forbids
/// proposing one before the population is measured. What this leaf decided is
/// the SHAPE of the bound, not its number.
pub const DEV_DEFAULT_ACQUISITION_CEILING: i64 = 1000;

/// The dev-profile default bound for the `initiator` scope
/// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.1`): 1000 autonomous initiations per
/// hour, per role. The same shape and the same honesty as the four above — ⛔
/// not a measured figure; what the leaf decided is that the bound exists and
/// what it counts. `migrations/0089` backfills the row for roles that existed
/// before this binding.
pub const DEV_DEFAULT_INITIATION_CEILING: i64 = 1000;

/// The dev-profile default bound for the `sender` scope (`PARTICIPATION.2.2`):
/// 1000 messages per hour, per principal. The same shape and the same honesty
/// as the five above — ⛔ not a measured figure. `migrations/0122` backfills the
/// row for every principal that existed before this binding.
pub const DEV_DEFAULT_SEND_CEILING: i64 = 1000;

/// The wildcard scope id: a tenant's DEFAULT bound for a scope whose member
/// space the server does not control (`SIGNOFF-REPAIR.11.14.3.14`).
///
/// Acquisition resolver/destination member spaces are not enumerated when a
/// tenant is created: resolvers grow at runtime and destinations span the open
/// internet. Their open-scope check uses a tenant default unless a specific row
/// exists. Other callers use their explicit per-tenant or per-principal rows.
///
/// [`check_open_scope_in_tx`] refuses when neither specific nor default row
/// exists. [`check_in_tx`] requires the exact row it is given; it does not
/// implicitly fall back to this id. A default is configuration, not an absent
/// row reinterpreted as permission.
pub const SCOPE_DEFAULT_ID: &str = "*";

/// A configured ceiling refusal leaves a provisional `quota_events` denial;
/// missing configuration has no quota row/event. The caller owns event commit
/// or rollback and its other outcome/audit records. Storage failure is not a
/// quota verdict.
#[derive(Debug)]
pub enum QuotaError {
    /// The scope has NO configured quota — the typed fail-closed refusal.
    Unconfigured {
        scope_kind: String,
        scope_id: String,
    },
    /// The window's recorded uses reached the ceiling (the denial row is
    /// already written).
    Exceeded { ceiling: i64, window_seconds: i64 },
    /// The storage layer failed — NOT a quota verdict (the caller maps this
    /// to its own internal failure).
    Storage(sqlx::Error),
}

impl std::fmt::Display for QuotaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QuotaError::Unconfigured {
                scope_kind,
                scope_id,
            } => write!(
                f,
                "no quota is configured for the {scope_kind} scope `{scope_id}` — the surface is refused until a bound exists"
            ),
            QuotaError::Exceeded {
                ceiling,
                window_seconds,
            } => write!(
                f,
                "the quota is exhausted: {ceiling} uses within {window_seconds}s — the denial is recorded"
            ),
            QuotaError::Storage(e) => write!(f, "quota storage failure: {e}"),
        }
    }
}

impl std::error::Error for QuotaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            QuotaError::Storage(e) => Some(e),
            _ => None,
        }
    }
}

/// Insert the dev-profile default quotas for a NEW tenant (the enroll path
/// calls this in the tenant-creation transaction).
pub(crate) async fn insert_defaults_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
) -> Result<(), sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds) \
         VALUES ($1, $2, $3, $2, $4, $5)",
    )
    .bind(format!("quo_{tenant_id}_invites"))
    .bind(tenant_id)
    .bind(SCOPE_TENANT)
    .bind(DEV_DEFAULT_INVITE_CEILING)
    .bind(DEV_DEFAULT_WINDOW_SECS)
    .execute(&mut *tx)
    .await?;
    // The two acquisition scopes get a DEFAULT row rather than one per member,
    // because the server controls neither member space
    // (`SIGNOFF-REPAIR.11.14.3.14`). `migrations/0068` backfills the same two
    // rows for tenants that existed before this binding.
    for scope_kind in [SCOPE_RESOLVER, SCOPE_DESTINATION] {
        sqlx::query(
            "INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds) \
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (tenant_id, scope_kind, scope_id) DO NOTHING",
        )
        .bind(format!("quo_{tenant_id}_{scope_kind}_default"))
        .bind(tenant_id)
        .bind(scope_kind)
        .bind(SCOPE_DEFAULT_ID)
        .bind(DEV_DEFAULT_ACQUISITION_CEILING)
        .bind(DEV_DEFAULT_WINDOW_SECS)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Insert the dev-profile default quota for a NEW principal (the
/// principal-creation paths — the enroll + the card-import — call this in
/// their identity-insert transaction; the `.3.5.1` MCP write gate checks
/// this scope fail-closed: an unbound principal is the typed
/// `quota_unconfigured` refusal).
pub(crate) async fn insert_principal_default_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    principal_id: &str,
) -> Result<(), sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(format!("quo_{principal_id}_writes"))
    .bind(tenant_id)
    .bind(SCOPE_PRINCIPAL)
    .bind(principal_id)
    .bind(DEV_DEFAULT_PRINCIPAL_CEILING)
    .bind(DEV_DEFAULT_WINDOW_SECS)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Insert the dev-profile default `initiator` quota for a NEW role
/// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.1`). The two role-creation paths — the
/// enrolment and the card import — call this in the identity-insert
/// transaction, beside [`insert_principal_default_in_tx`]: a role exists with
/// its initiation bound, because `POST /v1/threads/auto` checks the scope
/// fail-closed and an unbound role is the typed `quota_unconfigured` refusal.
/// Only a role gets the row — a human cannot initiate autonomously.
pub(crate) async fn insert_initiator_default_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    role_id: &str,
) -> Result<(), sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(format!("quo_{role_id}_initiations"))
    .bind(tenant_id)
    .bind(SCOPE_INITIATOR)
    .bind(role_id)
    .bind(DEV_DEFAULT_INITIATION_CEILING)
    .bind(DEV_DEFAULT_WINDOW_SECS)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Insert the dev-profile default `sender` quota for a NEW principal
/// (`PARTICIPATION.2.2`), role or human, beside [`insert_principal_default_in_tx`]:
/// `POST /v1/messages` checks the scope fail-closed, so a principal exists with
/// its send bound.
pub(crate) async fn insert_sender_default_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    principal_id: &str,
) -> Result<(), sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query(
        "INSERT INTO usage_quotas (quota_id, tenant_id, scope_kind, scope_id, ceiling, window_seconds) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(format!("quo_{principal_id}_sends"))
    .bind(tenant_id)
    .bind(SCOPE_SENDER)
    .bind(principal_id)
    .bind(DEV_DEFAULT_SEND_CEILING)
    .bind(DEV_DEFAULT_WINDOW_SECS)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The check for a scope whose member space the server does not control
/// (`SIGNOFF-REPAIR.11.14.3.14`): the specific row wins, the tenant's
/// [`SCOPE_DEFAULT_ID`] row is the fallback, and the absence of BOTH is the same
/// fail-closed `quota_unconfigured` refusal [`check_in_tx`] already gives.
///
/// Most-specific-wins is one extra existence probe rather than a second
/// counting path, so the window arithmetic, the recorded `use`/`denial` and the
/// transaction semantics below are reached unchanged whichever row applies.
pub(crate) async fn check_open_scope_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    scope_kind: &str,
    scope_id: &str,
    at: UtcTimestamp,
) -> Result<(), QuotaError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    let specific: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM usage_quotas \
         WHERE tenant_id = $1 AND scope_kind = $2 AND scope_id = $3)",
    )
    .bind(tenant_id)
    .bind(scope_kind)
    .bind(scope_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(QuotaError::Storage)?;
    let effective = if specific { scope_id } else { SCOPE_DEFAULT_ID };
    check_in_tx(&mut *tx, tenant_id, scope_kind, effective, at).await
}

/// Read the original configured row while retaining its serialization lock.
/// Both ordinary checks and sender prelocking use this one SQL definition.
async fn locked_quota<E>(
    mut tx: E,
    tenant_id: &str,
    scope_kind: &str,
    scope_id: &str,
) -> Result<Option<(String, i64, i64)>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    sqlx::query_as(
        "SELECT quota_id, ceiling, window_seconds FROM usage_quotas \
         WHERE tenant_id = $1 AND scope_kind = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(scope_kind)
    .bind(scope_id)
    .fetch_optional(&mut *tx)
    .await
}

/// Retain the sender's quota lock BEFORE sampling admission time. This writes
/// no quota event and grants no permission: the caller must still authorize,
/// validate the send and run check_in_tx on the same transaction. False records
/// missing configuration; keep that refusal rather than take a new, possibly
/// waited lock after admission if a row appears later.
pub(crate) async fn lock_sender_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant_id: &str,
    sender: &str,
) -> Result<bool, sqlx::Error> {
    Ok(locked_quota(&mut **tx, tenant_id, SCOPE_SENDER, sender)
        .await?
        .is_some())
}

/// The in-transaction check (the budget-machinery pattern): count the
/// window's recorded USES; under the ceiling, record a `use` and pass; at
/// the ceiling, record a `denial` and refuse. Both rows commit with the
/// caller's transaction. Missing configuration returns `Unconfigured` without
/// a quota event. A caller rollback removes provisional uses/denials; the unit
/// counted by committed uses belongs to that caller's contract.
pub(crate) async fn check_in_tx<'e, E>(
    mut tx: E,
    tenant_id: &str,
    scope_kind: &str,
    scope_id: &str,
    at: UtcTimestamp,
) -> Result<(), QuotaError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = sqlx::Postgres>,
{
    if !SCOPE_KINDS.contains(&scope_kind) {
        return Err(QuotaError::Unconfigured {
            scope_kind: scope_kind.to_string(),
            scope_id: scope_id.to_string(),
        });
    }
    // Locked before the window is counted (`SIGNOFF-REPAIR.4.5.3`): a concurrent
    // check waits here and then counts the use this one records. Unlocked, two
    // checks each counted the uses committed so far and both passed a quota
    // with room for one.
    let row = locked_quota(&mut *tx, tenant_id, scope_kind, scope_id)
        .await
        .map_err(QuotaError::Storage)?;
    let Some((quota_id, ceiling, window_seconds)) = row else {
        return Err(QuotaError::Unconfigured {
            scope_kind: scope_kind.to_string(),
            scope_id: scope_id.to_string(),
        });
    };

    let seconds = u64::try_from(window_seconds).map_err(|_| {
        QuotaError::Storage(sqlx::Error::Protocol(
            "stored quota window is negative".to_owned(),
        ))
    })?;
    let window_start = finite_window_start(at, Duration::from_secs(seconds))
        .map(encode_utc_timestamp)
        .transpose()
        .map_err(QuotaError::Storage)?;
    // A window starting before the store's finite calendar includes its
    // entire finite history. Keep the lower bound strict at the exact floor.
    let recent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM quota_events \
         WHERE quota_id = $1 AND kind = 'use' AND at > COALESCE($2, '-infinity'::timestamptz)",
    )
    .bind(&quota_id)
    .bind(window_start)
    .fetch_one(&mut *tx)
    .await
    .map_err(QuotaError::Storage)?;

    let kind = if recent >= ceiling { "denial" } else { "use" };
    sqlx::query("INSERT INTO quota_events (quota_id, kind, at) VALUES ($1, $2, $3)")
        .bind(&quota_id)
        .bind(kind)
        .bind(encode_utc_timestamp(at).map_err(QuotaError::Storage)?)
        .execute(&mut *tx)
        .await
        .map_err(QuotaError::Storage)?;

    if kind == "denial" {
        return Err(QuotaError::Exceeded {
            ceiling,
            window_seconds,
        });
    }
    Ok(())
}

fn finite_window_start(at: UtcTimestamp, age: Duration) -> Option<UtcTimestamp> {
    at.checked_sub_duration(age)
        .filter(|start| start.unix_seconds() >= PG_MIN_TIMESTAMP_UNIX_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_cutoff_preserves_the_postgresql_floor_at_microsecond_precision() {
        let epoch = UtcTimestamp::from_unix_parts(0, 0).unwrap();
        let floor = UtcTimestamp::from_unix_parts(PG_MIN_TIMESTAMP_UNIX_SECONDS, 0).unwrap();
        let age = Duration::from_secs(PG_MIN_TIMESTAMP_UNIX_SECONDS.unsigned_abs());
        let microsecond = Duration::from_micros(1);
        assert_eq!(finite_window_start(epoch, age), Some(floor));
        assert_eq!(
            finite_window_start(epoch.checked_add_duration(microsecond).unwrap(), age),
            floor.checked_add_duration(microsecond)
        );
        assert_eq!(
            finite_window_start(epoch.checked_sub_duration(microsecond).unwrap(), age),
            None
        );
        assert_eq!(
            finite_window_start(epoch, Duration::from_secs(i64::MAX.unsigned_abs())),
            None
        );
    }
}
