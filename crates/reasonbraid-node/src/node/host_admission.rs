//! Node-bound prepared ownership, separate from actual producer permission.
use std::sync::Arc;

use chrono::{DateTime, Utc};
use reasonbraid_core::ReservationReference;

use super::{Node, NodeState};
use crate::{HostBudgetError, HostBudgetLimits, HostBudgetScope, LocalBudget};

/// A freshly prepared host scope with its original root held locally.
/// No public constructor, clone or serialization can fabricate another owner.
/// This is not a provider permit: exact producer/per-call admission and cleanup
/// remain required. Dropping this owner retains its conservative local charge.
#[must_use = "retain prepared host ownership until its lifecycle is resolved"]
pub struct PreparedHostTurn {
    node: Node,
    scope: HostBudgetScope,
    parent: ReservationReference,
    // Retain this exact ledger for the future trusted dispatch/cleanup owner.
    _local: Arc<LocalBudget>,
}

impl std::fmt::Debug for PreparedHostTurn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedHostTurn { private bound ownership }")
    }
}

impl PreparedHostTurn {
    /// The originating node; read-only identity, not a permission selector.
    pub fn node_id(&self) -> &str {
        self.node.node_id()
    }
    /// The original scope snapshot; a cloned/edited copy confers no authority.
    pub fn scope(&self) -> &HostBudgetScope {
        &self.scope
    }
    /// Original parent held locally, distinct from the smaller host envelope.
    pub fn parent(&self) -> &ReservationReference {
        &self.parent
    }
}

impl Node {
    /// Prepare one original host scope after current cached admission and both
    /// finite parent/local checks. This starts no producer or dispatch boundary.
    /// The existing prepared attempt supplies its physical command and parent;
    /// caller-selected reservation/usage data is never accepted here.
    /// The decision is as-of preparation; the actual producer boundary must
    /// independently recheck freshness, exact origin, cancellation and custody.
    pub async fn prepare_host_turn(
        &self,
        attempt_id: &str,
        limits: HostBudgetLimits,
        deadline: DateTime<Utc>,
        local: Arc<LocalBudget>,
    ) -> Result<PreparedHostTurn, HostBudgetError> {
        let state = self.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(HostBudgetError::Refused("host node is not schedulable"));
        }
        let (scope, parent) = self
            .journal
            .prepare_admitted_host_scope(attempt_id, limits, deadline, &local)
            .await?;
        Ok(PreparedHostTurn {
            node: self.clone(),
            scope,
            parent,
            _local: local,
        })
    }
}
