//! Durable admission closure, separate from measurements and producer custody.
use chrono::{DateTime, Utc};
use sqlx::SqliteConnection;

use super::{corrupt, HostBudgetError, Journal};

/// A saved stop gate, not proof that an already-dispatched producer has stopped.
/// Editing this value cannot reopen its scope or confer reporting authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostBudgetClosure {
    pub scope_id: String,
    pub closed_at: DateTime<Utc>,
}

async fn require_scope(conn: &mut SqliteConnection, scope_id: &str) -> Result<(), HostBudgetError> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM host_budget_scopes WHERE scope_id=?)")
            .bind(scope_id)
            .fetch_one(&mut *conn)
            .await?;
    if !exists {
        return Err(HostBudgetError::Refused("unknown host scope"));
    }
    Ok(())
}

pub(super) async fn read_closure(
    conn: &mut SqliteConnection,
    scope_id: &str,
) -> Result<Option<HostBudgetClosure>, HostBudgetError> {
    let closed_at: Option<String> =
        sqlx::query_scalar("SELECT closed_at FROM host_budget_closures WHERE scope_id=?")
            .bind(scope_id)
            .fetch_optional(&mut *conn)
            .await?;
    closed_at
        .map(|value| {
            Ok(HostBudgetClosure {
                scope_id: scope_id.to_owned(),
                closed_at: DateTime::parse_from_rfc3339(&value)
                    .map_err(corrupt)?
                    .with_timezone(&Utc),
            })
        })
        .transpose()
}

impl Journal {
    /// Atomically stop new holds and dispatch markers, serialized against both.
    /// Repeated closure preserves the original time. No deadline/status or usage
    /// inspection can prevent this stop gate from being persisted. Already-held
    /// maxima remain charged until separate proof; late facts remain appendable.
    /// The caller must separately stop/collect actual producers before reporting.
    pub async fn close_host_budget_scope(
        &self,
        scope_id: &str,
        now: DateTime<Utc>,
    ) -> Result<HostBudgetClosure, HostBudgetError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        require_scope(&mut tx, scope_id).await?;
        let closure = if let Some(original) = read_closure(&mut tx, scope_id).await? {
            original
        } else {
            sqlx::query("INSERT INTO host_budget_closures(scope_id,closed_at) VALUES(?,?)")
                .bind(scope_id)
                .bind(now.to_rfc3339())
                .execute(&mut *tx)
                .await?;
            HostBudgetClosure {
                scope_id: scope_id.to_owned(),
                closed_at: now,
            }
        };
        tx.commit().await?;
        Ok(closure)
    }

    /// Inspect the saved stop gate. None means no recorded closure; other
    /// admission checks still apply, and no unused work is inferred.
    pub async fn host_budget_closure(
        &self,
        scope_id: &str,
    ) -> Result<Option<HostBudgetClosure>, HostBudgetError> {
        let mut tx = self.pool.begin().await?;
        require_scope(&mut tx, scope_id).await?;
        let closure = read_closure(&mut tx, scope_id).await?;
        tx.commit().await?;
        Ok(closure)
    }
}
