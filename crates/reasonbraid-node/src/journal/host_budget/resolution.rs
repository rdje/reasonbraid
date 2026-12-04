//! Atomic resolution from evidence validated by the original stopped owner.
use reasonbraid_core::UtcTimestamp;
use sqlx::Row;

use super::{
    facts, read_limits, read_scope, same_scope, HostBudgetError, HostBudgetScope, HostCallEvent,
    HostCallFact, HostCallHold, HostCallUsage, Journal,
};

impl Journal {
    /// Storage composition only. The private stopped owner authenticates origin
    /// and freezes evidence before calling; this method grants no new spending.
    pub(crate) async fn resolve_bound_host_call(
        &self,
        expected: &HostBudgetScope,
        original: &HostCallHold,
        usage: Option<&HostCallUsage>,
        never_granted: bool,
        at: UtcTimestamp,
    ) -> Result<HostCallFact, HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let actual = read_scope(&mut tx, &expected.scope_id).await?;
        if !same_scope(&actual, expected) {
            return Err(HostBudgetError::Refused(
                "resolution scope differs from original",
            ));
        }
        let row = sqlx::query("SELECT * FROM host_call_holds WHERE call_id=?")
            .bind(&original.call_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(HostBudgetError::Refused("unknown original resolution call"))?;
        if original.scope_id != expected.scope_id
            || row.try_get::<&str, _>("scope_id")? != expected.scope_id
            || read_limits(&row)? != original.maximum
            || row.try_get::<i64, _>("boundary_tracked")? != 1
        {
            return Err(HostBudgetError::Refused(
                "resolution hold differs from original",
            ));
        }
        let dispatched: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM host_call_facts WHERE call_id=? AND kind='dispatch')",
        )
        .bind(&original.call_id)
        .fetch_one(&mut *tx)
        .await?;
        let event = match (dispatched, usage, never_granted) {
            (true, Some(usage), _) => HostCallEvent::Completed {
                usage: usage.clone(),
            },
            (true, None, _) => HostCallEvent::OutcomeUnknown {
                reason: "original fixed worker stopped without protected completion".into(),
            },
            (false, None, true) => HostCallEvent::Unused {
                reason: "original fixed worker stopped before any possible grant".into(),
            },
            _ => {
                return Err(HostBudgetError::Refused(
                    "resolution lacks dispatch or original unused proof",
                ))
            }
        };
        // Choosing and appending share this write lock: a racing marker either
        // precedes Unknown or follows Unused and is refused by canonical rules.
        let fact = facts::write(&mut tx, &original.call_id, &event, at).await?;
        tx.commit().await?;
        Ok(fact)
    }
}

#[cfg(test)]
mod tests;
