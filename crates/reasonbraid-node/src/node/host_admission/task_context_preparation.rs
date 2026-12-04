//! Original prepared root owns context acquisition; callers supply no selectors.
use super::{NodeState, PreparedHostTurn};
use crate::{
    channel::ThreadContextSessionPin, GuestTaskContextRun, HostBudgetError, HostBudgetScope,
    ThreadContextError, MAX_TASK_COMMAND_BYTES, MAX_TASK_OBJECTIVE_BYTES, MAX_TASK_ROLE_BYTES,
    MAX_TASK_SUBJECT_BYTES,
};
use reasonbraid_core::{
    AgentRoleId, EventId, TenantId, ThreadId, UtcTimestamp, WorkItem, WorkKind,
};
use std::io;
use tokio::time::Instant;

mod start;
#[cfg(unix)]
pub(super) use start::ContextTaskEvidence;
pub use start::{ActiveGuestContextTask, GuestContextTaskAttachError, GuestContextTaskAttachment};

/// Actual causes remain available without displaying credentials or work text.
pub enum GuestTaskContextError {
    InvalidIntent,
    NotCaptured,
    Deadline,
    Admission(HostBudgetError),
    Context(ThreadContextError),
    Encoding(io::Error),
}
impl std::fmt::Debug for GuestTaskContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::fmt::Display for GuestTaskContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidIntent => "original context task intent refused",
            Self::NotCaptured => "original context task capture required",
            Self::Deadline => "original context task cutoff reached",
            Self::Admission(_) => "original context task admission refused",
            Self::Context(_) => "original context task read refused",
            Self::Encoding(_) => "original context task data refused",
        })
    }
}
impl std::error::Error for GuestTaskContextError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Admission(error) => Some(error),
            Self::Context(error) => Some(error),
            Self::Encoding(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct GuestTaskContextPrepareError {
    error: GuestTaskContextError,
    prepared: Box<PreparedHostTurn>,
}
impl GuestTaskContextPrepareError {
    pub fn into_parts(self) -> (GuestTaskContextError, PreparedHostTurn) {
        (self.error, *self.prepared)
    }
}
impl std::fmt::Display for GuestTaskContextPrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("original context task preparation refused")
    }
}
impl std::error::Error for GuestTaskContextPrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

struct Captured {
    run: GuestTaskContextRun,
    session: ThreadContextSessionPin,
}

/// Non-cloneable original custody outside all borrowed, cancelable waits.
/// A completed capture freezes the first input. Only explicit original
/// attachment can hand it to once-only start; no provider/refund/serialization.
#[must_use = "retain original context task/root custody until explicit handoff"]
pub struct PreparedGuestContextTask {
    prepared: PreparedHostTurn,
    work: WorkItem,
    tenant: TenantId,
    thread: ThreadId,
    reader: AgentRoleId,
    cutoff: Instant,
    captured: Option<Captured>,
}
impl std::fmt::Debug for PreparedGuestContextTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedGuestContextTask { private original custody }")
    }
}

impl PreparedHostTurn {
    /// Derive work and scope exclusively from this original admission capture.
    /// Constructor refusal returns this same root, including its full local hold.
    pub fn prepare_context_task(
        self,
    ) -> Result<PreparedGuestContextTask, GuestTaskContextPrepareError> {
        let parse = || {
            let invalid = || GuestTaskContextError::InvalidIntent;
            let raw = self
                .command_payload
                .as_deref()
                .filter(|s| s.len() <= MAX_TASK_COMMAND_BYTES)
                .ok_or_else(invalid)?;
            let work: WorkItem = serde_json::from_str(raw).map_err(|_| invalid())?;
            let field = |name| self.scope.binding[name].as_str().ok_or_else(invalid);
            let tenant = field("tenant_id")?
                .parse::<TenantId>()
                .map_err(|_| invalid())?;
            let thread = field("thread_id")?
                .parse::<ThreadId>()
                .map_err(|_| invalid())?;
            let reader = work
                .agent_role
                .parse::<AgentRoleId>()
                .map_err(|_| invalid())?;
            if work.agent_role != reader.to_string()
                || work.agent_role.len() > MAX_TASK_ROLE_BYTES
                || work.subject.len() > MAX_TASK_SUBJECT_BYTES
                || work.objective.len() > MAX_TASK_OBJECTIVE_BYTES
            {
                return Err(invalid());
            }
            match work.kind {
                WorkKind::Contribute if work.target_event_id.is_none() => (),
                WorkKind::Revise => {
                    let target = work.target_event_id.as_deref().ok_or_else(invalid)?;
                    let id = target.parse::<EventId>().map_err(|_| invalid())?;
                    if target != id.to_string() {
                        return Err(invalid());
                    }
                }
                _ => return Err(invalid()),
            }
            // Fix once; a later read retry or clock correction cannot renew it.
            let started = Instant::now();
            let remaining = self
                .scope
                .deadline
                .checked_duration_since(UtcTimestamp::now())
                .ok_or(GuestTaskContextError::Deadline)?;
            let cutoff = started
                .checked_add(remaining)
                .ok_or(GuestTaskContextError::Deadline)?;
            Ok((work, tenant, thread, reader, cutoff))
        };
        match parse() {
            Ok((work, tenant, thread, reader, cutoff)) => Ok(PreparedGuestContextTask {
                prepared: self,
                work,
                tenant,
                thread,
                reader,
                cutoff,
                captured: None,
            }),
            Err(error) => Err(GuestTaskContextPrepareError {
                error,
                prepared: Box::new(self),
            }),
        }
    }
}
impl PreparedGuestContextTask {
    fn check_cutoff(&self) -> Result<(), GuestTaskContextError> {
        if Instant::now() >= self.cutoff || UtcTimestamp::now() >= self.prepared.scope.deadline {
            Err(GuestTaskContextError::Deadline)
        } else {
            Ok(())
        }
    }
    async fn check_bound(&self) -> Result<(), GuestTaskContextError> {
        self.check_cutoff()?;
        let state = self.prepared.node.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(GuestTaskContextError::Admission(HostBudgetError::Refused(
                "host context task node is not schedulable",
            )));
        }
        self.prepared
            .node
            .journal
            .check_prepared_guest_task(
                &self.prepared.scope,
                self.prepared
                    .command_payload
                    .as_deref()
                    .expect("original payload retained"),
            )
            .await
            .map_err(GuestTaskContextError::Admission)?;
        self.check_cutoff()
    }
    /// Read-only original admission and, once captured, exact signed-pair check.
    /// Cancellation leaves this same owner and its frozen input in place.
    pub async fn check_original(&self) -> Result<(), GuestTaskContextError> {
        tokio::time::timeout_at(self.cutoff, async {
            self.check_bound().await?;
            if let Some(captured) = &self.captured {
                captured
                    .session
                    .check_current()
                    .map_err(GuestTaskContextError::Context)?;
            }
            self.check_cutoff()
        })
        .await
        .map_err(|_| GuestTaskContextError::Deadline)?
    }
    /// Fetch via the original Node only. A canceled/refused read publishes no
    /// partial input; another read-only attempt retains the original cutoff.
    /// Repeating after capture validates the owner without replacing its bytes.
    pub async fn capture_context(&mut self) -> Result<(), GuestTaskContextError> {
        if self.captured.is_some() {
            return self.check_original().await;
        }
        let captured = tokio::time::timeout_at(self.cutoff, async {
            self.check_bound().await?;
            let channel = self.prepared.node.channel();
            let session = channel
                .pin_thread_context_session()
                .map_err(GuestTaskContextError::Context)?;
            let context = channel
                .read_thread_context(self.tenant, self.thread, self.reader)
                .await
                .map_err(GuestTaskContextError::Context)?;
            if context.lease_epoch() != session.epoch() {
                return Err(GuestTaskContextError::Context(
                    ThreadContextError::SessionChanged,
                ));
            }
            let run =
                GuestTaskContextRun::from_work(&self.work, &context, self.prepared.scope.deadline)
                    .map_err(GuestTaskContextError::Encoding)?;
            self.check_bound().await?;
            session
                .check_current()
                .map_err(GuestTaskContextError::Context)?;
            self.check_cutoff()?;
            Ok(Captured { run, session })
        })
        .await
        .map_err(|_| GuestTaskContextError::Deadline)??;
        // No await between the final original checks and publishing first input.
        self.captured = Some(captured);
        Ok(())
    }
    pub fn run(&self) -> Option<&GuestTaskContextRun> {
        self.captured.as_ref().map(|capture| &capture.run)
    }
    pub fn scope(&self) -> &HostBudgetScope {
        self.prepared.scope()
    }
    pub fn prepared_turn(&self) -> &PreparedHostTurn {
        &self.prepared
    }
    /// Return the same original root and optional DATA; DATA cannot recreate
    /// this owner or carry its private session fence into another preparation.
    pub fn into_parts(self) -> (PreparedHostTurn, Option<GuestTaskContextRun>) {
        (self.prepared, self.captured.map(|capture| capture.run))
    }
}
