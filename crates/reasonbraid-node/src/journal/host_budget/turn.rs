//! Original-parent accounting data; no terminal write or settlement authority.
use reasonbraid_core::{BudgetDimensions, ReservationReference, WorkUsageV8};
use serde_json::Value;
use sqlx::SqliteConnection;

use super::{
    closure, corrupt, measured, read_scope, HostBudgetClosure, HostBudgetError, HostBudgetScope,
    Journal,
};

/// A consistent closed-scope accounting view for a supplied whole-turn duration.
/// Measurements remain independent from conservative parent charge. Late facts
/// may refine a later read; this is not a persisted final report, cleanup proof,
/// authenticated receipt, dispatch permit or permission to settle a ledger.
#[derive(Debug, Clone)]
pub struct HostTurnAccounting {
    scope: HostBudgetScope,
    command_id: String,
    parent: ReservationReference,
    closure: HostBudgetClosure,
    measured: BudgetDimensions,
    charge: BudgetDimensions,
}

impl HostTurnAccounting {
    pub fn scope(&self) -> &HostBudgetScope {
        &self.scope
    }

    pub fn command_id(&self) -> &str {
        &self.command_id
    }

    pub fn parent(&self) -> &ReservationReference {
        &self.parent
    }

    pub fn closure(&self) -> &HostBudgetClosure {
        &self.closure
    }

    /// Observed dimensions, never substituted with held maxima.
    pub fn measured(&self) -> BudgetDimensions {
        self.measured
    }

    /// Candidate parent charge: missing dimensions use the original parent's
    /// hold, not smaller inner-call maxima. Known overruns remain unclamped.
    /// This data accessor does not mutate or authorize either ledger.
    pub fn charge(&self) -> BudgetDimensions {
        self.charge
    }

    /// Counted report data only, without held estimates or permission to publish.
    pub fn report_usage(&self) -> WorkUsageV8 {
        WorkUsageV8 {
            calls: self.measured.calls.map(Value::from),
            input_tokens: self.measured.input_tokens.map(Value::from),
            output_tokens: self.measured.output_tokens.map(Value::from),
            wall_clock_seconds: self.measured.wall_clock_seconds.map(Value::from),
        }
    }
}

impl Journal {
    /// Read closure, original physical binding/parent and latest measurements in
    /// one SQLite snapshot. The duration is a separate caller-observed whole-turn
    /// value, not an inner-call sum. No current-window check can strand accounting
    /// after expiry; admission and actual producer custody remain separate gates.
    pub async fn host_turn_accounting(
        &self,
        scope_id: &str,
        whole_turn_seconds: u64,
    ) -> Result<HostTurnAccounting, HostBudgetError> {
        let mut tx = self.pool.begin().await?;
        let accounting = read(&mut tx, scope_id, whole_turn_seconds).await?;
        tx.commit().await?;
        Ok(accounting)
    }
}

pub(super) async fn read(
    conn: &mut SqliteConnection,
    scope_id: &str,
    whole_turn_seconds: u64,
) -> Result<HostTurnAccounting, HostBudgetError> {
    let scope = read_scope(&mut *conn, scope_id).await?;
    let closure =
        closure::read_closure(&mut *conn, scope_id)
            .await?
            .ok_or(HostBudgetError::Refused(
                "host scope must be closed before turn accounting",
            ))?;
    let parent: ReservationReference =
        serde_json::from_value(scope.binding["reservation"].clone()).map_err(corrupt)?;
    if !parent.dimensions.covers(&scope.limits.dimensions()) {
        return Err(corrupt("original parent does not cover the frozen host limits").into());
    }
    let command_id = scope.binding["command_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| corrupt("host binding has no physical command"))?
        .to_owned();
    let measured = measured::totals(&mut *conn, scope_id)
        .await?
        .turn_dimensions(whole_turn_seconds);
    let charge = measured.unknown_charged_at(&parent.dimensions);
    Ok(HostTurnAccounting {
        scope,
        command_id,
        parent,
        closure,
        measured,
        charge,
    })
}
