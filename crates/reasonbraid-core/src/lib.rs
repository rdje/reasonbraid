//! # reasonbraid-core
//!
//! The ReasonBraid domain-model crate (`KICKOFF.md` §3): strong identifiers,
//! command/event envelopes, and the minimal thread/participation/provider-attempt
//! state machines.
//!
//! At this point (WP1) the strong identifiers, the command/event envelopes, and the
//! minimal state machines are implemented. This is the first real crate in the
//! repository.
//!
//! # Strong identifiers
//!
//! Every identifier is a branded newtype over a UUIDv7 ([`uuid::Uuid`]). Distinct
//! identifier families are distinct Rust types and serialize to distinct,
//! prefix-checked wire forms, so a tenant ID can never be mistaken for a thread ID
//! in code or on the wire. See [`id`] and
//! `docs/decisions/2026-09-06_id-representation.md`.
//!
//! # Envelopes
//!
//! Clients submit intent through [`CommandEnvelope`]; the server commits authoritative
//! [`CommittedEvent`]s. See [`envelope`] and
//! `docs/decisions/2026-09-06_envelope-representation.md`.
//!
//! # State machines
//!
//! [`ThreadState`], [`ParticipationState`], and [`ProviderAttemptState`] are minimal
//! orthogonal lifecycles whose only operation is a fallible, deterministic `apply`.
//! See [`state`] and `docs/decisions/2026-09-06_state-transitions.md`.
//!
//! # Errors and reason codes
//!
//! [`KnownReasonCode`] is the stable §9.8 registry, [`ReasonCode`] preserves unknown
//! codes, and [`DomainError`] is the typed, machine-actionable error. See [`error`] and
//! `docs/decisions/2026-09-06_reason-codes.md`.
//!
//! # Test fixtures
//!
//! [`fixture::Fixture`] is a generated fixture directory that removes itself when
//! its test PASSES and retains itself — with everything in it — when the test is
//! unwinding from a panic. It lives here because it needs [`repository_root`], and
//! it is behind the `test-support` feature so it reaches every suite and ships in
//! no release build (`SIGNOFF-REPAIR.11.2.1.3.2.2`).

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
mod paths;
mod retry;
pub mod schema_window;
mod state;
mod work;
mod workload;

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
    HostId, HumanPrincipal, HumanPrincipalId, Id, IdKind, IdParseError, NodeId, NodeInstance,
    ProviderAttempt, ProviderAttemptId, Request, RequestId, Run, RunId, Tenant, TenantId, Thread,
    ThreadId,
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
pub use workload::LEAF_ROTATE_REMAINING_SECS;
