//! Finite, conservative host accounting records in the existing node journal.
//! Recording a scope or hold grants no provider dispatch permission. The trusted
//! node issuer and both budget gates must independently admit the real producer.

use chrono::{DateTime, Utc};
use reasonbraid_core::{BudgetDimensions, ReservationReference};
use serde_json::{json, Value};
use sqlx::{sqlite::SqliteRow, Row, SqliteConnection};
use uuid::Uuid;

use super::{ClockCorrection, Journal, JournalError};

mod closure;
mod facts;
mod measured;
mod terminal;
mod turn;
pub use closure::HostBudgetClosure;
pub use facts::{HostCallEvent, HostCallFact, HostCallUsage};
pub use measured::HostMeasuredUsage;
pub use terminal::{HostTurnFinalization, HostTurnOutcome};
pub use turn::HostTurnAccounting;

/// Storage failure or a refused bounded accounting operation.
#[derive(Debug)]
pub enum HostBudgetError {
    /// The underlying durable state could not be read or committed.
    Journal(JournalError),
    /// The requested envelope/hold violates a finite limit or lifecycle gate.
    Refused(&'static str),
}

impl std::fmt::Display for HostBudgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Journal(error) => error.fmt(f),
            Self::Refused(reason) => write!(f, "host budget refused: {reason}"),
        }
    }
}

impl std::error::Error for HostBudgetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(error) => Some(error),
            Self::Refused(_) => None,
        }
    }
}

impl From<JournalError> for HostBudgetError {
    fn from(error: JournalError) -> Self {
        Self::Journal(error)
    }
}

impl From<sqlx::Error> for HostBudgetError {
    fn from(error: sqlx::Error) -> Self {
        Self::Journal(JournalError::Sql(error))
    }
}

/// Six finite maxima: calls, input/output tokens, active seconds and request/response bytes.
/// Unknown dimensions and values beyond SQLite's exact integer range refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostBudgetLimits {
    amounts: [i64; 6],
}

impl HostBudgetLimits {
    /// Require every metered dimension and bound all six values to i64::MAX.
    pub fn new(
        dimensions: BudgetDimensions,
        request_bytes: u64,
        response_bytes: u64,
    ) -> Result<Self, HostBudgetError> {
        let mut amounts = [0; 6];
        for (index, amount) in [
            dimensions.calls,
            dimensions.input_tokens,
            dimensions.output_tokens,
            dimensions.wall_clock_seconds,
            Some(request_bytes),
            Some(response_bytes),
        ]
        .into_iter()
        .enumerate()
        {
            amounts[index] = i64::try_from(
                amount.ok_or(HostBudgetError::Refused("all host limits must be finite"))?,
            )
            .map_err(|_| HostBudgetError::Refused("host limit exceeds exact integer range"))?;
        }
        Ok(Self { amounts })
    }

    /// The finite calls/token/time dimensions, for comparison with a parent hold.
    pub fn dimensions(self) -> BudgetDimensions {
        BudgetDimensions {
            calls: Some(self.amounts[0] as u64),
            input_tokens: Some(self.amounts[1] as u64),
            output_tokens: Some(self.amounts[2] as u64),
            wall_clock_seconds: Some(self.amounts[3] as u64),
        }
    }

    /// Maximum aggregate request bytes.
    pub fn request_bytes(self) -> u64 {
        self.amounts[4] as u64
    }

    /// Maximum aggregate response bytes.
    pub fn response_bytes(self) -> u64 {
        self.amounts[5] as u64
    }
}

const COLUMNS: [&str; 6] = [
    "calls",
    "input_tokens",
    "output_tokens",
    "wall_clock_seconds",
    "request_bytes",
    "response_bytes",
];

fn read_limits(row: &SqliteRow) -> Result<HostBudgetLimits, HostBudgetError> {
    let mut amounts = [0; 6];
    for (index, column) in COLUMNS.into_iter().enumerate() {
        amounts[index] = row.try_get(column)?;
        if amounts[index] < 0 {
            return Err(corrupt("negative stored host amount").into());
        }
    }
    Ok(HostBudgetLimits { amounts })
}

fn corrupt(error: impl std::fmt::Display) -> JournalError {
    JournalError::CorruptState {
        key: "host budget scope",
        value: error.to_string(),
    }
}

/// A stored immutable envelope snapshot, not a permit. Editing this returned
/// value cannot alter its durable binding or the ledger's admission checks.
#[derive(Debug, Clone)]
pub struct HostBudgetScope {
    pub scope_id: String,
    pub attempt_id: String,
    pub binding: Value,
    pub limits: HostBudgetLimits,
    /// Absolute deadline in the local journal's clock domain; never renewed.
    pub deadline: DateTime<Utc>,
}

/// One durable maximum, conservatively retained until separately proven usage.
/// This record is not a dispatch permit and does not assert that a call occurred.
#[derive(Debug, Clone)]
pub struct HostCallHold {
    pub call_id: String,
    pub scope_id: String,
    pub maximum: HostBudgetLimits,
}

async fn correction(conn: &mut SqliteConnection) -> Result<ClockCorrection, JournalError> {
    let value: Option<String> =
        sqlx::query_scalar("SELECT value FROM channel_state WHERE key='clock_offset_ms'")
            .fetch_optional(&mut *conn)
            .await?;
    let offset = value
        .map(|value| {
            value
                .parse::<i64>()
                .map_err(|_| JournalError::CorruptState {
                    key: "clock_offset_ms",
                    value,
                })
        })
        .transpose()?
        .unwrap_or(0);
    ClockCorrection::from_offset_ms(offset)
}

async fn read_scope(
    conn: &mut SqliteConnection,
    scope_id: &str,
) -> Result<HostBudgetScope, HostBudgetError> {
    let row = sqlx::query("SELECT * FROM host_budget_scopes WHERE scope_id=?")
        .bind(scope_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(HostBudgetError::Refused("unknown host scope"))?;
    Ok(HostBudgetScope {
        scope_id: row.try_get("scope_id")?,
        attempt_id: row.try_get("attempt_id")?,
        binding: serde_json::from_str(row.try_get("binding_json")?).map_err(corrupt)?,
        limits: read_limits(&row)?,
        deadline: DateTime::parse_from_rfc3339(row.try_get("deadline")?)
            .map_err(corrupt)?
            .with_timezone(&Utc),
    })
}

async fn held(
    conn: &mut SqliteConnection,
    scope_id: &str,
) -> Result<HostBudgetLimits, HostBudgetError> {
    let row = sqlx::query(
        "SELECT COALESCE(SUM(calls),0) AS calls, \
         COALESCE(SUM(input_tokens),0) AS input_tokens, \
         COALESCE(SUM(output_tokens),0) AS output_tokens, \
         COALESCE(SUM(wall_clock_seconds),0) AS wall_clock_seconds, \
         COALESCE(SUM(request_bytes),0) AS request_bytes, \
         COALESCE(SUM(response_bytes),0) AS response_bytes \
         FROM host_call_holds WHERE scope_id=?",
    )
    .bind(scope_id)
    .fetch_one(&mut *conn)
    .await?;
    read_limits(&row)
}

async fn open_scope(
    conn: &mut SqliteConnection,
    scope_id: &str,
    now: DateTime<Utc>,
) -> Result<HostBudgetScope, HostBudgetError> {
    let scope = read_scope(conn, scope_id).await?;
    if closure::read_closure(conn, scope_id).await?.is_some() {
        return Err(HostBudgetError::Refused("host budget scope is closed"));
    }
    let status: String = sqlx::query_scalar("SELECT status FROM attempts WHERE attempt_id=?")
        .bind(&scope.attempt_id)
        .fetch_one(&mut *conn)
        .await?;
    if status != "dispatched" || now >= scope.deadline {
        return Err(HostBudgetError::Refused(
            "outer attempt or host deadline is closed",
        ));
    }
    let reservation: ReservationReference =
        serde_json::from_value(scope.binding["reservation"].clone()).map_err(corrupt)?;
    reservation
        .applicable_at(correction(conn).await?.server_time_at(now)?)
        .map_err(|_| HostBudgetError::Refused("parent dispatch window is closed"))?;
    Ok(scope)
}

impl Journal {
    /// Freeze a finite envelope against an existing prepared physical attempt.
    /// Parent reservation and authorization metadata come from the command row;
    /// callers cannot substitute a tenant/command/reservation. This checks data
    /// binding and window, not the issuer's independent admission/local hold.
    pub async fn record_host_budget_scope(
        &self,
        attempt_id: &str,
        limits: HostBudgetLimits,
        deadline: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<HostBudgetScope, HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let row = sqlx::query(
            "SELECT a.status, a.operation_id, c.command_id, c.tenant_id, c.thread_id, \
             c.payload, c.authz_ref, c.policy_digest, c.decided_at, c.revocation_epoch \
             FROM attempts a JOIN operations o ON o.operation_id=a.operation_id \
             JOIN commands c ON c.command_id=o.command_id WHERE a.attempt_id=?",
        )
        .bind(attempt_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(HostBudgetError::Refused("unknown outer attempt"))?;
        if row.try_get::<&str, _>("status")? != "prepared" {
            return Err(HostBudgetError::Refused(
                "scope requires a prepared outer attempt",
            ));
        }
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM host_budget_scopes WHERE attempt_id=?)",
        )
        .bind(attempt_id)
        .fetch_one(&mut *tx)
        .await?;
        if exists {
            return Err(HostBudgetError::Refused(
                "outer attempt already has a frozen scope",
            ));
        }
        let payload: Value = serde_json::from_str(row.try_get("payload")?).map_err(corrupt)?;
        let reservation: ReservationReference =
            serde_json::from_value(payload["reservation"].clone()).map_err(corrupt)?;
        let clock = correction(&mut tx).await?;
        reservation
            .applicable_at(clock.server_time_at(now)?)
            .map_err(|_| HostBudgetError::Refused("parent dispatch window is not applicable"))?;
        if !reservation.dimensions.covers(&limits.dimensions()) {
            return Err(HostBudgetError::Refused(
                "host limits exceed metered parent dimensions",
            ));
        }
        let lifetime = deadline - now;
        let seconds = lifetime.num_seconds();
        let exceeds_time = seconds > limits.amounts[3]
            || (seconds == limits.amounts[3] && lifetime.subsec_nanos() > 0);
        if deadline <= now
            || deadline > clock.local_time_at(reservation.expires_at)?
            || exceeds_time
        {
            return Err(HostBudgetError::Refused(
                "host deadline exceeds the parent window or time limit",
            ));
        }
        let authz_ref: Option<String> = row.try_get("authz_ref")?;
        let digest: Option<String> = row.try_get("policy_digest")?;
        let decided_at: Option<String> = row.try_get("decided_at")?;
        let epoch: Option<i64> = row.try_get("revocation_epoch")?;
        if authz_ref.as_ref().is_none_or(|s| s.is_empty())
            || digest.as_ref().is_none_or(|s| s.is_empty())
            || decided_at.as_ref().is_none_or(|s| s.is_empty())
            || epoch.is_none_or(|epoch| epoch < 0)
        {
            return Err(HostBudgetError::Refused(
                "outer command lacks authorization metadata",
            ));
        }
        let binding = json!({
            "operation_id": row.try_get::<String,_>("operation_id")?,
            "command_id": row.try_get::<String,_>("command_id")?,
            "tenant_id": row.try_get::<String,_>("tenant_id")?,
            "thread_id": row.try_get::<String,_>("thread_id")?,
            "authz_ref": authz_ref, "policy_digest": digest,
            "decided_at": decided_at, "revocation_epoch": epoch,
            "reservation": reservation,
        });
        let scope_id = format!("hscope_{}", Uuid::now_v7());
        let mut query = sqlx::query(
            "INSERT INTO host_budget_scopes(scope_id,attempt_id,binding_json,calls, \
             input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,deadline,created_at) \
             VALUES(?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&scope_id)
        .bind(attempt_id)
        .bind(binding.to_string());
        for amount in limits.amounts {
            query = query.bind(amount);
        }
        query
            .bind(deadline.to_rfc3339())
            .bind(now.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(HostBudgetScope {
            scope_id,
            attempt_id: attempt_id.to_owned(),
            binding,
            limits,
            deadline,
        })
    }

    /// Inspect the original frozen record; this cannot renew its deadline.
    pub async fn host_budget_scope(
        &self,
        scope_id: &str,
    ) -> Result<HostBudgetScope, HostBudgetError> {
        let mut conn = self.pool.acquire().await?;
        read_scope(&mut conn, scope_id).await
    }

    /// Inspect reserved maxima, not measured usage. Zero means no hold was
    /// recorded for that dimension, not that provider consumption was measured.
    pub async fn host_budget_held(
        &self,
        scope_id: &str,
    ) -> Result<HostBudgetLimits, HostBudgetError> {
        let mut conn = self.pool.acquire().await?;
        read_scope(&mut conn, scope_id).await?;
        held(&mut conn, scope_id).await
    }

    /// Atomically hold one next call's maximum. The original row is retained
    /// after restart/unknown/failure/cancellation. No release or retry is inferred.
    /// A trusted producer must separately obtain real issuer/dispatch admission.
    pub async fn reserve_host_call(
        &self,
        scope_id: &str,
        maximum: HostBudgetLimits,
        now: DateTime<Utc>,
    ) -> Result<HostCallHold, HostBudgetError> {
        if maximum.amounts[0] != 1 {
            return Err(HostBudgetError::Refused(
                "one host hold must cover exactly one call",
            ));
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let scope = open_scope(&mut tx, scope_id, now).await?;
        let used = facts::charged(&mut tx, scope_id).await?;
        for index in 0..6 {
            if scope.limits.amounts[index]
                .checked_sub(used.amounts[index])
                .is_none_or(|remaining| maximum.amounts[index] > remaining)
            {
                return Err(HostBudgetError::Refused("aggregate host limit exhausted"));
            }
        }
        let call_id = format!("hcall_{}", Uuid::now_v7());
        let mut query = sqlx::query(
            "INSERT INTO host_call_holds(call_id,scope_id,calls,input_tokens,output_tokens, \
             wall_clock_seconds,request_bytes,response_bytes,recorded_at,boundary_tracked) VALUES(?,?,?,?,?,?,?,?,?,1)",
        ).bind(&call_id).bind(scope_id);
        for amount in maximum.amounts {
            query = query.bind(amount);
        }
        query.bind(now.to_rfc3339()).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(HostCallHold {
            call_id,
            scope_id: scope_id.to_owned(),
            maximum,
        })
    }
}
