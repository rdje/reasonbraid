//! Node-bound prepared ownership, separate from actual producer permission.
use std::sync::Arc;

use chrono::{DateTime, Utc};
use reasonbraid_core::ReservationReference;

use super::{Node, NodeState};
use crate::{HostBudgetError, HostBudgetLimits, HostBudgetScope, LocalBudget};

#[cfg(unix)]
mod control;
#[cfg(unix)]
pub(in crate::node) use control::{
    MailboxChannel, MailboxNextFrameFamily, MailboxSourceBuilder, MailboxSourceEndpoint,
    MailboxSourceEnvironment, MailboxSourceProcess, MailboxWorkerEnvironment,
    MailboxWorkerTerminalRead,
};
#[cfg(unix)]
pub(in crate::node) use control::{
    MailboxInputDirectories, MailboxRequestFiles, MailboxWorkCertificate,
};
#[cfg(unix)]
mod data_control;
#[cfg(unix)]
pub use control::{
    HostCallControl, HostControlCreateError, HostControlReady, HostFixtureConfig,
    HostFixturePrepareError, HostSystemSourceConfig, PreparedHostFixture,
    SystemSourceWorkerSources, HOST_CONTROL_FRAME_BYTES,
};
#[cfg(unix)]
pub(in crate::node) use data_control::mailbox_terminal::MailboxWorkerTerminalData;
#[cfg(unix)]
pub(in crate::node) use data_control::{
    MailboxSourceCompletedData, MailboxSourceControl, MailboxSourceReadyData, MailboxSourceStop,
};

mod finish;
pub use finish::{FinishingHostTurn, HostTurnFinishError};

mod uncertainty;
pub use uncertainty::{HostTurnResolutionError, HostTurnUncertaintyError, UncertainHostTurn};

#[cfg(unix)]
mod guest_control;
#[cfg(unix)]
pub use guest_control::{
    GuestCallNoticeKind, GuestCallOffer, GuestControlCreateError, GuestControlReady,
    GuestExecutionObservation, GuestProducerInput, GuestProducerInputError,
    GuestProducerReserveError, GuestSerialEvent, GuestSerialSourceError, GuestSerialSourceParts,
    GuestSerialSourcePhase, GuestSerialSourceRun, GuestSourceCall, GuestSourceCallCustody,
    GuestSourceCallPhase, GuestSourceLaunchError, GuestSystemCallOffer, GuestSystemProducerInput,
    GuestSystemProducerInputError, GuestSystemProducerReserveError, GuestSystemSerialEvent,
    GuestSystemSerialSourceError, GuestSystemSerialSourceParts, GuestSystemSerialSourcePhase,
    GuestSystemSerialSourceRun, GuestSystemSourceCall, GuestSystemSourceCallCustody,
    GuestSystemSourceCallPhase, GuestSystemSourceCompletion, GuestSystemSourceProcessError,
    GuestSystemSourceReady, GuestSystemSourceWorker, GuestTaskControlCreateError, GuestTurnControl,
    GuestTurnUncertainty, GuestWorkerPrepareError, GuestWorkerSources, HostGuestCallPolicy,
    HostGuestConfig, HostGuestPreparationConfig, HostGuestProcessError, HostGuestSystemCallPolicy,
    HostGuestWorker, PreparedGuestSourceFixture, PreparedGuestSystemSource, PreparedHostGuest,
    StoppedGuestSystemSource, StoppedHostGuest,
};

mod calls;
pub use calls::{DispatchedHostCall, HostCallDispatchError, PendingHostCall};
mod task_start;
pub use task_start::{ActiveGuestTask, GuestTaskAttachment, GuestTaskPhase};
mod task_preparation;
pub use task_preparation::{GuestTaskPrepareError, PreparedGuestTask};
mod task_context_preparation;
pub use task_context_preparation::{
    ActiveGuestContextTask, GuestContextTaskAttachError, GuestContextTaskAttachment,
    GuestTaskContextError, GuestTaskContextPrepareError, PreparedGuestContextTask,
};
mod fixture_adapter;
pub use fixture_adapter::{GuestFixtureAttachError, GuestFixtureAttachment, GuestFixturePhase};

/// A freshly prepared host scope with its original root held locally.
/// No public constructor, clone or serialization can fabricate another owner.
/// This is not a provider permit: exact producer/per-call admission and cleanup
/// remain required. Dropping this owner retains its conservative local charge.
#[must_use = "retain prepared host ownership until its lifecycle is resolved"]
pub struct PreparedHostTurn {
    node: Node,
    scope: HostBudgetScope,
    parent: ReservationReference,
    command_payload: Option<String>,
    // Retain this exact ledger for the future trusted dispatch/cleanup owner.
    _local: Arc<LocalBudget>,
}

impl std::fmt::Debug for PreparedHostTurn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("PreparedHostTurn { private bound ownership }")
    }
}

impl PreparedHostTurn {
    async fn start_bound(&self) -> Result<(), HostBudgetError> {
        let state = self.node.state.read().await;
        if *state != NodeState::Schedulable {
            Err(HostBudgetError::Refused("host node is not schedulable"))
        } else {
            self.node
                .journal
                .start_admitted_host_turn(&self.scope)
                .await
        }
    }

    fn into_active(self, started: tokio::time::Instant) -> ActiveHostTurn {
        ActiveHostTurn {
            node: self.node,
            scope: self.scope,
            parent: self.parent,
            _local: self._local,
            started,
            task_command: None,
        }
    }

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
    /// Atomically create an original prepared attempt and its admitted host
    /// scope for an existing physical operation. Fresh Node/admission and both
    /// finite parent/local checks precede any producer. An admission refusal
    /// leaves no new attempt or scope; competing SDK/host dispatch cannot win
    /// the same operation. Existing prepared attempts keep their separate API.
    ///
    /// The returned owner captures the actual journal command, never caller
    /// work/usage data. Storage uncertainty or cancellation is no unused-work
    /// proof. Canceling after local reservation remains conservative;
    /// automatic callers must retain preparation outside cancelable futures.
    pub async fn prepare_host_work(
        &self,
        operation_id: &str,
        limits: HostBudgetLimits,
        deadline: DateTime<Utc>,
        local: Arc<LocalBudget>,
    ) -> Result<PreparedHostTurn, HostBudgetError> {
        let state = self.state.read().await;
        if *state != NodeState::Schedulable {
            return Err(HostBudgetError::Refused("host node is not schedulable"));
        }
        let (scope, parent, command_payload) = self
            .journal
            .prepare_admitted_host_work(operation_id, limits, deadline, &local)
            .await?;
        Ok(PreparedHostTurn {
            node: self.clone(),
            scope,
            parent,
            command_payload,
            _local: local,
        })
    }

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
        let (scope, parent, command_payload) = self
            .journal
            .prepare_admitted_host_scope(attempt_id, limits, deadline, &local)
            .await?;
        Ok(PreparedHostTurn {
            node: self.clone(),
            scope,
            parent,
            command_payload,
            _local: local,
        })
    }
}

/// A committed outer host turn with original root custody. This starts no
/// producer/model request. Fresh per-call and exact producer checks still apply.
#[must_use = "retain active host custody until cleanup and terminal accounting finish"]
pub struct ActiveHostTurn {
    node: Node,
    scope: HostBudgetScope,
    parent: ReservationReference,
    _local: Arc<LocalBudget>,
    started: tokio::time::Instant,
    // Only original task start installs this admission-captured command. It
    // moves with the actual root, never a caller scope or serialized permit.
    task_command: Option<String>,
}

impl std::fmt::Debug for ActiveHostTurn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ActiveHostTurn { private bound custody }")
    }
}

impl ActiveHostTurn {
    pub fn node_id(&self) -> &str {
        self.node.node_id()
    }
    pub fn scope(&self) -> &HostBudgetScope {
        &self.scope
    }
    pub fn parent(&self) -> &ReservationReference {
        &self.parent
    }
    /// Whole active-turn elapsed data, including startup/cleanup once wired.
    /// This read does not settle a ledger or establish provider consumption.
    pub fn elapsed(&self) -> std::time::Duration {
        self.started.elapsed()
    }
}

/// Start refusal or commit uncertainty retains the original owner's custody.
/// Returned custody is no retry permit; a later begin rechecks durable state.
#[derive(Debug)]
pub struct HostTurnStartError {
    error: HostBudgetError,
    prepared: Box<PreparedHostTurn>,
}

impl HostTurnStartError {
    pub fn error(&self) -> &HostBudgetError {
        &self.error
    }
    pub fn into_parts(self) -> (HostBudgetError, PreparedHostTurn) {
        (self.error, *self.prepared)
    }
}

impl std::fmt::Display for HostTurnStartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "host turn start refused: {}", self.error)
    }
}
impl std::error::Error for HostTurnStartError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl PreparedHostTurn {
    /// Consume preparation only after fresh bound admission and outer Dispatch
    /// commit. No producer, call hold or outgoing event is started by this method.
    /// On refusal or ambiguous commit, custody/local charge remain with the error.
    pub async fn begin(self) -> Result<ActiveHostTurn, HostTurnStartError> {
        let started = tokio::time::Instant::now();
        let result = self.start_bound().await;
        match result {
            Ok(()) => Ok(self.into_active(started)),
            Err(error) => Err(HostTurnStartError {
                error,
                prepared: Box::new(self),
            }),
        }
    }
}

#[cfg(unix)]
pub use control::{
    HostFixtureCompletion, HostFixtureProcessError, HostFixtureWorker, StoppedHostFixture,
};
