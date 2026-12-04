//! Causal admission observations, independent of cross-clock retry estimates.
use reasonbraid_core::UtcTimestamp;
use serde_json::Value;
use sqlx::{Row, SqliteConnection};

use super::{with_refreshed_authorization, CommandInput, CommandRecorded, JournalError};

mod snapshot;
use snapshot::Snapshot;

fn cursor(value: &str) -> Result<i64, JournalError> {
    value
        .parse::<i64>()
        .ok()
        .filter(|value| *value >= 0)
        .ok_or_else(|| JournalError::CorruptState {
            key: "command admission cursor",
            value: value.to_owned(),
        })
}

fn corrupt(key: &'static str, value: &str) -> JournalError {
    JournalError::CorruptState {
        key,
        value: value.to_owned(),
    }
}

struct Delivery<'a> {
    kind: &'a str,
    cursor: Option<i64>,
    source: &'a str,
    unobserved_serial: i64,
}

async fn append(
    conn: &mut SqliteConnection,
    command: &str,
    delivery: Delivery<'_>,
    snapshot: &Snapshot,
    at: &str,
) -> Result<String, JournalError> {
    let key = if delivery.kind == "initial" {
        "initial".to_owned()
    } else {
        format!(
            "cursor:{}",
            delivery
                .cursor
                .ok_or_else(|| corrupt("retry observation", "a delivery cursor is required"))?
        )
    };
    sqlx::query(
        "INSERT INTO retry_admission_observations \
         (command_id, observation_key, kind, unobserved_serial, cursor, cursor_floor, source_cursor, \
          authz_ref, policy_digest, decided_at, revocation_epoch, authorization_payload, recorded_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(command)
    .bind(&key)
    .bind(delivery.kind)
    .bind(delivery.unobserved_serial)
    .bind(delivery.cursor)
    .bind(delivery.cursor)
    .bind(delivery.source)
    .bind(&snapshot.authz_ref)
    .bind(&snapshot.policy_digest)
    .bind(&snapshot.decided_at)
    .bind(snapshot.revocation_epoch)
    .bind(snapshot.authorization.to_string())
    .bind(at)
    .execute(conn)
    .await?;
    Ok(key)
}

async fn refresh(
    conn: &mut SqliteConnection,
    cmd: &CommandInput<'_>,
    payload: &Value,
) -> Result<(), JournalError> {
    sqlx::query(
        "UPDATE commands SET authz_ref = ?, policy_digest = ?, decided_at = ?, \
         revocation_epoch = ?, payload = ?, retry_write_serial = retry_write_serial + 1 \
         WHERE command_id = ?",
    )
    .bind(cmd.authz_ref)
    .bind(cmd.policy_digest)
    .bind(cmd.decided_at)
    .bind(cmd.revocation_epoch)
    .bind(payload)
    .bind(cmd.command_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// The caller holds one IMMEDIATE write transaction across all of these facts.
pub(super) async fn record(
    conn: &mut SqliteConnection,
    cmd: &CommandInput<'_>,
    at: UtcTimestamp,
) -> Result<CommandRecorded, JournalError> {
    let input = Snapshot::input(cmd);
    // Plain journal traffic has historically allowed opaque inspection labels.
    // A structurally valid admission, however, needs its real channel cursor.
    let delivered = match cursor(cmd.server_cursor) {
        Ok(value) => Some(value),
        Err(error) if input.identity().is_some() => return Err(error),
        Err(_) => None,
    };
    let at = at.to_rfc3339();
    let inserted = sqlx::query(
        "INSERT OR IGNORE INTO commands \
         (command_id, tenant_id, thread_id, payload, authz_ref, policy_digest, \
          decided_at, revocation_epoch, server_cursor, received_at, \
          retry_write_serial, retry_unobserved_serial) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, 0)",
    )
    .bind(cmd.command_id)
    .bind(cmd.tenant_id)
    .bind(cmd.thread_id)
    .bind(cmd.payload)
    .bind(cmd.authz_ref)
    .bind(cmd.policy_digest)
    .bind(cmd.decided_at)
    .bind(cmd.revocation_epoch)
    .bind(cmd.server_cursor)
    .bind(&at)
    .execute(&mut *conn)
    .await?
    .rows_affected()
        == 1;
    if inserted {
        append(
            conn,
            cmd.command_id,
            Delivery {
                kind: "initial",
                cursor: delivered,
                source: cmd.server_cursor,
                unobserved_serial: 0,
            },
            &input,
            &at,
        )
        .await?;
        return Ok(CommandRecorded {
            already_known: false,
        });
    }
    if cmd.decided_at.is_none() {
        return Ok(CommandRecorded {
            already_known: true,
        });
    }
    let row = sqlx::query("SELECT * FROM commands WHERE command_id = ?")
        .bind(cmd.command_id)
        .fetch_one(&mut *conn)
        .await?;
    if row.try_get::<String, _>("tenant_id")? != cmd.tenant_id
        || row.try_get::<String, _>("thread_id")? != cmd.thread_id
    {
        return Err(corrupt(
            "command binding",
            "admission redelivery changed the tenant or thread",
        ));
    }
    let latest: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(cursor) FROM retry_admission_observations WHERE command_id = ?",
    )
    .bind(cmd.command_id)
    .fetch_one(&mut *conn)
    .await?;
    if delivered.zip(latest).is_some_and(|(new, held)| new < held) {
        return Ok(CommandRecorded {
            already_known: true,
        });
    }
    let encoded: String = row.try_get("payload")?;
    let held_payload: Value =
        serde_json::from_str(&encoded).map_err(|error| JournalError::CorruptState {
            key: "command payload",
            value: error.to_string(),
        })?;
    let unobserved: i64 = row.try_get("retry_unobserved_serial")?;
    let payload = with_refreshed_authorization(held_payload, cmd.payload);
    let incoming = Snapshot::effective(cmd, &payload);
    let Some(delivered) = delivered else {
        // An incomplete descriptor can refuse dispatch, but cannot grant credit.
        refresh(conn, cmd, &payload).await?;
        return Ok(CommandRecorded {
            already_known: true,
        });
    };
    if let Some(observed) = sqlx::query(
        "SELECT * FROM retry_admission_observations WHERE command_id = ? AND cursor = ?",
    )
    .bind(cmd.command_id)
    .bind(delivered)
    .fetch_optional(&mut *conn)
    .await?
    {
        if !Snapshot::observation(&observed)?.same_facts(&incoming) {
            return Err(corrupt(
                "retry admission observation",
                "one delivery cursor carried conflicting authorization",
            ));
        }
        // Reapplying the latest authentic delivery may restore an old reader's
        // cache, but never creates another observation or retires more attempts.
        refresh(conn, cmd, &payload).await?;
        return Ok(CommandRecorded {
            already_known: true,
        });
    }
    let modern: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM retry_admission_observations \
         WHERE command_id = ? AND kind = 'initial' AND ? = 0)",
    )
    .bind(cmd.command_id)
    .bind(unobserved)
    .fetch_one(&mut *conn)
    .await?;
    let legacy_floor: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM retry_admission_observations \
         WHERE command_id = ? AND kind = 'legacy_floor' AND unobserved_serial = ?)",
    )
    .bind(cmd.command_id)
    .bind(unobserved)
    .fetch_one(&mut *conn)
    .await?;
    let floor: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(cursor_floor) FROM retry_admission_observations WHERE command_id = ?",
    )
    .bind(cmd.command_id)
    .fetch_one(&mut *conn)
    .await?;
    let renews = (modern || legacy_floor)
        && floor.is_none_or(|floor| delivered > floor)
        && incoming.identity().is_some();
    let key = append(
        conn,
        cmd.command_id,
        Delivery {
            kind: if renews { "renewal" } else { "delivery" },
            cursor: Some(delivered),
            source: cmd.server_cursor,
            unobserved_serial: unobserved,
        },
        &incoming,
        &at,
    )
    .await?;
    refresh(conn, cmd, &payload).await?;
    if renews {
        sqlx::query(
            "INSERT OR IGNORE INTO retry_refusal_retirements \
             (attempt_id, command_id, observation_key, recorded_at) \
             SELECT a.attempt_id, o.command_id, ?, ? FROM attempts a \
             JOIN operations o ON o.operation_id = a.operation_id \
             WHERE o.command_id = ? AND a.status = 'failed_before_dispatch'",
        )
        .bind(&key)
        .bind(&at)
        .bind(cmd.command_id)
        .execute(conn)
        .await?;
    }
    Ok(CommandRecorded {
        already_known: true,
    })
}

/// A server high-water observation only constrains unclassified legacy history.
pub(super) async fn establish_legacy_floor(
    conn: &mut SqliteConnection,
    high_water: i64,
    at: UtcTimestamp,
) -> Result<u64, JournalError> {
    if high_water < 0 {
        return Err(corrupt(
            "retry legacy high-water",
            "a nonnegative channel cursor is required",
        ));
    }
    let legacy: Vec<String> = sqlx::query_scalar(
        "SELECT c.server_cursor FROM commands c WHERE NOT EXISTS \
         (SELECT 1 FROM retry_admission_observations r WHERE r.command_id = c.command_id \
          AND ((r.kind = 'initial' AND c.retry_unobserved_serial = 0)
               OR (r.kind = 'legacy_floor'
                   AND r.unobserved_serial = c.retry_unobserved_serial)))",
    )
    .fetch_all(&mut *conn)
    .await?;
    if legacy.is_empty() {
        return Ok(0);
    }
    let ack: Option<String> =
        sqlx::query_scalar("SELECT value FROM channel_state WHERE key = 'last_acked_cursor'")
            .fetch_optional(&mut *conn)
            .await?;
    let ack = ack.as_deref().map(cursor).transpose()?.unwrap_or(0);
    let seen: Option<i64> =
        sqlx::query_scalar("SELECT MAX(cursor_floor) FROM retry_admission_observations")
            .fetch_one(&mut *conn)
            .await?;
    let mut floor = high_water.max(ack).max(seen.unwrap_or(0));
    for source in legacy {
        if let Ok(known) = cursor(&source) {
            floor = floor.max(known);
        }
        // Opaque pre-channel journal labels are annotations, not grant evidence.
        // The authenticated high-water point still covers earlier real deliveries.
    }
    let result = sqlx::query(
        "INSERT INTO retry_admission_observations \
         (command_id, observation_key, kind, unobserved_serial, cursor_floor, source_cursor, server_high_water, \
          durable_ack_floor, authz_ref, policy_digest, decided_at, revocation_epoch, \
          authorization_payload, recorded_at) \
         SELECT c.command_id, 'legacy-floor:' || c.retry_unobserved_serial, 'legacy_floor', \
                c.retry_unobserved_serial, ?, c.server_cursor, ?, ?, \
                c.authz_ref, c.policy_digest, c.decided_at, c.revocation_epoch, '{}', ? \
         FROM commands c WHERE NOT EXISTS \
         (SELECT 1 FROM retry_admission_observations r WHERE r.command_id = c.command_id \
          AND ((r.kind = 'initial' AND c.retry_unobserved_serial = 0)
               OR (r.kind = 'legacy_floor'
                   AND r.unobserved_serial = c.retry_unobserved_serial)))",
    )
    .bind(floor)
    .bind(high_water)
    .bind(ack)
    .bind(at.to_rfc3339())
    .execute(conn)
    .await?;
    Ok(result.rows_affected())
}

/// Count from the same read snapshot as the cached descriptor.
pub(super) async fn count(
    conn: &mut SqliteConnection,
    command: &str,
    operation: &str,
) -> Result<usize, JournalError> {
    let owner: Option<String> =
        sqlx::query_scalar("SELECT command_id FROM operations WHERE operation_id = ?")
            .bind(operation)
            .fetch_optional(&mut *conn)
            .await?;
    if owner.as_deref() != Some(command) {
        return Err(JournalError::NotFound {
            what: "operation for command",
            id: operation.to_owned(),
        });
    }
    let held = sqlx::query("SELECT * FROM commands WHERE command_id = ?")
        .bind(command)
        .fetch_one(&mut *conn)
        .await?;
    let encoded: String = held.try_get("payload")?;
    let payload: Value =
        serde_json::from_str(&encoded).map_err(|error| JournalError::CorruptState {
            key: "command payload",
            value: error.to_string(),
        })?;
    let unobserved: i64 = held.try_get("retry_unobserved_serial")?;
    let held = Snapshot::held(&held, &payload)?;
    let latest = sqlx::query(
        "SELECT * FROM retry_admission_observations WHERE command_id = ? \
         AND cursor IS NOT NULL ORDER BY cursor DESC LIMIT 1",
    )
    .bind(command)
    .fetch_optional(&mut *conn)
    .await?;
    // A cache changed outside this receipt writer gets no inferred credit.
    let credits = match latest {
        Some(row) => {
            row.try_get::<i64, _>("unobserved_serial")? == unobserved
                && Snapshot::observation(&row)?.same_facts(&held)
        }
        None => false,
    };
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM attempts a WHERE a.operation_id = ? AND NOT \
         (? AND a.status = 'failed_before_dispatch' AND EXISTS \
          (SELECT 1 FROM retry_refusal_retirements r \
           JOIN retry_admission_observations d \
             ON d.command_id = r.command_id AND d.observation_key = r.observation_key \
           WHERE r.attempt_id = a.attempt_id AND r.command_id = ? AND d.kind = 'renewal'))",
    )
    .bind(operation)
    .bind(credits)
    .bind(command)
    .fetch_one(conn)
    .await?;
    usize::try_from(count).map_err(|_| corrupt("retry attempt count", "count is outside usize"))
}

#[cfg(test)]
mod tests;
