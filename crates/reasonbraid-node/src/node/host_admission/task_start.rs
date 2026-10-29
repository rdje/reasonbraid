//! Once-only original task start; actual task work/runtime remains separate.
use std::time::Duration;
use tokio::time::Instant;

use super::{ActiveHostTurn, NodeState, PreparedGuestTask, PreparedHostTurn};
use crate::{GuestTaskRun, HostBudgetError, HostBudgetScope};

/// Lifecycle observation, never a provider or settlement permit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestTaskPhase {
    Prepared,
    Starting,
    Active,
    StartFailed,
}

/// Original prepared/active root plus immutable task data retained across begin.
/// Cancellation leaves Starting without retry or a fabricated storage result.
#[must_use = "retain original task start custody through recovery or handoff"]
pub struct GuestTaskAttachment {
    prepared: Option<PreparedHostTurn>,
    active: Option<ActiveHostTurn>,
    run: GuestTaskRun,
    phase: GuestTaskPhase,
    started: Option<Instant>,
    start_error: Option<HostBudgetError>,
}
impl std::fmt::Debug for GuestTaskAttachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestTaskAttachment")
            .field("phase", &self.phase)
            .finish_non_exhaustive()
    }
}
impl PreparedGuestTask {
    /// Consume the same original preparation for once-only task start. This
    /// performs no I/O, creates no thread and writes no dispatch marker.
    pub fn attach(self) -> GuestTaskAttachment {
        let (prepared, run) = self.into_parts();
        GuestTaskAttachment {
            prepared: Some(prepared),
            active: None,
            run,
            phase: GuestTaskPhase::Prepared,
            started: None,
            start_error: None,
        }
    }
}
impl GuestTaskAttachment {
    pub fn phase(&self) -> GuestTaskPhase {
        self.phase
    }
    pub fn run(&self) -> &GuestTaskRun {
        &self.run
    }
    pub fn prepared_turn(&self) -> Option<&PreparedHostTurn> {
        self.prepared.as_ref()
    }
    pub fn active_turn(&self) -> Option<&ActiveHostTurn> {
        self.active.as_ref()
    }
    pub fn scope(&self) -> &HostBudgetScope {
        if let Some(prepared) = &self.prepared {
            prepared.scope()
        } else {
            self.active
                .as_ref()
                .expect("original active task retained")
                .scope()
        }
    }
    pub fn start_error(&self) -> Option<&HostBudgetError> {
        self.start_error.as_ref()
    }
    pub fn start_elapsed(&self) -> Option<Duration> {
        self.started.map(|at| at.elapsed())
    }

    /// Claim once before I/O. Original work comparison, fresh admission and
    /// outer Dispatch share one transaction; earlier inspection is no permit.
    /// An interrupted future retains the root/first clock in Starting.
    pub async fn begin(&mut self) -> GuestTaskPhase {
        if self.phase != GuestTaskPhase::Prepared {
            return self.phase;
        }
        self.phase = GuestTaskPhase::Starting;
        self.started = Some(Instant::now());
        let prepared = self
            .prepared
            .as_ref()
            .expect("original prepared task retained");
        let result = {
            let state = prepared.node.state.read().await;
            if *state != NodeState::Schedulable {
                Err(HostBudgetError::Refused(
                    "host task node is not schedulable",
                ))
            } else {
                prepared
                    .node
                    .journal
                    .start_admitted_guest_task(
                        &prepared.scope,
                        prepared
                            .command_payload
                            .as_deref()
                            .expect("original task input retained"),
                    )
                    .await
            }
        };
        match result {
            Ok(()) => {
                let mut prepared = self.prepared.take().expect("original task owner retained");
                let original_payload = prepared
                    .command_payload
                    .take()
                    .expect("original task input retained");
                let mut active =
                    prepared.into_active(self.started.expect("original start clock retained"));
                active.task_command = Some(original_payload);
                self.active = Some(active);
                self.phase = GuestTaskPhase::Active;
            }
            Err(error) => {
                self.start_error = Some(error);
                self.phase = GuestTaskPhase::StartFailed;
            }
        }
        self.phase
    }

    /// Transfer actual active custody and its original input evidence together.
    /// Refusal returns this entire owner, including unresolved start state.
    pub fn into_active(self) -> Result<ActiveGuestTask, Box<Self>> {
        if self.active.is_none() {
            return Err(Box::new(self));
        }
        let Self { active, run, .. } = self;
        Ok(ActiveGuestTask {
            turn: active.expect("original active task retained"),
            origin: TaskOrigin { run },
        })
    }
}

/// Actual original active turn and admitted task evidence; no runtime is started.
/// Neither task text nor a scope/receipt can construct this owner.
#[must_use = "retain original active task custody until work/recovery finishes"]
pub struct ActiveGuestTask {
    turn: ActiveHostTurn,
    origin: TaskOrigin,
}

// Moved only with the actual original turn. No constructor from copied data.
pub(super) struct TaskOrigin {
    run: GuestTaskRun,
}
impl TaskOrigin {
    pub(super) fn run(&self) -> &GuestTaskRun {
        &self.run
    }

    pub(super) async fn check(&self, turn: &ActiveHostTurn) -> Result<(), HostBudgetError> {
        let original = turn
            .task_command
            .as_deref()
            .ok_or(HostBudgetError::Refused(
                "original active task command required",
            ))?;
        let state = turn.node.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(HostBudgetError::Refused(
                "host task node is not schedulable",
            ));
        }
        turn.node
            .journal
            .check_active_guest_task(&turn.scope, original)
            .await
    }
}
impl std::fmt::Debug for ActiveGuestTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ActiveGuestTask { private original task/turn custody }")
    }
}
impl ActiveGuestTask {
    pub fn turn(&self) -> &ActiveHostTurn {
        &self.turn
    }
    pub fn scope(&self) -> &HostBudgetScope {
        self.turn.scope()
    }
    pub fn run(&self) -> &GuestTaskRun {
        self.origin.run()
    }
    /// Read-only fresh active observation, not a reusable producer grant.
    pub async fn check_original(&self) -> Result<(), HostBudgetError> {
        self.origin.check(&self.turn).await
    }
    /// Return the original turn for its trusted host lifecycle. This discards
    /// typed task intent, proves no assigned goal and authorizes no terminal/refund.
    /// Original command checks stay on the turn; generic guest routing refuses it.
    pub fn into_turn(self) -> ActiveHostTurn {
        self.turn
    }

    #[cfg(unix)]
    pub(super) fn into_guest_parts(self) -> (ActiveHostTurn, TaskOrigin) {
        (self.turn, self.origin)
    }

    #[cfg(unix)]
    pub(super) fn from_guest_parts(turn: ActiveHostTurn, origin: TaskOrigin) -> Self {
        Self { turn, origin }
    }
}
