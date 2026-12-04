//! Trusted-host facts and logical compensation; original holds are never edited.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqliteRow, Row, SqliteConnection};

use super::{
    corrupt, open_scope, read_limits, read_scope, HostBudgetError, HostBudgetLimits, Journal,
};

/// Independent measured dimensions from the trusted host's exact call receipt.
/// None remains unknown and keeps that dimension's original maximum charged.
/// This data type does not authenticate a provider receipt or a guest assertion.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostCallUsage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub wall_clock_seconds: Option<u64>,
    pub request_bytes: Option<u64>,
    pub response_bytes: Option<u64>,
}

/// Host-owned lifecycle facts. The actual producer must persist Dispatch before
/// starting its irreversible boundary. No variant grants dispatch permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum HostCallEvent {
    Dispatch,
    OutcomeUnknown {
        reason: String,
    },
    Completed {
        usage: HostCallUsage,
    },
    FailedKnown {
        usage: HostCallUsage,
        reason: String,
    },
    Unused {
        reason: String,
    },
}

impl HostCallEvent {
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Self::Dispatch => "dispatch",
            Self::OutcomeUnknown { .. } => "outcome_unknown",
            Self::Completed { .. } => "completed",
            Self::FailedKnown { .. } => "failed_known",
            Self::Unused { .. } => "unused",
        }
    }

    fn validate(&self) -> Result<(), HostBudgetError> {
        let reason = match self {
            Self::OutcomeUnknown { reason }
            | Self::FailedKnown { reason, .. }
            | Self::Unused { reason } => Some(reason),
            _ => None,
        };
        if reason.is_some_and(|r| r.trim().is_empty() || r.len() > 16_384) {
            return Err(HostBudgetError::Refused(
                "a bounded nonempty host reason is required",
            ));
        }
        Ok(())
    }

    fn charge(&self, held: HostBudgetLimits) -> [Option<i64>; 6] {
        match self {
            Self::Unused { .. } => [Some(0); 6],
            Self::Dispatch | Self::OutcomeUnknown { .. } => held.amounts.map(Some),
            Self::Completed { usage } | Self::FailedKnown { usage, .. } => {
                let mut charge = held.amounts.map(Some);
                for (index, measured) in [
                    usage.input_tokens,
                    usage.output_tokens,
                    usage.wall_clock_seconds,
                    usage.request_bytes,
                    usage.response_bytes,
                ]
                .into_iter()
                .enumerate()
                {
                    if let Some(measured) = measured {
                        charge[index + 1] = i64::try_from(measured).ok();
                    }
                }
                charge
            }
        }
    }
}

/// Immutable saved fact; an exact receipt replay keeps its sequence and time.
/// Dispatch replay refuses and cannot authorize a second producer start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCallFact {
    pub sequence: i64,
    pub event: HostCallEvent,
    pub recorded_at: DateTime<Utc>,
}

pub(super) fn fact(row: &SqliteRow) -> Result<HostCallFact, HostBudgetError> {
    Ok(HostCallFact {
        sequence: row.try_get("seq")?,
        event: serde_json::from_str(row.try_get("event_json")?).map_err(corrupt)?,
        recorded_at: DateTime::parse_from_rfc3339(row.try_get("recorded_at")?)
            .map_err(corrupt)?
            .with_timezone(&Utc),
    })
}

pub(super) async fn charged(
    conn: &mut SqliteConnection,
    scope_id: &str,
) -> Result<HostBudgetLimits, HostBudgetError> {
    // One SQLite snapshot, including the uncountable marker: an intervening
    // receipt cannot be mistaken for its smaller original maximum.
    let row = sqlx::query(
        "SELECT COALESCE(MAX(f.uncountable),0) AS uncountable, \
         COALESCE(SUM(COALESCE(f.calls,h.calls)),0) AS calls, \
         COALESCE(SUM(COALESCE(f.input_tokens,h.input_tokens)),0) AS input_tokens, \
         COALESCE(SUM(COALESCE(f.output_tokens,h.output_tokens)),0) AS output_tokens, \
         COALESCE(SUM(COALESCE(f.wall_clock_seconds,h.wall_clock_seconds)),0) AS wall_clock_seconds, \
         COALESCE(SUM(COALESCE(f.request_bytes,h.request_bytes)),0) AS request_bytes, \
         COALESCE(SUM(COALESCE(f.response_bytes,h.response_bytes)),0) AS response_bytes \
         FROM host_call_holds h LEFT JOIN host_call_facts f ON f.call_id=h.call_id \
         AND f.seq=(SELECT MAX(seq) FROM host_call_facts WHERE call_id=h.call_id) \
         WHERE h.scope_id=?",
    ).bind(scope_id).fetch_one(&mut *conn).await?;
    if row.try_get::<i64, _>("uncountable")? != 0 {
        return Err(HostBudgetError::Refused(
            "host usage exceeds exact accounting range",
        ));
    }
    read_limits(&row)
}

impl Journal {
    /// Current conservative charges, including outstanding maxima and known
    /// usage in full. Overrun is not clamped; an uncountable total returns an
    /// error and prevents new holds/dispatch while the original facts remain.
    pub async fn host_budget_charged(
        &self,
        scope_id: &str,
    ) -> Result<HostBudgetLimits, HostBudgetError> {
        let mut conn = self.pool.acquire().await?;
        read_scope(&mut conn, scope_id).await?;
        charged(&mut conn, scope_id).await
    }

    /// Read the append-only history. Unknown call ids refuse rather than imply
    /// the absence of a dispatch boundary for a call that never belonged here.
    pub async fn host_call_facts(
        &self,
        call_id: &str,
    ) -> Result<Vec<HostCallFact>, HostBudgetError> {
        let mut tx = self.pool.begin().await?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM host_call_holds WHERE call_id=?)")
                .bind(call_id)
                .fetch_one(&mut *tx)
                .await?;
        if !exists {
            return Err(HostBudgetError::Refused("unknown host call"));
        }
        let rows = sqlx::query(
            "SELECT seq,event_json,recorded_at FROM host_call_facts WHERE call_id=? ORDER BY seq",
        )
        .bind(call_id)
        .fetch_all(&mut *tx)
        .await?;
        let facts = rows.iter().map(fact).collect::<Result<Vec<_>, _>>()?;
        tx.commit().await?;
        Ok(facts)
    }

    /// Append a fact supplied by the trusted issuer/producer, never directly
    /// from guest dictionaries. Dispatch must commit before the real child
    /// boundary; only a hold with no Dispatch may be proven Unused. This storage
    /// transition does not authenticate origin or replace either budget gate.
    pub async fn record_host_call_event(
        &self,
        call_id: &str,
        event: &HostCallEvent,
        now: DateTime<Utc>,
    ) -> Result<HostCallFact, HostBudgetError> {
        event.validate()?;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let recorded = write(&mut tx, call_id, event, now).await?;
        tx.commit().await?;
        Ok(recorded)
    }
}

/// Canonical lifecycle/data append; caller retains transaction ownership.
/// New-spend origin/admission is checked separately by the bound node facade.
pub(super) async fn write(
    conn: &mut SqliteConnection,
    call_id: &str,
    event: &HostCallEvent,
    now: DateTime<Utc>,
) -> Result<HostCallFact, HostBudgetError> {
    event.validate()?;
    let hold = sqlx::query("SELECT * FROM host_call_holds WHERE call_id=?")
        .bind(call_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(HostBudgetError::Refused("unknown host call"))?;
    if hold.try_get::<i64, _>("boundary_tracked")? != 1 {
        return Err(HostBudgetError::Refused(
            "legacy host hold requires independent reconciliation",
        ));
    }
    if let Some(row) = sqlx::query(
        "SELECT seq,event_json,recorded_at FROM host_call_facts WHERE call_id=? AND kind=?",
    )
    .bind(call_id)
    .bind(event.kind())
    .fetch_optional(&mut *conn)
    .await?
    {
        if matches!(event, HostCallEvent::Dispatch) {
            return Err(HostBudgetError::Refused(
                "host dispatch is already recorded; no retry is authorized",
            ));
        }
        let original = fact(&row)?;
        if original.event != *event {
            return Err(HostBudgetError::Refused(
                "host fact conflicts with its original",
            ));
        }
        return Ok(original);
    }
    let latest: Option<(i64, String)> = sqlx::query_as(
        "SELECT seq,kind FROM host_call_facts WHERE call_id=? ORDER BY seq DESC LIMIT 1",
    )
    .bind(call_id)
    .fetch_optional(&mut *conn)
    .await?;
    let allowed = match latest.as_ref().map(|(_, kind)| kind.as_str()) {
        None => matches!(
            event,
            HostCallEvent::Dispatch | HostCallEvent::Unused { .. }
        ),
        Some("dispatch") => matches!(
            event,
            HostCallEvent::OutcomeUnknown { .. }
                | HostCallEvent::Completed { .. }
                | HostCallEvent::FailedKnown { .. }
        ),
        Some("outcome_unknown") => matches!(
            event,
            HostCallEvent::Completed { .. } | HostCallEvent::FailedKnown { .. }
        ),
        _ => false,
    };
    if !allowed {
        return Err(HostBudgetError::Refused(
            "host call lifecycle refuses this fact",
        ));
    }
    if matches!(event, HostCallEvent::Dispatch) {
        let scope_id: &str = hold.try_get("scope_id")?;
        let scope = open_scope(&mut *conn, scope_id, now.into()).await?;
        let charge = charged(&mut *conn, scope_id).await?;
        if (0..6).any(|index| charge.amounts[index] > scope.limits.amounts[index]) {
            return Err(HostBudgetError::Refused(
                "host overrun prevents further dispatch",
            ));
        }
    }
    let sequence = latest
        .map_or(Some(0), |(seq, _)| seq.checked_add(1))
        .ok_or_else(|| corrupt("host fact sequence overflow"))?;
    let charge = event.charge(read_limits(&hold)?);
    let mut query = sqlx::query(
        "INSERT INTO host_call_facts(call_id,seq,kind,event_json,calls,input_tokens,output_tokens, \
         wall_clock_seconds,request_bytes,response_bytes,uncountable,recorded_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
    ).bind(call_id).bind(sequence).bind(event.kind()).bind(serde_json::to_string(event).map_err(corrupt)?);
    for amount in charge {
        query = query.bind(amount);
    }
    query
        .bind(i64::from(charge.iter().any(Option::is_none)))
        .bind(now.to_rfc3339())
        .execute(&mut *conn)
        .await?;
    Ok(HostCallFact {
        sequence,
        event: event.clone(),
        recorded_at: now,
    })
}
