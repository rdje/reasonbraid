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
    #[cfg(unix)]
    context: Option<super::task_context_preparation::ContextTaskEvidence>,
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
            #[cfg(unix)]
            context: None,
            phase: GuestTaskPhase::Prepared,
            started: None,
            start_error: None,
        }
    }
}
impl GuestTaskAttachment {
    /// Only an actual active context owner can enter the shared SDK path.
    /// Preserve its original clock/evidence; this creates no new Dispatch.
    #[cfg(unix)]
    pub(crate) fn from_context(task: super::ActiveGuestContextTask) -> Self {
        let ActiveGuestTask { turn, origin } = TaskOrigin::from_context(task);
        let TaskOrigin { run, context } = origin;
        let started = turn.started;
        Self {
            prepared: None,
            active: Some(turn),
            run,
            context,
            phase: GuestTaskPhase::Active,
            started: Some(started),
            start_error: None,
        }
    }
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
        let Self {
            active,
            run,
            #[cfg(unix)]
            context,
            ..
        } = self;
        Ok(ActiveGuestTask {
            turn: active.expect("original active task retained"),
            origin: TaskOrigin {
                run,
                #[cfg(unix)]
                context,
            },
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
    #[cfg(unix)]
    context: Option<super::task_context_preparation::ContextTaskEvidence>,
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
        let check = async {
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
        };
        #[cfg(unix)]
        {
            self.guard_context_budget_wait(check).await?;
            self.check_context_budget()
        }
        #[cfg(not(unix))]
        check.await
    }
}

#[cfg(unix)]
impl TaskOrigin {
    pub(super) fn from_context(task: super::ActiveGuestContextTask) -> ActiveGuestTask {
        let (turn, run, context) = task.into_origin_parts();
        ActiveGuestTask {
            turn,
            origin: Self {
                run,
                context: Some(context),
            },
        }
    }
    pub(super) fn context_cutoff(&self) -> Option<Instant> {
        self.context.as_ref().map(|context| context.cutoff())
    }
    pub(super) fn check_context_io(&self) -> std::io::Result<()> {
        let result = match &self.context {
            Some(context) if self.run.is_context_data() && context.matches(&self.run) => {
                context.check()
            }
            None if !self.run.is_context_data() => Ok(()),
            _ => Err(crate::GuestTaskContextError::InvalidIntent),
        };
        result.map_err(|error| {
            std::io::Error::new(
                if matches!(&error, crate::GuestTaskContextError::Deadline) {
                    std::io::ErrorKind::TimedOut
                } else {
                    std::io::ErrorKind::PermissionDenied
                },
                error,
            )
        })
    }
    fn check_context_budget(&self) -> Result<(), HostBudgetError> {
        self.check_context_io().map_err(|error| {
            HostBudgetError::Refused(if error.kind() == std::io::ErrorKind::TimedOut {
                "original context task cutoff reached"
            } else {
                "original context task origin refused"
            })
        })
    }
    pub(super) async fn guard_context_wait(
        &self,
        wait: impl std::future::Future<Output = std::io::Result<()>>,
    ) -> std::io::Result<()> {
        self.check_context_io()?;
        if let Some(cutoff) = self.context_cutoff() {
            tokio::time::timeout_at(cutoff, wait).await.map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    crate::GuestTaskContextError::Deadline,
                )
            })??
        } else {
            wait.await?
        };
        self.check_context_io()?;
        Ok(())
    }
    /// Do not drop a successfully returned reservation owner on a post-check
    /// failure. Its caller attaches/rechecks and retains that actual owner.
    pub(super) async fn guard_context_budget_wait<T>(
        &self,
        wait: impl std::future::Future<Output = Result<T, HostBudgetError>>,
    ) -> Result<T, HostBudgetError> {
        self.check_context_budget()?;
        if let Some(cutoff) = self.context_cutoff() {
            tokio::time::timeout_at(cutoff, wait)
                .await
                .map_err(|_| HostBudgetError::Refused("original context task cutoff reached"))?
        } else {
            wait.await
        }
    }
}
impl std::fmt::Debug for ActiveGuestTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ActiveGuestTask { private original task/turn custody }")
    }
}
impl ActiveGuestTask {
    #[cfg(unix)]
    pub(super) fn check_context_io(&self) -> std::io::Result<()> {
        self.origin.check_context_io()
    }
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
