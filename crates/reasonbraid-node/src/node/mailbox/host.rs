//! Actual retained mailbox host attachment. No producer or accounting authority.
use super::{preparation::Binding, Node, PreparedMailboxOriginal, Runtime};
use crate::{
    GuestMailboxDataError, GuestMailboxRun, Journal, JournalError, MailboxBudgetError,
    MailboxJournalError, MailboxLocalHold, MailboxOriginalReceive, MailboxWireOriginalData,
    NodeState,
};
pub use calls::{MailboxHostCallSourcePhase, PreparedMailboxHostCallSource};
use chrono::{DateTime, Utc};
use reasonbraid_core::{MailboxCallId, MailboxCommandId, UtcTimestamp};
#[cfg(unix)]
pub use startup::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
#[cfg(unix)]
pub use startup::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
#[cfg(unix)]
pub use startup::{MailboxHostOperatorSourcesPhase, PreparedMailboxHostOperatorSources};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Instant;
use tokio::sync::{Mutex, RwLock};

#[cfg(unix)]
mod start;
#[cfg(unix)]
pub use start::StartedMailboxHost;
#[cfg(unix)]
mod start_controller;
#[cfg(unix)]
pub(super) use start_controller::Retained;
#[cfg(unix)]
pub use start_controller::{
    MailboxHostCallController, MailboxHostCycleController, MailboxHostCyclePhase,
    MailboxHostNextController, MailboxHostNextKind, MailboxHostNextStep,
    MailboxHostReportController, MailboxHostStartupController, ReadyMailboxHostCall,
};
pub(super) mod terminal;
#[cfg(all(test, unix))]
pub(super) use terminal::assert_known_write_retry;
#[cfg(test)]
pub(super) use terminal::assert_unknown_report;
pub(crate) use terminal::{
    CompletedMailboxControllerRetirement, JoinedMailboxCompletion, NeverStartedMailboxHost,
};
mod calls;
pub use calls::{MailboxHostCallLocalIntent, MailboxHostCallPhase, PendingMailboxHostCall};
mod startup;
#[cfg(all(test, unix))]
pub(super) use startup::assert_canceled_mailbox_child_startup;
#[cfg(all(test, unix))]
pub(super) use startup::assert_canceled_mailbox_input_send;
#[cfg(all(test, unix))]
pub(super) use startup::assert_canceled_mailbox_sources;
#[cfg(unix)]
pub(in crate::node) use startup::MailboxStartupFrames;
#[cfg(unix)]
pub(in crate::node) use startup::MailboxWorkerInputs;
#[cfg(test)]
pub(super) use startup::{assert_canceled_startup_profile, assert_original_startup_profile};
#[cfg(all(test, unix))]
pub(super) use startup::{
    assert_missing_mailbox_ready, assert_native_mailbox_ready, assert_native_mailbox_ready_refusal,
};
#[cfg(unix)]
pub use startup::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, MailboxHostSourcesPhase,
    PreparedMailboxHostChannel, PreparedMailboxHostEnvironment, PreparedMailboxHostSources,
};
#[cfg(unix)]
pub use startup::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};
pub use startup::{
    MailboxHostStartupCleanupPhase, MailboxHostStartupPhase, MailboxStartupCallData,
    MailboxStartupReadyData, PreparedMailboxHostStartup, PreparedSystemMailboxHostStartup,
};

// The context deliberately owns no Node/Original-slot strong backreference.
// A future retained join controller can own this context on its execution stack
// without forming registry -> controller -> Node/registry ownership cycles.
struct Context {
    receive: Arc<MailboxOriginalReceive>,
    runtime: Weak<Runtime>,
    original: Weak<super::Original>,
    closing: AtomicBool,
    journal: Journal,
    state: Arc<RwLock<NodeState>>,
    hold: MailboxLocalHold,
    policy_file: String,
    run: GuestMailboxRun,
    cut: Instant,
    scope: String,
    #[cfg(test)]
    before_final_state: Option<Arc<dyn Fn() + Send + Sync>>,
}
pub(super) struct Host {
    context: Context,
    phase: Mutex<MailboxHostLocalPhase>,
    calls: Mutex<HashMap<MailboxCallId, Arc<calls::Call>>>,
    startup: OnceLock<Arc<startup::Startup>>,
    controller_retirement: OnceLock<terminal::RetiredController>,
}

/// Local intent observation only, never server admission or provider status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailboxHostLocalPhase {
    Attached,
    IntentClaimed,
    IntentRecorded,
    TerminalClaimed,
    TerminalRecorded,
}

enum LocalStage {
    Prepared,
    Dispatched,
}

impl Context {
    fn check_open(&self) -> Result<(), MailboxHostError> {
        if self.closing.load(Ordering::Acquire) {
            return Err(MailboxHostError::Closing);
        }
        Ok(())
    }

    async fn check_local(&self, stage: LocalStage) -> Result<(), MailboxHostError> {
        self.check_open()?;
        if self.runtime.upgrade().is_none() {
            return Err(MailboxHostError::RuntimeGone);
        }
        if *self.state.read().await != NodeState::Schedulable {
            return Err(MailboxHostError::NotSchedulable);
        }
        if Instant::now() >= self.cut {
            return Err(MailboxHostError::Expired);
        }
        match stage {
            LocalStage::Prepared => {
                self.journal
                    .check_mailbox_budget_preparation(&self.hold, &self.policy_file)
                    .await?
            }
            LocalStage::Dispatched => {
                self.journal
                    .check_mailbox_budget_startup(&self.hold, &self.policy_file)
                    .await?
            }
        }
        if Instant::now() >= self.cut {
            return Err(MailboxHostError::Expired);
        }
        if self.runtime.upgrade().is_none() {
            return Err(MailboxHostError::RuntimeGone);
        }
        #[cfg(test)]
        if let Some(checkpoint) = &self.before_final_state {
            checkpoint();
        }
        if *self.state.read().await != NodeState::Schedulable {
            return Err(MailboxHostError::NotSchedulable);
        }
        // The final state read can itself wait. Sample these after the last
        // await as well; the original cut and weak runtime are never renewed.
        if Instant::now() >= self.cut {
            return Err(MailboxHostError::Expired);
        }
        if self.runtime.upgrade().is_none() {
            return Err(MailboxHostError::RuntimeGone);
        }
        self.check_open()
    }
}

/// Live alias of the one actual attached host, not another physical owner.
/// Private fields, no Clone/serde/public constructor. Local intent recording and
/// as-of checks supply no paid start, producer, release or continuing permission.
#[must_use = "retain actual mailbox host custody until resolved or handed off"]
pub struct MailboxHostAttachment {
    host: Arc<Host>,
}
impl std::fmt::Debug for MailboxHostAttachment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostAttachment { actual original; no producer permit }")
    }
}
impl MailboxHostAttachment {
    pub fn original_data(&self) -> &MailboxWireOriginalData {
        self.host.context.receive.data()
    }
    pub fn local_hold(&self) -> &MailboxLocalHold {
        &self.host.context.hold
    }
    pub fn run(&self) -> &GuestMailboxRun {
        &self.host.context.run
    }
    pub fn scope_id(&self) -> &str {
        &self.host.context.scope
    }
    pub fn local_deadline(&self) -> UtcTimestamp {
        self.host.context.hold.deadline
    }
    pub fn monotonic_deadline(&self) -> Instant {
        self.host.context.cut
    }
    /// Actual live provenance only; no current lease/permission follows.
    pub fn is_retained_by(&self, node: &Node) -> bool {
        self.host
            .context
            .runtime
            .ptr_eq(&Arc::downgrade(&node.mailbox))
            && self.host.context.receive.was_received_by(&node.channel)
    }
    /// Existing live aliases share the same actual object. No row/label query.
    pub fn is_same_host(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.host, &other.host)
    }

    /// Local as-of observation only. No server CheckStart, source/profile or
    /// producer admission is performed. First cut is never rederived on retry.
    pub async fn check_preparation(&self) -> Result<(), MailboxHostError> {
        self.host.context.check_local(LocalStage::Prepared).await
    }

    pub async fn local_phase(&self) -> MailboxHostLocalPhase {
        *self.host.phase.lock().await
    }

    /// Claim this actual host's local intent once, before its first local check
    /// or write. Cancellation/error preserves IntentClaimed and the full hold;
    /// there is no reset, replacement owner or implicit retry. Resolution needs
    /// the separate original known-unused/completion proof. No provider starts.
    pub async fn record_local_start_intent(
        &self,
    ) -> Result<MailboxHostLocalIntent, MailboxHostError> {
        let original = self
            .host
            .context
            .original
            .upgrade()
            .ok_or(MailboxHostError::RuntimeGone)?;
        let state = original.preparation.lock().await;
        if !state
            .host
            .as_ref()
            .is_some_and(|host| Arc::ptr_eq(host, &self.host))
        {
            return Err(MailboxHostError::History);
        }
        self.host.context.check_open()?;
        {
            let mut phase = self.host.phase.lock().await;
            if *phase != MailboxHostLocalPhase::Attached {
                return Err(MailboxHostError::LocalIntentClaimed);
            }
            *phase = MailboxHostLocalPhase::IntentClaimed;
        }
        let c = &self.host.context;
        c.check_local(LocalStage::Prepared).await?;
        c.journal
            .record_mailbox_budget_dispatch(&c.hold, &c.policy_file)
            .await?;
        let mut phase = self.host.phase.lock().await;
        if *phase != MailboxHostLocalPhase::IntentClaimed {
            return Err(MailboxHostError::LocalIntentClaimed);
        }
        // Recheck after every waited boundary, including the lifecycle lock.
        // Hold it through the final check so assignment/return has no await.
        c.check_local(LocalStage::Dispatched).await?;
        *phase = MailboxHostLocalPhase::IntentRecorded;
        Ok(MailboxHostLocalIntent {
            host: self.host.clone(),
        })
    }
}

/// The one returned local-intent handle for this actual host. No Clone, serde,
/// public constructor or lookup from a phase/row. It authenticates no provider,
/// source, current server admission, native child or usage/completion receipt.
#[must_use = "retain original local intent through its separate lifecycle resolution"]
pub struct MailboxHostLocalIntent {
    host: Arc<Host>,
}
impl MailboxHostLocalIntent {
    /// Alias only this retained original host; never another intent handle.
    pub fn attachment(&self) -> MailboxHostAttachment {
        MailboxHostAttachment {
            host: self.host.clone(),
        }
    }
    pub async fn check_local(&self) -> Result<(), MailboxHostError> {
        self.host.context.check_local(LocalStage::Dispatched).await
    }
}
impl std::fmt::Debug for MailboxHostLocalIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MailboxHostLocalIntent { original local intent; no paid-start permit }")
    }
}

pub enum MailboxHostError {
    ForeignOriginal,
    CycleControllerClaimed,
    AlreadyAttached,
    LocalIntentClaimed,
    DispatchUnconfirmed,
    TerminalReportIncomplete,
    StartupCleanupIncomplete,
    ReportAcceptanceIncomplete,
    ControllerCycleIncomplete,
    UnusedUnavailable,
    CallCapacity,
    CallConflict,
    ExecutionClaimed,
    ExecutionIncomplete,
    ExecutionRefused,
    SourceDispatchClaimed,
    SourceDispatchIncomplete,
    SourceDispatchRefused,
    SourceDispatchFailed(Arc<MailboxHostError>),
    SourceCompletionClaimed,
    SourceCompletionIncomplete,
    SourceCompletionRefused,
    SourceCompletionFailed(Arc<MailboxHostError>),
    WorkerCompletionClaimed,
    WorkerCompletionIncomplete,
    WorkerCompletionRefused,
    WorkerCompletionFailed(Arc<MailboxHostError>),
    Exchange(crate::MailboxExchangeError),
    ReportDelivery(Box<crate::MailboxReportDeliveryError>),
    Preparation(Box<crate::MailboxPreparationError>),
    Claim(Box<crate::MailboxClaimError>),
    Closure(Box<crate::MailboxCloseError>),
    StartupClaimed,
    StartupIncomplete,
    StartupClosed,
    CallSourceClaimed,
    CallSourceIncomplete,
    CredentialInputsClaimed,
    CredentialInputsIncomplete,
    CredentialInputsClosed,
    SourceEndpointClaimed,
    SourceEndpointIncomplete,
    SourceInputsClaimed,
    SourceInputsIncomplete,
    RequestSourcesClaimed,
    RequestSourcesIncomplete,
    OperatorSourcesClaimed,
    OperatorSourcesIncomplete,
    StartupData,
    SourcesClaimed,
    SourcesIncomplete,
    EnvironmentClaimed,
    EnvironmentIncomplete,
    ChannelClaimed,
    ChannelIncomplete,
    LaunchClaimed,
    LaunchIncomplete,
    ChildClaimed,
    ChildIncomplete,
    ClockClaimed,
    ClockIncomplete,
    InputClaimed,
    InputIncomplete,
    NextStepClaimed,
    NextStepIncomplete,
    CallReceiveClaimed,
    CallReceiveIncomplete,
    WorkerTerminalClaimed,
    WorkerTerminalIncomplete,
    ReadyClaimed,
    ReadyIncomplete,
    ProfileMismatch,
    Closing,
    History,
    NotSchedulable,
    Expired,
    RuntimeGone,
    Journal(Box<MailboxJournalError>),
    Budget(Box<MailboxBudgetError>),
    Clock(Box<JournalError>),
    Run(GuestMailboxDataError),
    Source(std::io::Error),
}
impl From<MailboxJournalError> for MailboxHostError {
    fn from(e: MailboxJournalError) -> Self {
        Self::Journal(Box::new(e))
    }
}
impl From<MailboxBudgetError> for MailboxHostError {
    fn from(e: MailboxBudgetError) -> Self {
        Self::Budget(Box::new(e))
    }
}
impl From<JournalError> for MailboxHostError {
    fn from(e: JournalError) -> Self {
        Self::Clock(Box::new(e))
    }
}
impl From<GuestMailboxDataError> for MailboxHostError {
    fn from(e: GuestMailboxDataError) -> Self {
        Self::Run(e)
    }
}
impl std::fmt::Display for MailboxHostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TerminalReportIncomplete => "original mailbox terminal report is not recorded",
            Self::ControllerCycleIncomplete => "original mailbox controller cycle is not recorded",
            Self::StartupCleanupIncomplete => "original mailbox root cleanup has not joined",
            Self::ReportAcceptanceIncomplete => {
                "original mailbox report acceptance is not recorded"
            }
            Self::ForeignOriginal => "mailbox preparation belongs to another Node runtime",
            Self::CycleControllerClaimed => "mailbox original cycle controller is already claimed",
            Self::AlreadyAttached => "mailbox original already has actual host custody",
            Self::LocalIntentClaimed => "mailbox host local intent is already claimed",
            Self::DispatchUnconfirmed => "mailbox host possible dispatch is not confirmed",
            Self::UnusedUnavailable => {
                "known-unused reporting is unavailable for this mailbox host"
            }
            Self::CallCapacity => "mailbox host original call capacity is retained or exhausted",
            Self::CallConflict => "mailbox host original call lifecycle conflicts",
            Self::ExecutionClaimed => "mailbox original execution publication is already claimed",
            Self::ExecutionIncomplete => "mailbox original execution publication is incomplete",
            Self::ExecutionRefused => "mailbox current server execution check refused",
            Self::SourceDispatchClaimed => "mailbox original source dispatch is already claimed",
            Self::SourceDispatchIncomplete => "mailbox original source dispatch is incomplete",
            Self::SourceDispatchRefused => "mailbox current server source check refused",
            Self::SourceDispatchFailed(_) => "mailbox original source dispatch did not complete",
            Self::SourceCompletionClaimed => {
                "mailbox original source completion is already claimed"
            }
            Self::SourceCompletionIncomplete => "mailbox original source completion is incomplete",
            Self::SourceCompletionRefused => "mailbox original source completion report refused",
            Self::SourceCompletionFailed(_) => "mailbox original source completion did not agree",
            Self::WorkerCompletionClaimed => {
                "mailbox original worker completion is already claimed"
            }
            Self::WorkerCompletionIncomplete => "mailbox original worker completion is incomplete",
            Self::WorkerCompletionRefused => {
                "mailbox original worker terminal observations refused"
            }
            Self::WorkerCompletionFailed(_) => "mailbox original worker completion did not agree",
            Self::Exchange(_) => "mailbox original execution exchange did not complete",
            Self::ReportDelivery(_) => "mailbox original report delivery did not complete",
            Self::Preparation(_) => "mailbox original preparation did not complete",
            Self::Claim(_) => "mailbox original controller poll did not complete",
            Self::Closure(_) => "mailbox original refusal closure did not complete",
            Self::StartupClaimed => "mailbox host original startup is already claimed",
            Self::StartupIncomplete => "mailbox host original startup preparation is incomplete",
            Self::CallSourceClaimed => "mailbox original call source binding is already claimed",
            Self::CallSourceIncomplete => "mailbox original call source binding is incomplete",
            Self::CredentialInputsClaimed => {
                "mailbox original credential inputs are already claimed"
            }
            Self::CredentialInputsIncomplete => "mailbox original credential inputs are incomplete",
            Self::CredentialInputsClosed => {
                "mailbox original credential inputs are closing or closed"
            }
            Self::SourceEndpointClaimed => "mailbox original source endpoint is already claimed",
            Self::SourceEndpointIncomplete => "mailbox original source endpoint is incomplete",
            Self::SourceInputsClaimed => "mailbox original source inputs are already claimed",
            Self::SourceInputsIncomplete => "mailbox original source inputs are incomplete",
            Self::RequestSourcesClaimed => "mailbox original request sources are already claimed",
            Self::RequestSourcesIncomplete => "mailbox original request sources are incomplete",
            Self::OperatorSourcesClaimed => "mailbox original operator sources are already claimed",
            Self::OperatorSourcesIncomplete => "mailbox original operator sources are incomplete",
            Self::StartupClosed => "mailbox host original startup registration is closed",
            Self::StartupData => "mailbox startup lifecycle data refused",
            Self::SourcesClaimed => "mailbox original worker source files are already claimed",
            Self::SourcesIncomplete => "mailbox original worker source files are incomplete",
            Self::EnvironmentClaimed => "mailbox original worker environment is already claimed",
            Self::EnvironmentIncomplete => "mailbox original worker environment is incomplete",
            Self::ChannelClaimed => "mailbox original creator channel is already claimed",
            Self::ChannelIncomplete => "mailbox original creator channel is incomplete",
            Self::LaunchClaimed => "mailbox original fixed launch builder is already claimed",
            Self::LaunchIncomplete => "mailbox original fixed launch builder is incomplete",
            Self::ChildClaimed => "mailbox original fixed child startup is already claimed",
            Self::ChildIncomplete => {
                "mailbox original fixed child startup is incomplete or closing"
            }
            Self::ClockClaimed => "mailbox original bootstrap/clock is already claimed",
            Self::ClockIncomplete => "mailbox original bootstrap/clock is incomplete",
            Self::InputClaimed => "mailbox original full input send is already claimed",
            Self::InputIncomplete => "mailbox original full input send is incomplete",
            Self::NextStepClaimed => "mailbox original next-step read is already claimed",
            Self::NextStepIncomplete => "mailbox original next-step read is incomplete",
            Self::CallReceiveClaimed => "mailbox original Call receive is already claimed",
            Self::CallReceiveIncomplete => "mailbox original Call receive is incomplete",
            Self::WorkerTerminalClaimed => {
                "mailbox original worker terminal read is already claimed"
            }
            Self::WorkerTerminalIncomplete => "mailbox original worker terminal read is incomplete",
            Self::ReadyClaimed => "mailbox original Ready receive is already claimed",
            Self::ReadyIncomplete => "mailbox original Ready receive is incomplete",
            Self::ProfileMismatch => "mailbox startup profile conflicts with original selections",
            Self::Closing => "mailbox original is closing or closed",
            Self::History => "mailbox host original history is incomplete or conflicts",
            Self::NotSchedulable => "mailbox host Node is not schedulable",
            Self::Expired => "mailbox host original cut is expired or unrepresentable",
            Self::RuntimeGone => "mailbox host original runtime is no longer retained",
            Self::Journal(_) => "mailbox host original journal did not verify",
            Self::Budget(_) => "mailbox host local preparation refused",
            Self::Clock(_) => "mailbox host original clock conversion refused",
            Self::Run(_) => "mailbox host original run data refused",
            Self::Source(_) => "mailbox host original operator source did not verify",
        })
    }
}
impl std::fmt::Debug for MailboxHostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxHostError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Journal(e) => Some(&**e),
            Self::Budget(e) => Some(&**e),
            Self::Clock(e) => Some(&**e),
            Self::Run(e) => Some(e),
            Self::Source(e) => Some(e),
            Self::Exchange(e) => Some(e),
            Self::ReportDelivery(e) => Some(&**e),
            Self::Preparation(e) => Some(&**e),
            Self::Claim(e) => Some(&**e),
            Self::Closure(e) => Some(&**e),
            Self::SourceDispatchFailed(e) => Some(&**e),
            Self::SourceCompletionFailed(e) => Some(&**e),
            Self::WorkerCompletionFailed(e) => Some(&**e),
            _ => None,
        }
    }
}

/// Refusal returns the same actual preparation, never replacement custody.
pub struct MailboxHostAttachError {
    error: MailboxHostError,
    prepared: Box<PreparedMailboxOriginal>,
}
impl MailboxHostAttachError {
    pub fn error(&self) -> &MailboxHostError {
        &self.error
    }
    pub fn into_parts(self) -> (MailboxHostError, PreparedMailboxOriginal) {
        (self.error, *self.prepared)
    }
}
impl std::fmt::Display for MailboxHostAttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.error, f)
    }
}
impl std::fmt::Debug for MailboxHostAttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for MailboxHostAttachError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl Node {
    /// Attach once from this Node's ACTUAL prepared original. Protected policy
    /// name is trusted repository-relative operator input, never mailbox text.
    /// Cancellation before assignment leaves the actual original/attempt/hold
    /// retained; assignment/return has no further await. No second reservation,
    /// dispatch/producer/current server permit or resource release is created.
    pub async fn attach_mailbox_host(
        &self,
        prepared: PreparedMailboxOriginal,
        policy_file: &str,
    ) -> Result<MailboxHostAttachment, MailboxHostAttachError> {
        self.attach_actual_mailbox_host(&prepared, policy_file)
            .await
            .map_err(|error| MailboxHostAttachError {
                error,
                prepared: Box::new(prepared),
            })
    }

    async fn attach_actual_mailbox_host(
        &self,
        prepared: &PreparedMailboxOriginal,
        policy_file: &str,
    ) -> Result<MailboxHostAttachment, MailboxHostError> {
        let original = prepared.original();
        let hold = prepared.local_hold();
        if !original.is_retained_by(self) {
            return Err(MailboxHostError::ForeignOriginal);
        }
        let mut state = original.original.preparation.lock().await;
        if state.closure.is_some() {
            return Err(MailboxHostError::Closing);
        }
        if state.host.is_some() {
            return Err(MailboxHostError::AlreadyAttached);
        }
        if !matches!(state.binding,Binding::Recorded(id) if id==hold.attempt_id)
            || state.hold.as_ref() != Some(hold)
        {
            return Err(MailboxHostError::History);
        }
        if !self.is_schedulable().await {
            return Err(MailboxHostError::NotSchedulable);
        }
        let stored = self
            .journal
            .mailbox_command(original.command_id())
            .await?
            .ok_or(MailboxHostError::History)?;
        if stored.command != *original.data().command()
            || stored.claim.request_id != original.request_id()
        {
            return Err(MailboxHostError::History);
        }
        self.journal
            .check_mailbox_budget_preparation(hold, policy_file)
            .await?;
        if !self.is_schedulable().await {
            return Err(MailboxHostError::NotSchedulable);
        }
        let correction = crate::journal::ClockCorrection::from_offset_ms(hold.clock_offset_ms)?;
        // Stored hold deadline is local journal UTC. Run/SDK DATA cut is in the
        // command's server clock domain; neither may renew the original window.
        let server_cut = correction.server_time_at(hold.deadline)?;
        let run = GuestMailboxRun::from_command(original.data().command(), server_cut.into())?;
        let started = Instant::now();
        let local = Utc::now();
        let remaining = DateTime::<Utc>::from(hold.deadline)
            .signed_duration_since(local)
            .to_std()
            .map_err(|_| MailboxHostError::Expired)?;
        if remaining.is_zero() {
            return Err(MailboxHostError::Expired);
        }
        let cut = started
            .checked_add(remaining)
            .ok_or(MailboxHostError::Expired)?;
        let host = Arc::new(Host {
            phase: Mutex::new(MailboxHostLocalPhase::Attached),
            calls: Mutex::new(HashMap::new()),
            startup: OnceLock::new(),
            controller_retirement: OnceLock::new(),
            context: Context {
                receive: original.original.receive.clone(),
                runtime: Arc::downgrade(&self.mailbox),
                original: Arc::downgrade(&original.original),
                closing: AtomicBool::new(false),
                journal: self.journal.clone(),
                state: self.state.clone(),
                hold: hold.clone(),
                policy_file: policy_file.into(),
                run,
                cut,
                scope: hold.attempt_id.to_string(),
                #[cfg(test)]
                before_final_state: None,
            },
        });
        state.host = Some(host.clone());
        Ok(MailboxHostAttachment { host })
    }

    /// Alias only the actual host already retained in this runtime. Rows or
    /// command IDs cannot create an absent host; reopening a journal stays empty.
    pub async fn pending_mailbox_host(
        &self,
        command: MailboxCommandId,
    ) -> Option<MailboxHostAttachment> {
        let original = self.pending_mailbox_original(command)?;
        original.retained_host().await
    }
}

impl super::RetainedMailboxOriginal {
    // Alias this exact live Original's actual host, including when a setup
    // observer never received it. Absence supplies no unused/dispatch proof.
    pub(super) async fn retained_host(&self) -> Option<MailboxHostAttachment> {
        let host = self.original.preparation.lock().await.host.clone()?;
        Some(MailboxHostAttachment { host })
    }
}

/// Controlled as-of checker only. No Host or sealed intent/producer owner is
/// constructed. Every original part is retained; only its local cut tightens.
#[cfg(test)]
pub(super) async fn assert_cut_after_final_state_wait(host: &MailboxHostAttachment) {
    let original = &host.host.context;
    let cut = (Instant::now() + std::time::Duration::from_secs(2)).min(original.cut);
    assert!(
        cut < original.cut,
        "control requires a conservative earlier cut"
    );
    let reached = Arc::new(tokio::sync::Notify::new());
    let writer = Arc::new(std::sync::Mutex::new(None));
    let checkpoint_state = original.state.clone();
    let checkpoint_writer = writer.clone();
    let checkpoint_reached = reached.clone();
    let controlled = Context {
        receive: original.receive.clone(),
        runtime: original.runtime.clone(),
        original: original.original.clone(),
        closing: AtomicBool::new(original.closing.load(Ordering::Acquire)),
        journal: original.journal.clone(),
        state: original.state.clone(),
        hold: original.hold.clone(),
        policy_file: original.policy_file.clone(),
        run: original.run.clone(),
        cut,
        scope: original.scope.clone(),
        before_final_state: Some(Arc::new(move || {
            let guard = checkpoint_state
                .clone()
                .try_write_owned()
                .expect("initial state read must have released its guard");
            let mut slot = checkpoint_writer.lock().unwrap();
            assert!(slot.is_none(), "checkpoint executes exactly once");
            *slot = Some(guard);
            checkpoint_reached.notify_one();
        })),
    };
    let mut checking = Box::pin(controlled.check_local(LocalStage::Prepared));
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        tokio::select! {
            result = &mut checking => panic!("checker ended before final state wait: {result:?}"),
            _ = reached.notified() => {}
        }
    })
    .await
    .expect("control must reach the final state wait");
    assert!(writer.lock().unwrap().is_some());
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(1), &mut checking)
            .await
            .is_err(),
        "actual final state read must remain blocked"
    );
    tokio::time::sleep_until(tokio::time::Instant::from_std(cut)).await;
    assert!(
        Instant::now() >= cut,
        "release must follow the controlled cut"
    );
    drop(writer.lock().unwrap().take());
    assert!(matches!(checking.await, Err(MailboxHostError::Expired)));
    assert_eq!(
        host.monotonic_deadline(),
        original.cut,
        "original first cut is unchanged"
    );
}

#[cfg(all(test, unix))]
pub(super) use startup::assert_native_canceled_mailbox_call_read;

#[cfg(all(test, unix))]
pub(super) use startup::assert_native_operator_sources;

#[cfg(test)]
pub(super) use calls::{assert_canceled_source_binding, assert_original_source_binding};

#[cfg(all(test, unix))]
pub(in crate::node::mailbox) use startup::{
    assert_execution_data_agreement, assert_execution_native_exit,
};
