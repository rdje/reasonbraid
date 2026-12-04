//! Frozen original known-terminal intent and durable-before-local settlement.
use reasonbraid_core::UtcTimestamp;

use super::ActiveHostTurn;
use crate::{HostBudgetError, HostTurnFinalization, HostTurnOutcome};

/// Original active ownership after work/cleanup ends. No clone/serde or receipt
/// constructor can create another settlement owner. Calls borrowing the active
/// turn must have ended before it can move here. Drop retains unsettled charge.
#[must_use = "finish or retain original terminal/local custody"]
pub struct FinishingHostTurn {
    active: ActiveHostTurn,
    outcome: HostTurnOutcome,
    event_id: String,
    seconds: u64,
    at: UtcTimestamp,
    receipt: Option<HostTurnFinalization>,
    settled: bool,
}
impl std::fmt::Debug for FinishingHostTurn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FinishingHostTurn { private original terminal intent }")
    }
}

/// Constructor refusal before closure/storage preserves the original active
/// owner. No charge is released and a corrected outcome renews no admission.
#[derive(Debug)]
pub struct HostTurnFinishError {
    error: HostBudgetError,
    active: Box<ActiveHostTurn>,
}
impl HostTurnFinishError {
    pub fn into_parts(self) -> (HostBudgetError, ActiveHostTurn) {
        (self.error, *self.active)
    }
}
impl std::fmt::Display for HostTurnFinishError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "host finish preparation refused: {}", self.error)
    }
}
impl std::error::Error for HostTurnFinishError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl ActiveHostTurn {
    /// Freeze the original elapsed clock and bounded observed outer outcome.
    /// No usage/duration/event-id/reservation selector is accepted. Private time
    /// includes startup/collection/cleanup up to this cut, rounded up to seconds
    /// with minimum1. Invalid input returns original active custody before I/O.
    pub fn prepare_finish(
        self,
        outcome: HostTurnOutcome,
    ) -> Result<FinishingHostTurn, HostTurnFinishError> {
        let valid = match &outcome {
            HostTurnOutcome::Completed { content } => {
                content.len() <= crate::supervisor::MAX_OUTPUT_BYTES
            }
            HostTurnOutcome::FailedKnown { reason } => {
                !reason.is_empty() && reason.len() <= crate::supervisor::MAX_OUTPUT_BYTES
            }
        };
        let elapsed = self.elapsed();
        let seconds = elapsed
            .as_secs()
            .checked_add(u64::from(elapsed.subsec_nanos() != 0))
            .map(|seconds| seconds.max(1))
            .filter(|seconds| *seconds <= i64::MAX as u64);
        match (valid, seconds) {
            (true, Some(seconds)) => Ok(FinishingHostTurn {
                active: self,
                outcome,
                event_id: format!("evt_{}", uuid::Uuid::now_v7()),
                seconds,
                at: UtcTimestamp::now(),
                receipt: None,
                settled: false,
            }),
            _ => Err(HostTurnFinishError {
                error: HostBudgetError::Refused(
                    "bounded host outcome and exact elapsed clock required",
                ),
                active: Box::new(self),
            }),
        }
    }
}
impl FinishingHostTurn {
    pub fn whole_turn_seconds(&self) -> u64 {
        self.seconds
    }
    pub fn receipt(&self) -> Option<&HostTurnFinalization> {
        self.receipt.as_ref()
    }
    pub fn locally_settled(&self) -> bool {
        self.settled
    }

    /// Persist original admission closure and canonical terminal8 before settling
    /// the same original local root once. Unresolved calls refuse and keep the
    /// hold; retry uses the same frozen id/outcome/time/clock, never more work.
    /// Task roots compare their admission-captured command inside the terminal
    /// transaction; this association check renews no spending admission.
    /// A canceled future leaves this owner available. Local mutation and setting
    /// its once flag execute in one poll after acquiring the local mutex.
    pub async fn finish(&mut self) -> Result<&HostTurnFinalization, HostBudgetError> {
        if self.receipt.is_none() {
            self.active
                .node
                .journal
                .close_bound_host_budget_scope(&self.active.scope, self.at)
                .await?;
            let receipt = self
                .active
                .node
                .journal
                .record_bound_host_terminal_v8(
                    &self.active.scope,
                    self.active.task_command.as_deref(),
                    &self.event_id,
                    self.seconds,
                    &self.outcome,
                    self.at,
                )
                .await?;
            self.receipt = Some(receipt);
        }
        if !self.settled {
            let receipt = self.receipt.as_ref().ok_or(HostBudgetError::Refused(
                "original terminal receipt missing",
            ))?;
            self.active
                ._local
                .settle(&self.active.parent.dimensions, &receipt.charge())
                .await;
            // There is no suspension between the mutation's return and this flag.
            self.settled = true;
        }
        self.receipt.as_ref().ok_or(HostBudgetError::Refused(
            "original terminal receipt missing",
        ))
    }
}
