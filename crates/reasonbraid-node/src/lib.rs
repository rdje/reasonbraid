//! # reasonbraid-node
//!
//! The node's durable SQLite journal, workload identity, outbound channel,
//! reconciliation facade and adapter execution loop.
//!
//! - [`Journal`] stores command, operation and result transitions and exposes
//!   recovery and inspection records. The `rb-journal` binary uses this surface.
//! - [`NodeChannel`] implements enrollment and the authenticated channel protocol,
//!   including replay cursors, acknowledgements, heartbeat and rotation.
//! - [`Node`] combines journal and channel reconciliation.
//! - [`execute_attempt`] and [`execute_attempt_emitting`] supervise adapter attempts;
//!   [`Worker`] drives channel work through that machinery.
//!
//! The journal's proven/unknown outcome distinction and the adapter's dispatch
//! boundary remain explicit in these contracts. Protocol fields, recovery steps
//! and qualification limits are described in `docs/book/src/node-journal.md`,
//! `docs/book/src/node-channel.md` and `docs/book/src/adapter-boundary.md`.

#[cfg(unix)]
pub use node::{
    MailboxCycleBuildError, MailboxCycleController, MailboxCyclePhase, MailboxHostCallController,
    MailboxHostCycleController, MailboxHostCyclePhase, MailboxHostNextController,
    MailboxHostNextKind, MailboxHostNextStep, MailboxHostReportController,
    MailboxHostStartupController, MailboxPollController, MailboxPollProgress, ReadyMailboxHostCall,
    StartedMailboxHost,
};
#[cfg(unix)]
pub use node::{MailboxHostCallReceivePhase, PreparedMailboxHostReceivedCall};
pub use node::{MailboxHostCallSourcePhase, PreparedMailboxHostCallSource};
#[cfg(unix)]
pub use node::{
    MailboxHostCredentialInputsPhase, MailboxHostRequestSourcesPhase,
    MailboxHostSourceEndpointPhase, MailboxHostSourceInputsPhase, PreparedMailboxHostConsumer,
    PreparedMailboxHostCredentialInputs, PreparedMailboxHostCredentialStdin,
    PreparedMailboxHostRequestSources, PreparedMailboxHostSourceEndpoint,
    PreparedMailboxHostSourceInputs,
};
#[cfg(unix)]
pub use node::{MailboxHostOperatorSourcesPhase, PreparedMailboxHostOperatorSources};
#[cfg(unix)]
pub use node::{MailboxWorkerController, MailboxWorkerProgress};
mod channel;
pub use channel::{StartupDeclaration, StartupDeclarationCheck, StartupDeclarationError};
pub use channel::{ThreadContext, ThreadContextError, ThreadContextEvent};
mod configuration_file;
mod configuration_path;
mod guest_adapter;
mod guest_mailbox;
mod guest_task;
mod identity;
mod journal;
mod mailbox_policy;
mod mailbox_wire;
mod mailbox_worker_config;
mod node;
mod report_text;
mod request_input;
mod supervisor;
#[cfg(test)]
mod test_time;
mod worker;

pub use guest_mailbox::{
    decode_mailbox_answer_frames, decode_mailbox_input_frames, decode_mailbox_lifecycle_frame,
    encode_mailbox_input_frames, GuestMailboxAnswer, GuestMailboxDataError,
    GuestMailboxLifecycleData, GuestMailboxProfile, GuestMailboxRun, GuestSystemMailboxProfile,
    HeldGuestMailboxProfile, HeldGuestSystemMailboxProfile, MailboxVmCaptureData,
    MailboxVmOutcomeData, MailboxVmThreadData, GUEST_MAILBOX_PROFILE, MAILBOX_ANSWER_MAX_FRAMES,
    MAILBOX_ANSWER_MAX_STREAM_BYTES, MAILBOX_CLI_OTHER_BYTES, MAILBOX_INPUT_MAX_FRAMES,
    MAILBOX_INPUT_MAX_STREAM_BYTES, MAILBOX_LIFECYCLE_MAX_FRAME_BYTES,
    MAILBOX_LIFECYCLE_MAX_STREAM_BYTES, MAX_MAILBOX_CLI_CAPTURE_BYTES,
    MAX_MAILBOX_PROFILE_JSON_BYTES, MAX_MAILBOX_RUN_JSON_BYTES, MAX_MAILBOX_SOURCE_REQUEST_BYTES,
};

pub use mailbox_policy::{MailboxPolicy, MailboxPolicyError, MAX_MAILBOX_POLICY_JSON_BYTES};
pub use mailbox_wire::{
    MailboxWireCorrectionReceiptData, MailboxWireError, MailboxWireHistoricalEmptyData,
    MailboxWireInspectionData, MailboxWireMetadata, MailboxWireMetadataResult,
    MailboxWireOperation, MailboxWireOriginalData, MailboxWireRefusal,
    MailboxWireReportReceiptData, MailboxWireReportState, MailboxWireRequest,
    MailboxWireRequestParts, MAX_MAILBOX_WIRE_METADATA_JSON_BYTES,
    MAX_MAILBOX_WIRE_ORIGINAL_JSON_BYTES, MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES,
    PREPARED_MAILBOX_WIRE_VERSION,
};
pub use mailbox_worker_config::{
    HeldMailboxWorkerConfig, MailboxWorkerConfig, MAX_MAILBOX_WORKER_CONFIG_BYTES,
};

pub use channel::{
    compute_cert_proof, compute_rotate_proof, fresh_proof_nonce, AckResponse, AmbiguousAttempt,
    ChannelError, ChannelTimeouts, ChannelVersionRange, Directive, EventReceipt, HandshakeRequest,
    HandshakeResponse, HeartbeatResponse, KnownEvent, NodeChannel, NodeEnrollResponse,
    PollResponse, ProofCoverage, ReplayCommand, ResultRefusal, RotateRequest, RotateResponse,
    CHANNEL_VERSION,
};
pub use channel::{
    MailboxExchangeError, MailboxOriginalReceive, PreparedMailboxExchange, PreparedMailboxRequest,
};
pub use guest_adapter::{
    GuestFixtureRun, GuestFixtureStartControl, GuestFixtureStartError, GuestFixtureStartExecution,
    GuestFixtureStartResult, GUEST_FIXTURE_PROFILE,
};
pub use guest_adapter::{
    GuestTaskStartControl, GuestTaskStartError, GuestTaskStartExecution, GuestTaskStartResult,
};
pub use guest_task::{
    GuestTaskAnswer, GuestTaskContextRun, GuestTaskRun, GUEST_TASK_PROFILE, MAX_TASK_ANSWER_BYTES,
    MAX_TASK_COMMAND_BYTES, MAX_TASK_OBJECTIVE_BYTES, MAX_TASK_PAYLOAD_BYTES, MAX_TASK_ROLE_BYTES,
    MAX_TASK_SUBJECT_BYTES,
};
pub use identity::{decode_identity_hex, load_workload_identity, persist_workload_identity};
pub use journal::{AttemptInspection, CommandInspection, OperationInspection};
pub use journal::{
    AttemptSummary, ClockCorrection, CommandInput, CommandRecorded, EventSummary,
    HostBudgetClosure, HostBudgetError, HostBudgetLimits, HostBudgetScope, HostCallEvent,
    HostCallFact, HostCallHold, HostCallUsage, HostMeasuredUsage, HostTurnAccounting,
    HostTurnFinalization, HostTurnOutcome, Journal, JournalCounts, JournalError, JournalHealth,
    MailboxAttemptSnapshot, MailboxAttemptTransition, MailboxBudgetError, MailboxBudgetRefusal,
    MailboxClaimContext, MailboxClaimSnapshot, MailboxCommandSnapshot, MailboxHostCallHold,
    MailboxJournalError, MailboxLocalHold, MailboxLocalRoot, MailboxPendingReports,
    MailboxRecorded, MailboxReportAcceptance, MailboxReportAcceptanceState,
    MailboxReportDeliveryReceipt, MailboxReportDisposition, MailboxSavedReport,
    MailboxTransportReceipt, OperationRecorded, ProvenStatus, RecoveryReport, ResultEvent,
    TransitionRow, WorkItem, DURABILITY_JOURNAL_MODE, DURABILITY_SYNCHRONOUS,
    MAILBOX_JOURNAL_CHANNEL_VERSION,
};
pub use node::{
    ActiveGuestContextTask, ActiveGuestTask, ActiveHostTurn, DispatchedHostCall, EventDelivery,
    FinishingHostTurn, GuestContextTaskAttachError, GuestContextTaskAttachment,
    GuestFixtureAttachError, GuestFixtureAttachment, GuestFixturePhase, GuestTaskAttachment,
    GuestTaskContextError, GuestTaskContextPrepareError, GuestTaskPhase, GuestTaskPrepareError,
    HostCallDispatchError, HostTurnFinishError, HostTurnResolutionError, HostTurnStartError,
    HostTurnUncertaintyError, Node, NodeError, NodeState, PendingHostCall,
    PreparedGuestContextTask, PreparedGuestTask, PreparedHostTurn, UncertainHostTurn,
};
pub use node::{ClosedMailboxOriginal, MailboxBeforeDispatchReason, MailboxCloseError};
pub use node::{MailboxClaimError, MailboxClaimProgress};
pub use node::{
    MailboxDeliveryError, MailboxDeliveryProgress, MailboxRetainError, MailboxRetainRefusal,
    RetainedMailboxOriginal,
};
pub use node::{
    MailboxHostAttachError, MailboxHostAttachment, MailboxHostCallLocalIntent,
    MailboxHostCallPhase, MailboxHostError, MailboxHostLocalIntent, MailboxHostLocalPhase,
    MailboxHostStartupCleanupPhase, MailboxHostStartupPhase, MailboxStartupCallData,
    MailboxStartupReadyData, PendingMailboxHostCall, PreparedMailboxHostStartup,
    PreparedSystemMailboxHostStartup,
};
#[cfg(unix)]
pub use node::{
    MailboxHostChannelPhase, MailboxHostEnvironmentPhase, MailboxHostSourcesPhase,
    PreparedMailboxHostChannel, PreparedMailboxHostEnvironment, PreparedMailboxHostSources,
};
#[cfg(unix)]
pub use node::{
    MailboxHostChildPhase, MailboxHostClockPhase, MailboxHostExecutionPhase, MailboxHostInputPhase,
    MailboxHostLaunchPhase, MailboxHostReadyPhase, PreparedMailboxHostChild,
    PreparedMailboxHostClock, PreparedMailboxHostExecutionPublication, PreparedMailboxHostInput,
    PreparedMailboxHostLaunch, PreparedMailboxHostReady,
};
pub use node::{
    MailboxInspectionError, MailboxLiveStage, MailboxOriginalHistory, MailboxOriginalObservation,
};
pub use node::{MailboxPreparationError, PreparedMailboxOriginal};
pub use node::{
    MailboxReportDeliveryError, MailboxReportDeliveryPage, MailboxReportDeliveryProgress,
};
pub use supervisor::{
    execute_attempt, execute_attempt_emitting, execute_attempt_reporting, prepare_guest_fixture,
    prepare_guest_task, ExecutionReport, FailureEventBuilder, LocalBudget, ResultEventBuilder,
    SupervisorError, TerminalEventBuilders, MAX_OUTPUT_BYTES,
};
pub use worker::{reconcile_backoff, Worker, WorkerError};

#[cfg(unix)]
pub use supervisor::{
    prepare_guest_actions_fixture_sdk, prepare_guest_context_task_sdk, prepare_guest_fixture_sdk,
    prepare_guest_system_context_task_sdk, prepare_guest_system_task_sdk, prepare_guest_task_sdk,
};

#[cfg(unix)]
pub use guest_adapter::{
    GuestContextTaskWorkCustody, GuestContextTaskWorkExecution, GuestContextTaskWorkResult,
    GuestSystemContextTaskWorkCustody, GuestSystemContextTaskWorkExecution,
    GuestSystemContextTaskWorkResult, GuestSystemTaskWorkCustody, GuestSystemTaskWorkExecution,
    GuestSystemTaskWorkResult, GuestTaskWorkControl, GuestTaskWorkCustody, GuestTaskWorkError,
    GuestTaskWorkExecution, GuestTaskWorkPhase, GuestTaskWorkResult,
};
#[cfg(unix)]
pub use guest_adapter::{
    GuestContextTaskWorkerConfig, GuestSystemContextTaskWorkerConfig, GuestSystemTaskWorkerConfig,
    GuestTaskWorkerConfig, HeldGuestContextTaskWorkerConfig,
    HeldGuestSystemContextTaskWorkerConfig, HeldGuestSystemTaskWorkerConfig,
    HeldGuestTaskWorkerConfig, MAX_TASK_WORKER_CONFIG_BYTES,
};
#[cfg(unix)]
pub use guest_adapter::{
    GuestFixtureAdapter, GuestFixturePreparationControl, GuestFixturePreparationCustody,
    GuestFixturePreparationError, GuestFixturePreparationExecution, GuestFixturePreparationReady,
    GuestFixturePreparationResult, GuestFixtureSdkExecution, GuestFixtureSdkPrepareError,
    GuestFixtureSerialControl, GuestFixtureSerialCustody, GuestFixtureSerialError,
    GuestFixtureSerialExecution, GuestFixtureSerialObservation, GuestFixtureSerialResult,
    GuestFixtureSerialSpawnError,
};
#[cfg(unix)]
pub use guest_adapter::{
    GuestSystemTaskAdapter, GuestSystemTaskFinishError, GuestSystemTaskSdkExecution,
    GuestSystemTaskSdkPrepareError, GuestSystemTaskSerialControl, GuestSystemTaskSerialCustody,
    GuestSystemTaskSerialError, GuestSystemTaskSerialExecution, GuestSystemTaskSerialObservation,
    GuestSystemTaskSerialResult, GuestSystemTaskSerialSpawnError, GuestTaskAdapter,
    GuestTaskFinishError, GuestTaskPreparationControl, GuestTaskPreparationCustody,
    GuestTaskPreparationError, GuestTaskPreparationExecution, GuestTaskPreparationReady,
    GuestTaskPreparationResult, GuestTaskSdkExecution, GuestTaskSdkPrepareError,
    GuestTaskSerialControl, GuestTaskSerialCustody, GuestTaskSerialError, GuestTaskSerialExecution,
    GuestTaskSerialObservation, GuestTaskSerialResult, GuestTaskSerialSpawnError,
};

#[cfg(unix)]
pub use node::{
    HostCallControl, HostControlCreateError, HostControlReady, HostFixtureConfig,
    HostFixturePrepareError, HostSystemSourceConfig, PreparedHostFixture,
    SystemSourceWorkerSources, HOST_CONTROL_FRAME_BYTES,
};

#[cfg(unix)]
pub use node::{
    HostFixtureCompletion, HostFixtureProcessError, HostFixtureWorker, StoppedHostFixture,
};

#[cfg(unix)]
pub use node::{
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
