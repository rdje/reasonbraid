//! # reasonbraid-core
//!
//! Domain types shared by the control plane, node, adapters and clients: branded
//! identifiers, command/event envelopes, authority and budget records, workload
//! messages, and deterministic lifecycle transitions.
//!
//! # Identifiers and wire representations
//!
//! [`Id`] brands a [`uuid::Uuid`] with an identifier kind. `Id::new` creates a
//! UUIDv7; explicit constructors can wrap an existing UUID. Each kind has its own
//! prefix-checked wire representation. A stored tenant identifier round-trips as
//! the same type and is refused as a thread identifier:
//!
//! ```
//! use reasonbraid_core::{TenantId, ThreadId};
//!
//! let tenant = TenantId::new();
//! let stored = tenant.to_string();
//! assert_eq!(stored.parse::<TenantId>().unwrap(), tenant);
//! assert!(stored.parse::<ThreadId>().is_err());
//! ```
//!
//! Identifier kinds also stay distinct at compile time:
//!
//! ```compile_fail
//! use reasonbraid_core::{TenantId, ThreadId};
//!
//! let tenant: TenantId = ThreadId::new();
//! ```
//!
//! # Commands, authority and budgets
//!
//! Clients describe intent with [`CommandEnvelope`]; committed history uses
//! [`CommittedEvent`]. Authority records include [`EnrollmentAuthorityBoundary`],
//! [`AuthorityGrant`] and [`AuthorizationDecisionRecord`]. [`BudgetDimensions`]
//! and [`ReservationReference`] describe bounded reservations carried by the
//! workload contracts. Their wire and operational contracts are documented in
//! `docs/book/src/authority.md` and `docs/book/src/budget.md`.
//!
//! # Lifecycles and errors
//!
//! [`ThreadState`], [`ParticipationState`] and [`ProviderAttemptState`] expose
//! fallible, deterministic transitions. [`KnownReasonCode`], [`ReasonCode`] and
//! [`DomainError`] carry typed reasons while preserving unknown wire codes.
//! [`schema_window`] describes the supported compatibility window.
//!
//! # Optional test support
//!
//! The `test-support` feature enables `fixture::Fixture`. Its directory is cleaned
//! on ordinary drop unless explicitly retained, and preserved during panic
//! unwinding. It uses [`repository_root`] to keep fixtures inside the checkout.
//! The module is absent from the default library reference.
//!
//! Representation and transition records:
//! `docs/decisions/2026-09-06_id-representation.md`,
//! `docs/decisions/2026-09-06_envelope-representation.md` and
//! `docs/decisions/2026-09-06_state-transitions.md`.

mod authority;
mod budget;
mod envelope;
mod error;
mod extensions;
// Test-only: the fixture guard is compiled for this crate's own unit tests and
// for any crate that asks for `test-support` from its dev-dependencies. It is
// absent from every release build, which is the point of the feature.
#[cfg(any(test, feature = "test-support"))]
pub mod fixture;
mod id;
mod mailbox;
mod paths;
mod retry;
pub mod schema_window;
mod state;
mod utc_timestamp;
mod work;
mod work_v7;
mod work_v8;
mod workload;

pub use utc_timestamp::{InvalidUtcTimestamp, UtcTimestamp};

pub use authority::{
    action_covered, actor_handle_for_subject, boundary_active_at, delegation_scope_is_subset,
    grant_active_at, grant_exceeds_boundary, object_only, policy_digest, ActionClass,
    AdministrativeEffectRecord, AdministrativeOperation, AdministrativeOutcome,
    AdministrativeReason, AdministrativeRefusal, AdministrativeTargetId, AdministrativeTextError,
    Audience, AuthorityGrant, AuthorizationDecisionRecord, AuthorizationEvaluation, AutoBounds,
    BoundaryStatus, BoundaryViolation, CacheVerdict, CachedDecision, CachedDecisionKind, Decision,
    DelegationConstraints, EnrollmentAuthorityBoundary, FailMode, GrantAction, GrantCondition,
    GrantStatus, GrantSubject, ResourceTarget, RiskClass, TargetSelector, TenantAdminInspection,
    UnknownAuthorityName, CACHED_ALLOW_TTL_SECONDS,
};
pub use budget::{BudgetDimensions, BudgetError, ReservationReference};
pub use envelope::{
    AuthorityContext, ClientContext, CommandEnvelope, CommittedEvent, PREVIOUS_PROTOCOL_VERSION,
    PROTOCOL_VERSION,
};
pub use error::{DomainError, KnownReasonCode, ReasonCode, Retryability};
pub use extensions::{
    Extensions, ExtensionsError, EXTENSION_KEY_PATTERN, MAX_EXTENSIONS_BYTES, MAX_EXTENSION_KEYS,
    MAX_EXTENSION_KEY_BYTES,
};
pub use id::{
    ActorPrincipal, ActorPrincipalId, AgentIncarnation, AgentIncarnationId, AgentRole, AgentRoleId,
    AuthorizationRecord, AuthorizationRecordId, Correlation, CorrelationId, Event, EventId, Host,
    HostId, HumanPrincipal, HumanPrincipalId, Id, IdKind, IdParseError, MailboxCall, MailboxCallId,
    MailboxCommand, MailboxCommandId, MailboxReservation, MailboxReservationId, NodeId,
    NodeInstance, ProviderAttempt, ProviderAttemptId, Request, RequestId, Run, RunId, Tenant,
    TenantId, Thread, ThreadId,
};
pub use mailbox::{
    MailboxAccountingDecision, MailboxBody, MailboxCommandData, MailboxCommandError,
    MailboxCommandParts, MailboxDataError, MailboxFailureReason, MailboxHandlingState,
    MailboxHandlingTransition, MailboxInputMessage, MailboxJsonError, MailboxLimitError,
    MailboxLimits, MailboxLimitsParts, MailboxMessageKind, MailboxMessageParts, MailboxMessageRef,
    MailboxNoReplyReason, MailboxNonpublishableReason, MailboxOutcome, MailboxReport,
    MailboxReservationParts, MailboxResources, MailboxRootParts, MailboxUnknownReason,
    MailboxUsage, MAX_MAILBOX_BODY_BYTES, MAX_MAILBOX_COMMAND_JSON_BYTES,
    MAX_MAILBOX_REFERENCE_BYTES, MAX_MAILBOX_REPORT_JSON_BYTES,
};
pub use paths::repository_root;
pub use retry::{
    retry_decision, RetryVerdict, MAX_DISPATCH_ATTEMPTS, RETRY_REQUIRES_AUTHORIZATION,
};
pub use state::{
    ParticipationState, ParticipationTransition, ProviderAttemptState, ProviderAttemptTransition,
    ThreadState, ThreadTransition, TransitionError, UnknownProviderAttemptState,
};
pub use work::{WorkDeadLettered, WorkItem, WorkKind, WorkReport, WorkResult, WorkUsage};
pub use work_v7::{WorkFailure, WorkReportV7, WorkResultV7, WorkUsageV7};
pub use work_v8::{WorkFailureV8, WorkReportV8, WorkResultV8, WorkUsageV8};
pub use workload::LEAF_ROTATE_REMAINING_SECS;
