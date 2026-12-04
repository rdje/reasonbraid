//! Original prepared root and its exact bounded admitted task input.
use super::{NodeState, PreparedHostTurn};
use crate::{GuestTaskRun, HostBudgetError, HostBudgetScope};
use reasonbraid_adapter::RunRequest;
use reasonbraid_core::{UtcTimestamp, WorkItem};
use std::io;

/// Retains the original prepared root outside cancelable journal inspection.
/// No Clone/serde or scope/receipt constructor can create this owner. Inspection
/// is read-only and grants no later start, child, provider or settlement permit.
#[must_use = "retain original task/root custody until explicit handoff"]
pub struct PreparedGuestTask {
    prepared: PreparedHostTurn,
    run: GuestTaskRun,
}
impl std::fmt::Debug for PreparedGuestTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedGuestTask { private original task/root custody }")
    }
}
#[derive(Debug)]
pub struct GuestTaskPrepareError {
    error: io::Error,
    prepared: Box<PreparedHostTurn>,
}
impl GuestTaskPrepareError {
    pub fn into_parts(self) -> (io::Error, PreparedHostTurn) {
        (self.error, *self.prepared)
    }
}
impl std::fmt::Display for GuestTaskPrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "original task preparation refused: {}", self.error)
    }
}
impl std::error::Error for GuestTaskPrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}
impl PreparedGuestTask {
    pub(crate) fn new(
        prepared: PreparedHostTurn,
        request: &RunRequest,
        operation_id: &str,
    ) -> Result<Self, GuestTaskPrepareError> {
        let result = (|| {
            let run = GuestTaskRun::try_from(request)?;
            let refuse = || {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "task intent differs from original admitted work",
                )
            };
            let raw = prepared.command_payload.as_deref().ok_or_else(refuse)?;
            let original: WorkItem = serde_json::from_str(raw).map_err(|_| refuse())?;
            if run.deadline() != UtcTimestamp::from(prepared.scope.deadline)
                || prepared.scope.binding["operation_id"].as_str() != Some(operation_id)
                || !run.matches_work_data(&original)
            {
                return Err(refuse());
            }
            Ok(run)
        })();
        match result {
            Ok(run) => Ok(Self { prepared, run }),
            Err(error) => Err(GuestTaskPrepareError {
                error,
                prepared: Box::new(prepared),
            }),
        }
    }
    pub fn run(&self) -> &GuestTaskRun {
        &self.run
    }
    pub fn scope(&self) -> &HostBudgetScope {
        self.prepared.scope()
    }
    pub fn prepared_turn(&self) -> &PreparedHostTurn {
        &self.prepared
    }
    /// Recheck exact current payload and original fresh scope/admission. The
    /// borrowed future can be canceled without moving this owner. Repeating
    /// inspection starts no work; success is never a reusable spending permit.
    pub async fn check_original(&self) -> Result<(), HostBudgetError> {
        let state = self.prepared.node.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(HostBudgetError::Refused(
                "host task node is not schedulable",
            ));
        }
        self.prepared
            .node
            .journal
            .check_prepared_guest_task(
                &self.prepared.scope,
                self.prepared
                    .command_payload
                    .as_deref()
                    .expect("original task payload retained"),
            )
            .await
    }
    /// Return the same original preparation and data, without a start or refund.
    pub fn into_parts(self) -> (PreparedHostTurn, GuestTaskRun) {
        (self.prepared, self.run)
    }
}
