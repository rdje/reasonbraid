//! Original unresolved custody; no guessed terminal, usage or refund.
use chrono::{DateTime, Utc};

use super::{ActiveHostTurn, FinishingHostTurn};
use crate::{HostBudgetError, HostTurnOutcome};

/// The original active owner retained through unresolved work or cleanup.
/// No clone, serialization or receipt constructor can manufacture this owner.
/// It admits no more calls. Recording or dropping it releases no local charge.
#[must_use = "retain original uncertainty until proof or authorized recovery resolves it"]
pub struct UncertainHostTurn {
    active: ActiveHostTurn,
    reason: String,
    at: DateTime<Utc>,
    recorded: bool,
}
impl std::fmt::Debug for UncertainHostTurn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UncertainHostTurn { private original custody }")
    }
}

/// Invalid uncertainty input returns the original active owner before I/O.
#[derive(Debug)]
pub struct HostTurnUncertaintyError {
    error: HostBudgetError,
    active: Box<ActiveHostTurn>,
}
impl HostTurnUncertaintyError {
    pub fn into_parts(self) -> (HostBudgetError, ActiveHostTurn) {
        (self.error, *self.active)
    }
}
impl std::fmt::Display for HostTurnUncertaintyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "host uncertainty preparation refused: {}", self.error)
    }
}
impl std::error::Error for HostTurnUncertaintyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// A refused resolution preserves the same original uncertain owner.
#[derive(Debug)]
pub struct HostTurnResolutionError {
    error: HostBudgetError,
    uncertain: Box<UncertainHostTurn>,
}
impl HostTurnResolutionError {
    pub fn into_parts(self) -> (HostBudgetError, UncertainHostTurn) {
        (self.error, *self.uncertain)
    }
}
impl std::fmt::Display for HostTurnResolutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "host resolution preparation refused: {}", self.error)
    }
}
impl std::error::Error for HostTurnResolutionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl ActiveHostTurn {
    /// Freeze bounded diagnostic data, retaining the exact active clock/root.
    /// This starts no work and claims neither final elapsed usage nor cleanup.
    pub fn prepare_uncertainty(
        self,
        reason: String,
    ) -> Result<UncertainHostTurn, HostTurnUncertaintyError> {
        if reason.is_empty() || reason.len() > crate::supervisor::MAX_OUTPUT_BYTES {
            return Err(HostTurnUncertaintyError {
                error: HostBudgetError::Refused("bounded nonempty uncertainty reason required"),
                active: Box::new(self),
            });
        }
        Ok(UncertainHostTurn {
            active: self,
            reason,
            at: Utc::now(),
            recorded: false,
        })
    }
}
impl UncertainHostTurn {
    /// Whether this owner consumed a successful durable uncertainty write/read.
    /// This is no terminal receipt, cleanup proof or settlement authorization.
    pub fn recorded(&self) -> bool {
        self.recorded
    }

    /// Persist bound admission closure before canonical outcome_unknown.
    /// No report, final duration or usage is manufactured. Failure or cancellation
    /// retains this owner and its original reason/time for an idempotent retry.
    /// Already recorded uncertainty preserves its first evidence and history.
    pub async fn record(&mut self) -> Result<(), HostBudgetError> {
        if !self.recorded {
            self.active
                .node
                .journal
                .close_bound_host_budget_scope(&self.active.scope, self.at)
                .await?;
            self.active
                .node
                .journal
                .record_bound_host_uncertainty(&self.active.scope, &self.reason, self.at)
                .await?;
            self.recorded = true;
        }
        Ok(())
    }

    /// After trusted observation proves the outer result AND cleanup has ended,
    /// consume this same recorded owner into the existing known finisher. This
    /// method authenticates no provider proof; the trusted host must supply it.
    /// The private original clock keeps running until this cut. Canonical call
    /// lifecycles must still resolve before finish can settle the original root.
    pub fn prepare_resolution(
        self,
        outcome: HostTurnOutcome,
    ) -> Result<FinishingHostTurn, HostTurnResolutionError> {
        if !self.recorded {
            return Err(HostTurnResolutionError {
                error: HostBudgetError::Refused("record original uncertainty before resolution"),
                uncertain: Box::new(self),
            });
        }
        let Self {
            active,
            reason,
            at,
            recorded,
        } = self;
        active.prepare_finish(outcome).map_err(|error| {
            let (error, active) = error.into_parts();
            HostTurnResolutionError {
                error,
                uncertain: Box::new(Self {
                    active,
                    reason,
                    at,
                    recorded,
                }),
            }
        })
    }
}
