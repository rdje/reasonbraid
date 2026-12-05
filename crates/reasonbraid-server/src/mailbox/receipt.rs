//! Original command transport receipt data, never execution or BODY permission.

use reasonbraid_core::{MailboxCommandId, TenantId, UtcTimestamp};
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use time::OffsetDateTime;

use super::ExecutionNodeKey;
use crate::authority::{self, GuardMode};

pub(crate) mod guarded;

/// Derived by the trusted delivery caller, not authenticated by these IDs.
/// Current node credential/lease/original site binding must be validated by the
/// endpoint after its waits and before commit. No payload accounting selector.
pub(crate) struct Scope {
    pub tenant: TenantId,
    pub node: ExecutionNodeKey,
    pub command: MailboxCommandId,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Receipt {
    pub command_id: String,
    pub exposed_at: UtcTimestamp,
    pub received_at: UtcTimestamp,
}

impl sqlx::FromRow<'_, PgRow> for Receipt {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            command_id: row.try_get("command_id")?,
            exposed_at: crate::db::decode_utc_timestamp(row.try_get("exposed_at")?, "exposed_at")?,
            received_at: crate::db::decode_utc_timestamp(
                row.try_get("received_at")?,
                "received_at",
            )?,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotFound,
    Incomplete,
    NotExposed,
    Closed,
    ClockBeforeExposure,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Recorded(Receipt),
    Existing(Receipt),
    Refused(Refusal),
}

struct Accounting {
    state: String,
    exposed_at: Option<UtcTimestamp>,
    received_at: Option<UtcTimestamp>,
    valid: bool,
}

impl sqlx::FromRow<'_, PgRow> for Accounting {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let timestamp = |column| {
            row.try_get::<Option<OffsetDateTime>, _>(column)?
                .map(|value| crate::db::decode_utc_timestamp(value, column))
                .transpose()
        };
        Ok(Self {
            state: row.try_get("state")?,
            exposed_at: timestamp("exposed_at")?,
            received_at: timestamp("received_at")?,
            valid: row.try_get("valid")?,
        })
    }
}

/// Caller owns commit/rollback and all actual authenticated-node premises.
/// This helper acquires the actual shared tenant guard, then only accounting;
/// call it before any lower receipt/report rows. No pool, HTTP, input ACK,
/// usage/charge, new attempt, BODY or ownership proof is produced here.
pub(crate) async fn record_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    scope: &Scope,
) -> Result<Outcome, sqlx::Error> {
    let tenant = scope.tenant.to_string();
    let command = scope.command.to_string();
    let node = scope.node.to_string();
    let refused = |reason| Ok(Outcome::Refused(reason));
    authority::transaction::acquire_in_tx(tx, scope.tenant, GuardMode::Shared).await?;
    let original: Option<String> = sqlx::query_scalar(
        "SELECT command_id FROM mailbox_commands WHERE tenant_id=$1 AND command_id=$2 AND node_id=$3",
    ).bind(&tenant).bind(&command).bind(&node).fetch_optional(&mut **tx).await?;
    if original.is_none() {
        return refused(Refusal::NotFound);
    }
    let locked: Option<String> = sqlx::query_scalar(
        "SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR UPDATE",
    ).bind(&tenant).bind(&command).fetch_optional(&mut **tx).await?;
    if locked.is_none() {
        return refused(Refusal::Incomplete);
    }
    // Fresh related data AFTER all accounting waits, not the lock statement's
    // earlier snapshot. Original command fields are immutable.
    let row: Option<Accounting> = sqlx::query_as(
        "SELECT a.state,a.exposed_at,a.received_at,mailbox_accounting_row_valid(a,c) AS valid
         FROM mailbox_command_accounting a JOIN mailbox_commands c
           ON (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
         WHERE a.tenant_id=$1 AND a.command_id=$2 AND c.node_id=$3",
    )
    .bind(&tenant)
    .bind(&command)
    .bind(&node)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(row) = row else {
        return refused(Refusal::Incomplete);
    };
    if !row.valid {
        return refused(Refusal::Incomplete);
    }
    if let Some(received_at) = row.received_at {
        let Some(exposed_at) = row.exposed_at else {
            return refused(Refusal::Incomplete);
        };
        return Ok(Outcome::Existing(Receipt {
            command_id: command,
            exposed_at,
            received_at,
        }));
    }
    if row.state == "reserved" {
        return refused(Refusal::NotExposed);
    }
    if row.state != "offered" {
        return refused(Refusal::Closed);
    }
    let receipt: Option<Receipt> = sqlx::query_as(
        "WITH receipt_clock AS MATERIALIZED (SELECT clock_timestamp() AS at)
         UPDATE mailbox_command_accounting a
         SET state='received',received_at=receipt_clock.at
         FROM mailbox_commands c CROSS JOIN receipt_clock
         WHERE (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id)
           AND a.tenant_id=$1 AND a.command_id=$2 AND c.node_id=$3
           AND a.state='offered' AND a.received_at IS NULL
           AND a.exposed_at IS NOT NULL AND receipt_clock.at>=a.exposed_at
         RETURNING a.command_id,a.exposed_at,a.received_at",
    )
    .bind(&tenant)
    .bind(&command)
    .bind(&node)
    .fetch_optional(&mut **tx)
    .await?;
    match receipt {
        Some(receipt) => Ok(Outcome::Recorded(receipt)),
        None => refused(Refusal::ClockBeforeExposure),
    }
}
