//! Bound per-call custody; no serialized data can construct these owners.
use super::{ActiveHostTurn, NodeState};
use crate::{HostBudgetError, HostBudgetLimits, HostCallFact, HostCallHold};

/// Private actual locks, never a serialized or reusable publication permit.
pub(in crate::node::host_admission) struct HostDispatchBoundary<'call> {
    tx: sqlx::Transaction<'static, sqlx::Sqlite>,
    state: tokio::sync::RwLockReadGuard<'call, NodeState>,
}
impl HostDispatchBoundary<'_> {
    pub(in crate::node::host_admission) async fn finish(self) -> Result<(), HostBudgetError> {
        let Self { tx, state } = self;
        let result = tx.commit().await.map_err(HostBudgetError::from);
        drop(state);
        result
    }
}

/// A held maximum borrowing its exact active original turn. This grants no
/// provider permission and carries no receipt-origin claim. Drop retains holds.
#[must_use = "retain pending call custody until its lifecycle is resolved"]
pub struct PendingHostCall<'turn> {
    turn: &'turn ActiveHostTurn,
    hold: HostCallHold,
}
impl std::fmt::Debug for PendingHostCall<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PendingHostCall { private bound custody }")
    }
}

/// One committed original call marker, before actual producer launch. No clone,
/// serde or public constructor can create repeated dispatch custody. This is no
/// proof that transport ran, usage is known or a particular producer is trusted.
#[must_use = "retain dispatched call custody through actual producer cleanup"]
pub struct DispatchedHostCall<'turn> {
    turn: &'turn ActiveHostTurn,
    hold: HostCallHold,
    fact: HostCallFact,
}
impl std::fmt::Debug for DispatchedHostCall<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("DispatchedHostCall { private bound custody }")
    }
}
impl DispatchedHostCall<'_> {
    /// Original held data, not an interchangeable dispatch capability.
    pub fn hold(&self) -> &HostCallHold {
        &self.hold
    }
    /// Original marker data; it authenticates no provider receipt.
    pub fn dispatch_fact(&self) -> &HostCallFact {
        &self.fact
    }
    pub fn turn(&self) -> &ActiveHostTurn {
        self.turn
    }

    /// Fresh as-of inspection of this actual marker, original Task/admission,
    /// hold, root charge and current lifecycle. Writes no fact or charge and
    /// grants no producer permission; a later boundary must freshly recheck.
    pub async fn check_current(&self) -> Result<(), HostBudgetError> {
        self.current_boundary().await?.finish().await
    }

    pub(in crate::node::host_admission) async fn current_boundary(
        &self,
    ) -> Result<HostDispatchBoundary<'_>, HostBudgetError> {
        let state = self.turn.node.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(HostBudgetError::Refused("host node is not schedulable"));
        }
        let tx = self
            .turn
            .node
            .journal
            .bound_host_dispatch_boundary(
                &self.turn.scope,
                &self.hold,
                &self.fact,
                self.turn.task_command.as_deref(),
            )
            .await?;
        Ok(HostDispatchBoundary { tx, state })
    }
}

/// Failed/uncertain marker retains pending custody; it grants no retry. The
/// durable lifecycle is rechecked on every later marker attempt.
#[derive(Debug)]
pub struct HostCallDispatchError<'turn> {
    error: HostBudgetError,
    pending: Box<PendingHostCall<'turn>>,
}
impl<'turn> HostCallDispatchError<'turn> {
    pub fn error(&self) -> &HostBudgetError {
        &self.error
    }
    pub fn into_parts(self) -> (HostBudgetError, PendingHostCall<'turn>) {
        (self.error, *self.pending)
    }
}
impl std::fmt::Display for HostCallDispatchError<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "host call marker error: {}", self.error)
    }
}
impl std::error::Error for HostCallDispatchError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl ActiveHostTurn {
    /// Hold one bounded call maximum under fresh original admission. No new root
    /// debit, model request, child or implicit reuse of another call's id occurs.
    pub async fn reserve_call(
        &self,
        maximum: HostBudgetLimits,
    ) -> Result<PendingHostCall<'_>, HostBudgetError> {
        let state = self.node.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(HostBudgetError::Refused("host node is not schedulable"));
        }
        let hold = self
            .node
            .journal
            .reserve_bound_host_call(&self.scope, maximum, self.task_command.as_deref())
            .await?;
        Ok(PendingHostCall { turn: self, hold })
    }
}
impl<'turn> PendingHostCall<'turn> {
    pub(super) fn bound_turn(&self) -> &'turn ActiveHostTurn {
        self.turn
    }
    pub fn hold(&self) -> &HostCallHold {
        &self.hold
    }
    pub fn turn(&self) -> &ActiveHostTurn {
        self.turn
    }

    /// Commit the exact call's marker after rechecking current original binding,
    /// admission, closure/window, maxima and lifecycle. No producer runs here;
    /// exact request/lease/runtime origin must be checked at the real boundary.
    pub async fn record_dispatch(
        self,
    ) -> Result<DispatchedHostCall<'turn>, HostCallDispatchError<'turn>> {
        let result = {
            let state = self.turn.node.state.read().await;
            if *state != NodeState::Schedulable {
                Err(HostBudgetError::Refused("host node is not schedulable"))
            } else {
                self.turn
                    .node
                    .journal
                    .record_bound_host_dispatch(
                        &self.turn.scope,
                        &self.hold,
                        self.turn.task_command.as_deref(),
                    )
                    .await
            }
        };
        match result {
            Ok(fact) => Ok(DispatchedHostCall {
                turn: self.turn,
                hold: self.hold,
                fact,
            }),
            Err(error) => Err(HostCallDispatchError {
                error,
                pending: Box::new(self),
            }),
        }
    }
}
