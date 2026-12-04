//! Once-only original context start; no source, SDK or provider is opened here.
use super::{Captured, GuestTaskContextError as Error, PreparedGuestContextTask};
use crate::{
    ActiveHostTurn, GuestTaskContextRun, GuestTaskPhase, HostBudgetError, HostBudgetScope,
    NodeState,
};
use reasonbraid_core::UtcTimestamp;
use std::time::Duration;
use tokio::time::Instant;

#[derive(Debug)]
pub struct GuestContextTaskAttachError {
    error: Error,
    task: Box<PreparedGuestContextTask>,
}
impl GuestContextTaskAttachError {
    pub fn into_parts(self) -> (Error, PreparedGuestContextTask) {
        (self.error, *self.task)
    }
}
impl std::fmt::Display for GuestContextTaskAttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("original captured task attachment refused")
    }
}
impl std::error::Error for GuestContextTaskAttachError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Same original root and captured input remain outside borrowed start futures.
/// Starting/StartFailed are conservative observations, never unused-work proof.
#[must_use = "retain original context task start custody through recovery or handoff"]
pub struct GuestContextTaskAttachment {
    prepared: Option<PreparedGuestContextTask>,
    active: Option<ActiveGuestContextTask>,
    phase: GuestTaskPhase,
    started: Option<Instant>,
    error: Option<Error>,
}
impl std::fmt::Debug for GuestContextTaskAttachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestContextTaskAttachment")
            .field("phase", &self.phase)
            .finish_non_exhaustive()
    }
}
impl PreparedGuestContextTask {
    /// Consume the actual captured owner, not request JSON or copied DATA.
    /// Synchronous inspection grants no later Dispatch or producer permission.
    pub fn attach(self) -> Result<GuestContextTaskAttachment, GuestContextTaskAttachError> {
        let result = self.check_cutoff().and_then(|()| {
            self.captured
                .as_ref()
                .ok_or(Error::NotCaptured)?
                .session
                .check_current()
                .map_err(Error::Context)
        });
        match result {
            Ok(()) => Ok(GuestContextTaskAttachment {
                prepared: Some(self),
                active: None,
                phase: GuestTaskPhase::Prepared,
                started: None,
                error: None,
            }),
            Err(error) => Err(GuestContextTaskAttachError {
                error,
                task: Box::new(self),
            }),
        }
    }
}
impl GuestContextTaskAttachment {
    pub fn phase(&self) -> GuestTaskPhase {
        self.phase
    }
    pub fn prepared_task(&self) -> Option<&PreparedGuestContextTask> {
        self.prepared.as_ref()
    }
    pub fn active_task(&self) -> Option<&ActiveGuestContextTask> {
        self.active.as_ref()
    }
    pub fn run(&self) -> &GuestTaskContextRun {
        if let Some(task) = &self.prepared {
            task.run().expect("original complete capture retained")
        } else {
            self.active
                .as_ref()
                .expect("original active context task retained")
                .run()
        }
    }
    pub fn scope(&self) -> &HostBudgetScope {
        if let Some(task) = &self.prepared {
            task.scope()
        } else {
            self.active
                .as_ref()
                .expect("original active context task retained")
                .scope()
        }
    }
    pub fn start_error(&self) -> Option<&Error> {
        self.error.as_ref()
    }
    pub fn start_elapsed(&self) -> Option<Duration> {
        self.started.map(|at| at.elapsed())
    }

    /// Claim once and retain the first clock before awaiting. Exact original
    /// payload/fresh admission/Dispatch share the actual journal transaction.
    /// Original pair and cutoff checks surround waits; a failed post-commit
    /// check retains the root/error without asserting that Dispatch did not occur.
    pub async fn begin(&mut self) -> GuestTaskPhase {
        if self.phase != GuestTaskPhase::Prepared {
            return self.phase;
        }
        self.phase = GuestTaskPhase::Starting;
        self.started = Some(Instant::now());
        let task = self
            .prepared
            .as_ref()
            .expect("original captured owner retained");
        let result = tokio::time::timeout_at(task.cutoff, async {
            task.check_original().await?;
            let state = task.prepared.node.state.read().await;
            if *state != NodeState::Schedulable {
                return Err(Error::Admission(HostBudgetError::Refused(
                    "host context task node is not schedulable",
                )));
            }
            let captured = task
                .captured
                .as_ref()
                .expect("original complete capture retained");
            captured.check(task.cutoff)?;
            task.prepared
                .node
                .journal
                .start_admitted_guest_task(
                    &task.prepared.scope,
                    task.prepared
                        .command_payload
                        .as_deref()
                        .expect("original command retained"),
                )
                .await
                .map_err(Error::Admission)?;
            captured.check(task.cutoff)
        })
        .await
        .map_err(|_| Error::Deadline)
        .and_then(|result| result);
        match result {
            Ok(()) => {
                let task = self
                    .prepared
                    .take()
                    .expect("original captured owner retained");
                let PreparedGuestContextTask {
                    mut prepared,
                    captured,
                    cutoff,
                    ..
                } = task;
                let raw = prepared
                    .command_payload
                    .take()
                    .expect("original command retained");
                let mut turn =
                    prepared.into_active(self.started.expect("original start clock retained"));
                turn.task_command = Some(raw);
                self.active = Some(ActiveGuestContextTask {
                    turn,
                    captured: captured.expect("original complete capture retained"),
                    cutoff,
                });
                self.phase = GuestTaskPhase::Active;
            }
            Err(error) => {
                self.error = Some(error);
                self.phase = GuestTaskPhase::StartFailed;
            }
        }
        self.phase
    }
    /// Transfer only actual active custody. Failure returns this entire owner,
    /// including the original prepared root/first error or unresolved start.
    pub fn into_active(self) -> Result<ActiveGuestContextTask, Box<Self>> {
        if self.active.is_none() {
            return Err(Box::new(self));
        }
        Ok(self.active.expect("original active context task retained"))
    }
}

impl Captured {
    fn check(&self, cutoff: Instant) -> Result<(), Error> {
        if Instant::now() >= cutoff || UtcTimestamp::now() >= self.run.deadline() {
            return Err(Error::Deadline);
        }
        self.session.check_current().map_err(Error::Context)
    }
}

/// Actual original active turn, frozen input and private pair/cut retained
/// together. No clone or serialized constructor. Fixed control conversion
/// retains the actual context evidence; SDK conversion remains separate.
#[must_use = "retain original active context task custody until recovery or handoff"]
pub struct ActiveGuestContextTask {
    turn: ActiveHostTurn,
    captured: Captured,
    cutoff: Instant,
}
impl std::fmt::Debug for ActiveGuestContextTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ActiveGuestContextTask { private original custody }")
    }
}
impl ActiveGuestContextTask {
    #[cfg(unix)]
    pub(in crate::node::host_admission) fn into_origin_parts(
        self,
    ) -> (ActiveHostTurn, crate::GuestTaskRun, ContextTaskEvidence) {
        let run = crate::GuestTaskRun::from_context_data(&self.captured.run);
        (
            self.turn,
            run,
            ContextTaskEvidence {
                captured: self.captured,
                cutoff: self.cutoff,
            },
        )
    }
    pub fn turn(&self) -> &ActiveHostTurn {
        &self.turn
    }
    pub fn scope(&self) -> &HostBudgetScope {
        self.turn.scope()
    }
    pub fn run(&self) -> &GuestTaskContextRun {
        &self.captured.run
    }
    /// Borrowed read-only active inspection retains the same turn, input and
    /// original session/cutoff. Success supplies no reusable producer permit.
    pub async fn check_original(&self) -> Result<(), Error> {
        tokio::time::timeout_at(self.cutoff, async {
            self.captured.check(self.cutoff)?;
            let state = self.turn.node.state.read().await;
            if *state != NodeState::Schedulable {
                return Err(Error::Admission(HostBudgetError::Refused(
                    "host context task node is not schedulable",
                )));
            }
            self.turn
                .node
                .journal
                .check_active_guest_task(
                    &self.turn.scope,
                    self.turn
                        .task_command
                        .as_deref()
                        .expect("original active command retained"),
                )
                .await
                .map_err(Error::Admission)?;
            self.captured.check(self.cutoff)
        })
        .await
        .map_err(|_| Error::Deadline)?
    }
    /// Return the actual turn for its trusted host lifecycle. Discards typed
    /// context origin, confers no goal/refund proof and cannot enter generic
    /// guest routing, which refuses turns retaining a task command.
    pub fn into_turn(self) -> ActiveHostTurn {
        self.turn
    }
}

/// Moved only out of the actual active context owner, never constructed from
/// request DATA, labels or a serialized receipt. Kept through source custody.
#[cfg(unix)]
pub(in crate::node::host_admission) struct ContextTaskEvidence {
    captured: Captured,
    cutoff: Instant,
}
#[cfg(unix)]
impl ContextTaskEvidence {
    pub(in crate::node::host_admission) fn check(&self) -> Result<(), Error> {
        self.captured.check(self.cutoff)
    }
    pub(in crate::node::host_admission) fn cutoff(&self) -> Instant {
        self.cutoff
    }
    pub(in crate::node::host_admission) fn matches(&self, run: &crate::GuestTaskRun) -> bool {
        self.captured.run.deadline() == run.deadline()
            && self.captured.run.encoded_payload() == run.encoded_payload()
    }
}
