//! Original turn, fixed source and installed interpreter before process launch.
use std::io;
use std::time::Duration;

use super::{GuestTurnControl, GuestWorkerSources, HostGuestConfig};
use crate::node::host_admission::{control::WorkerProgram, NodeState};
use crate::{ActiveHostTurn, HostBudgetScope};

/// One original guest control/source/interpreter preparation, never a grant.
/// This starts no process, opens no profile/artifacts and adds no ledger fact.
/// Fresh Node admission and per-call dispatch checks remain required later.
#[must_use = "retain original guest preparation through its consumer lifecycle"]
pub struct PreparedHostGuest {
    pub(super) control: GuestTurnControl,
    pub(super) sources: GuestWorkerSources,
    pub(super) program: WorkerProgram,
}
impl std::fmt::Debug for PreparedHostGuest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreparedHostGuest { private original preparation }")
    }
}
impl PreparedHostGuest {
    pub fn turn(&self) -> &ActiveHostTurn {
        self.control.turn()
    }
    pub fn scope(&self) -> &HostBudgetScope {
        self.control.scope()
    }
    pub fn config(&self) -> &HostGuestConfig {
        self.sources.config()
    }

    /// Recheck original remaining root wall and held source/interpreter names.
    /// This renews no deadline and performs no fresh spending admission.
    pub fn check(&self) -> io::Result<()> {
        self.control.check_context()?;
        remaining_wall(&self.control, &self.sources)?;
        self.sources.check()?;
        self.program.check()?;
        remaining_wall(&self.control, &self.sources)?;
        self.control.check_context()
    }

    /// Recheck the exact original Node's current startup admission, including
    /// canonical scope/binding/closure/deadline/epoch/parent-window checks.
    /// This writes no marker or hold and creates no permit for a later launch.
    /// The actual launcher must invoke this again at its own startup boundary.
    pub async fn check_startup_admission(&self) -> io::Result<()> {
        self.check()?;
        let turn = self.turn();
        self.control
            .guard_context_wait(async {
                let state = turn.node.state.read().await;
                if *state != NodeState::Schedulable {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "original guest node is not schedulable",
                    ));
                }
                turn.node
                    .journal
                    .check_admitted_host_startup(&turn.scope, turn.task_command.as_deref())
                    .await
                    .map_err(io::Error::other)?;
                Ok(())
            })
            .await?;
        self.check()
    }
}

/// Read-only preparation refused while retaining both original owners.
/// Returning custody is no refund or permission to retry under stale admission.
#[derive(Debug)]
pub struct GuestWorkerPrepareError {
    error: io::Error,
    control: Box<GuestTurnControl>,
    sources: Box<GuestWorkerSources>,
}
impl GuestWorkerPrepareError {
    pub fn into_parts(self) -> (io::Error, GuestTurnControl, GuestWorkerSources) {
        (self.error, *self.control, *self.sources)
    }
}
impl std::fmt::Display for GuestWorkerPrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "guest worker preparation refused: {}", self.error)
    }
}
impl std::error::Error for GuestWorkerPrepareError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

fn remaining_wall(control: &GuestTurnControl, sources: &GuestWorkerSources) -> io::Result<()> {
    let maximum = Duration::from_secs(
        control
            .scope()
            .limits
            .dimensions()
            .wall_clock_seconds
            .unwrap_or(0),
    );
    let requested = Duration::from_millis(sources.config().lifetime_ms());
    if requested > maximum.saturating_sub(control.turn().elapsed()) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "guest preparation exceeds original remaining root wall",
        ));
    }
    Ok(())
}

impl GuestTurnControl {
    /// Consume untouched original control and held fixed source preparation.
    /// The fixed installed interpreter is opened read-only without executing it.
    /// Original elapsed time keeps running; no profile, artifact or process opens.
    pub fn prepare_guest_worker(
        self,
        sources: GuestWorkerSources,
    ) -> Result<PreparedHostGuest, GuestWorkerPrepareError> {
        self.prepare_worker(sources, false)
    }

    /// Bind only an actual original Task to the separate fixed system source.
    /// Hold its installed interpreter without executing it. Existing fixture
    /// preparation and launch remain closed; no provider policy/grant is made.
    pub fn prepare_system_task_worker(
        self,
        sources: GuestWorkerSources,
    ) -> Result<PreparedHostGuest, GuestWorkerPrepareError> {
        self.prepare_worker(sources, true)
    }

    fn prepare_worker(
        self,
        sources: GuestWorkerSources,
        require_system_task: bool,
    ) -> Result<PreparedHostGuest, GuestWorkerPrepareError> {
        let result = (|| {
            self.check_context()?;
            let task = self.task_origin.is_some();
            let task_script = if require_system_task {
                super::super::control::GUEST_SYSTEM_TASK_BROKER_SCRIPT
            } else {
                super::super::control::GUEST_TASK_BROKER_SCRIPT
            };
            let task_source = sources.script() == task_script;
            if (require_system_task && !task)
                || task != sources.config().requires_task_input()
                || task != task_source
                || (task && sources.config().requires_serial_actions())
            {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "original task requires its fixed task worker integration",
                ));
            }
            remaining_wall(&self, &sources)?;
            sources.check()?;
            let program = WorkerProgram::find()?;
            sources.check()?;
            remaining_wall(&self, &sources)?;
            self.check_context()?;
            Ok(program)
        })();
        match result {
            Ok(program) => Ok(PreparedHostGuest {
                control: self,
                sources,
                program,
            }),
            Err(error) => Err(GuestWorkerPrepareError {
                error,
                control: Box::new(self),
                sources: Box::new(sources),
            }),
        }
    }
}
