//! Explicit counted terminal storage; never a producer or settlement permit.
use chrono::{DateTime, Utc};
use reasonbraid_core::{
    BudgetDimensions, ProviderAttemptTransition, ReservationReference, WorkFailureV8, WorkReportV8,
    WorkResultV8, WorkUsageV8,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Row, SqliteConnection};

use crate::journal::{transition, ResultEvent};
use crate::report_text::{storable_content, storable_failure_reason};
use crate::supervisor::MAX_OUTPUT_BYTES;

use super::{corrupt, facts, read_scope, turn, HostBudgetError, HostBudgetScope, Journal};

const REPORT_VERSION: u32 = 8;

/// The trusted caller's observed host outcome. No physical command, attempt,
/// reservation or usage selector is accepted here. Text remains untrusted data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum HostTurnOutcome {
    Completed { content: String },
    FailedKnown { reason: String },
}

/// The immutable first host terminal receipt recovered from the journal.
/// This is not admission, cleanup proof or a local-settlement authorization.
#[derive(Debug, Clone)]
pub struct HostTurnFinalization {
    scope_id: String,
    attempt_id: String,
    event: ResultEvent,
    parent: ReservationReference,
    measured: BudgetDimensions,
    charge: BudgetDimensions,
    outcome: HostTurnOutcome,
    whole_turn_seconds: u64,
    recorded_at: DateTime<Utc>,
    already_known: bool,
}

impl HostTurnFinalization {
    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub fn attempt_id(&self) -> &str {
        &self.attempt_id
    }
    pub fn event(&self) -> &ResultEvent {
        &self.event
    }
    pub fn parent(&self) -> &ReservationReference {
        &self.parent
    }
    pub fn measured(&self) -> BudgetDimensions {
        self.measured
    }
    pub fn charge(&self) -> BudgetDimensions {
        self.charge
    }
    pub fn outcome(&self) -> &HostTurnOutcome {
        &self.outcome
    }
    pub fn whole_turn_seconds(&self) -> u64 {
        self.whole_turn_seconds
    }
    pub fn recorded_at(&self) -> DateTime<Utc> {
        self.recorded_at
    }
    /// Whether this call read an existing receipt. This fact is not a permit
    /// to release a hold; the runtime separately owns local settlement once.
    pub fn already_known(&self) -> bool {
        self.already_known
    }
}

fn charge(
    parent: &ReservationReference,
    measured: BudgetDimensions,
) -> Result<BudgetDimensions, HostBudgetError> {
    let charged = measured.unknown_charged_at(&parent.dimensions);
    for dimensions in [parent.dimensions, charged] {
        for amount in [
            dimensions.calls,
            dimensions.input_tokens,
            dimensions.output_tokens,
            dimensions.wall_clock_seconds,
        ] {
            if amount.is_none_or(|amount| i64::try_from(amount).is_err()) {
                return Err(HostBudgetError::Refused(
                    "host terminal accounting exceeds signed exact range",
                ));
            }
        }
    }
    Ok(charged)
}

fn payload(
    scope: &HostBudgetScope,
    measured: BudgetDimensions,
    outcome: &HostTurnOutcome,
) -> Result<Value, HostBudgetError> {
    let command_id = scope.binding["command_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| corrupt("host binding has no physical command"))?
        .to_owned();
    let usage = WorkUsageV8 {
        calls: measured.calls.map(Value::from),
        input_tokens: measured.input_tokens.map(Value::from),
        output_tokens: measured.output_tokens.map(Value::from),
        wall_clock_seconds: measured.wall_clock_seconds.map(Value::from),
    };
    let report = match outcome {
        HostTurnOutcome::Completed { content } => {
            if content.len() > MAX_OUTPUT_BYTES {
                return Err(HostBudgetError::Refused(
                    "host result exceeds the output byte bound",
                ));
            }
            let (content, positions) = storable_content(std::slice::from_ref(content));
            WorkReportV8::WorkResult(Box::new(WorkResultV8 {
                command_id,
                content,
                usage: Some(usage),
                attempt_id: Some(scope.attempt_id.clone()),
                nul_positions: (!positions.is_empty()).then(|| json!(positions)),
            }))
        }
        HostTurnOutcome::FailedKnown { reason } => {
            if reason.is_empty() {
                return Err(HostBudgetError::Refused("host failure requires a reason"));
            }
            WorkReportV8::WorkFailed(WorkFailureV8 {
                command_id,
                attempt_id: scope.attempt_id.clone(),
                reason: storable_failure_reason(reason),
                usage: Some(usage),
            })
        }
    };
    serde_json::to_value(report).map_err(|error| corrupt(error).into())
}

async fn recorded(
    conn: &mut SqliteConnection,
    scope_id: &str,
) -> Result<Option<HostTurnFinalization>, HostBudgetError> {
    let row = sqlx::query(
        "SELECT f.event_id,f.whole_turn_seconds,f.outcome_json,f.recorded_at, \
         e.operation_id,e.payload,e.channel_version FROM host_turn_finalizations f \
         JOIN outgoing_events e ON e.event_id=f.event_id WHERE f.scope_id=?",
    )
    .bind(scope_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else { return Ok(None) };
    let scope = read_scope(conn, scope_id).await?;
    let parent: ReservationReference =
        serde_json::from_value(scope.binding["reservation"].clone()).map_err(corrupt)?;
    let outcome: HostTurnOutcome =
        serde_json::from_str(row.try_get("outcome_json")?).map_err(corrupt)?;
    let seconds = u64::try_from(row.try_get::<i64, _>("whole_turn_seconds")?).map_err(corrupt)?;
    let body: Value = serde_json::from_str(row.try_get("payload")?).map_err(corrupt)?;
    let report: WorkReportV8 = serde_json::from_value(body.clone()).map_err(corrupt)?;
    let command = scope.binding["command_id"]
        .as_str()
        .ok_or_else(|| corrupt("host binding has no physical command"))?;
    let usage = match (&outcome, report) {
        (HostTurnOutcome::Completed { .. }, WorkReportV8::WorkResult(result))
            if result.command_id == command
                && result.attempt_id.as_deref() == Some(scope.attempt_id.as_str()) =>
        {
            result.usage
        }
        (HostTurnOutcome::FailedKnown { .. }, WorkReportV8::WorkFailed(result))
            if result.command_id == command && result.attempt_id == scope.attempt_id =>
        {
            result.usage
        }
        _ => {
            return Err(
                corrupt("stored host report differs from its original physical outcome").into(),
            )
        }
    }
    .ok_or_else(|| corrupt("stored host report has no usage"))?;
    let measured = usage.dimensions();
    let operation: String = row.try_get("operation_id")?;
    if row.try_get::<Option<i64>, _>("channel_version")? != Some(i64::from(REPORT_VERSION))
        || scope.binding["operation_id"].as_str() != Some(operation.as_str())
        || measured.calls.is_none()
        || seconds == 0
        || measured.wall_clock_seconds != Some(seconds)
        || !parent.dimensions.covers(&scope.limits.dimensions())
    {
        return Err(corrupt(
            "stored host finalization disagrees with its original binding or outcome",
        )
        .into());
    }
    let charged = charge(&parent, measured)?;
    Ok(Some(HostTurnFinalization {
        scope_id: scope_id.to_owned(),
        attempt_id: scope.attempt_id,
        event: ResultEvent {
            event_id: row.try_get("event_id")?,
            payload: body,
        },
        parent,
        measured,
        charge: charged,
        outcome,
        whole_turn_seconds: seconds,
        recorded_at: DateTime::parse_from_rfc3339(row.try_get("recorded_at")?)
            .map_err(corrupt)?
            .with_timezone(&Utc),
        already_known: true,
    }))
}

impl Journal {
    /// Recover the frozen first receipt; never recompute it from later facts.
    pub async fn host_turn_finalization(
        &self,
        scope_id: &str,
    ) -> Result<Option<HostTurnFinalization>, HostBudgetError> {
        let mut tx = self.pool.begin().await?;
        read_scope(&mut tx, scope_id).await?;
        let receipt = recorded(&mut tx, scope_id).await?;
        tx.commit().await?;
        Ok(receipt)
    }

    /// Atomically freeze a counted8 terminal receipt with state/history/event.
    /// Requires closed admission and known call lifecycles; missing terminal
    /// token measurements remain unknown. Unresolved calls refuse without writes
    /// or released holds; caller/recovery must preserve honest outer uncertainty.
    /// Exact replay returns the first receipt; changed id/outcome/duration refuses.
    /// Actual cleanup, fresh issuer admission and local settlement are separate.
    /// This explicit storage API queues version8 for a compatible publisher.
    /// The ordinary worker does not opt into host execution through this API.
    pub async fn record_host_terminal_v8(
        &self,
        scope_id: &str,
        event_id: &str,
        whole_turn_seconds: u64,
        outcome: &HostTurnOutcome,
        at: DateTime<Utc>,
    ) -> Result<HostTurnFinalization, HostBudgetError> {
        self.record_terminal(scope_id, event_id, whole_turn_seconds, outcome, at, None)
            .await
    }

    pub(crate) async fn record_bound_host_terminal_v8(
        &self,
        expected: &HostBudgetScope,
        original_task: Option<&str>,
        event_id: &str,
        whole_turn_seconds: u64,
        outcome: &HostTurnOutcome,
        at: DateTime<Utc>,
    ) -> Result<HostTurnFinalization, HostBudgetError> {
        self.record_terminal(
            &expected.scope_id,
            event_id,
            whole_turn_seconds,
            outcome,
            at,
            Some((expected, original_task)),
        )
        .await
    }

    async fn record_terminal(
        &self,
        scope_id: &str,
        event_id: &str,
        whole_turn_seconds: u64,
        outcome: &HostTurnOutcome,
        at: DateTime<Utc>,
        expected: Option<(&HostBudgetScope, Option<&str>)>,
    ) -> Result<HostTurnFinalization, HostBudgetError> {
        if event_id.is_empty() || whole_turn_seconds == 0 {
            return Err(HostBudgetError::Refused(
                "host terminal event needs an id and positive exact elapsed seconds",
            ));
        }
        let exact_seconds = i64::try_from(whole_turn_seconds).map_err(|_| {
            HostBudgetError::Refused(
                "host terminal event needs an id and positive exact elapsed seconds",
            )
        })?;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let actual = read_scope(&mut tx, scope_id).await?;
        if expected.is_some_and(|(expected, _)| !super::same_scope(&actual, expected)) {
            return Err(HostBudgetError::Refused(
                "terminal scope differs from original",
            ));
        }
        if let Some(first) = recorded(&mut tx, scope_id).await? {
            if first.event.event_id != event_id
                || first.whole_turn_seconds != whole_turn_seconds
                || first.outcome != *outcome
            {
                return Err(HostBudgetError::Refused(
                    "host terminal replay conflicts with the first receipt",
                ));
            }
            tx.commit().await?;
            return Ok(first);
        }
        // Only a new terminal write associates an answer with current work.
        // The original bound owner supplies captured task bytes; inspect them
        // after acquiring this transaction, never before a writer-lock await.
        // Exact replay above retains the already-durable first association.
        if let Some((expected, Some(original))) = expected {
            super::start::check_task_payload(&mut tx, expected, original).await?;
        }
        let accounting = turn::read(&mut tx, scope_id, whole_turn_seconds).await?;
        if accounting.measured().calls.is_none() {
            return Err(HostBudgetError::Refused(
                "host calls remain unresolved; retain holds and reconcile",
            ));
        }
        facts::charged(&mut tx, scope_id).await?;
        charge(accounting.parent(), accounting.measured())?;
        let event = ResultEvent {
            event_id: event_id.to_owned(),
            payload: payload(accounting.scope(), accounting.measured(), outcome)?,
        };
        let transition = match outcome {
            HostTurnOutcome::Completed { .. } => ProviderAttemptTransition::Complete,
            HostTurnOutcome::FailedKnown { .. } => ProviderAttemptTransition::FailKnown,
        };
        let evidence =
            json!({"host_scope_id":scope_id,"outcome":outcome,"usage":accounting.measured()});
        transition::write(
            &mut tx,
            transition::Change {
                attempt_id: &accounting.scope().attempt_id,
                transition,
                provider_request_id: None,
                evidence: Some(&evidence),
                event: Some((&event, REPORT_VERSION)),
                at: at.into(),
            },
        )
        .await?;
        sqlx::query("INSERT INTO host_turn_finalizations(scope_id,event_id,whole_turn_seconds,outcome_json,recorded_at) VALUES(?,?,?,?,?)")
            .bind(scope_id).bind(event_id).bind(exact_seconds)
            .bind(serde_json::to_string(outcome).map_err(corrupt)?).bind(at.to_rfc3339())
            .execute(&mut *tx).await?;
        let mut receipt = recorded(&mut tx, scope_id)
            .await?
            .ok_or_else(|| corrupt("new host finalization is missing"))?;
        tx.commit().await?;
        receipt.already_known = false;
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests;
