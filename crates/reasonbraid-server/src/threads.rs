//! The thread command domain for the WP6 control API (`PHASE-0.6.1`).
//!
//! # What this module owns
//!
//! The operation catalogue the CLI drives — `thread.create`, `thread.invite`,
//! `thread.contribute`, `thread.challenge`, `thread.revise`, `thread.close` — with
//! typed, `deny_unknown_fields` bodies, a minimal [`ThreadProjection`] stored in
//! `aggregate_state.state`, and deterministic validation against the core state
//! machines (`reasonbraid_core::state`). The HTTP layer (`crate::api`) resolves the
//! actor, authorizes, and commits; this module decides WHAT a command means and
//! whether the aggregate accepts it.
//!
//! # Dev-profile rules (recorded in `docs/decisions/2026-09-06_control-api-cli.md`)
//!
//! - **Challenge and revise are `thread_contribute` grants** — the WP5 action registry
//!   stays frozen; the three content verbs differ in message kind and event type, not
//!   in authority (`THREAD-004`: typed messages/contributions).
//! - **Auto-accept on first contribution** — `invited → accepted` when the invited
//!   role first contributes; the demo has no explicit accept verb.
//! - **Close folds `open → closing → closed`** into one command: both core-machine
//!   edges are validated, one `thread.closed` event records the terminal state.
//! - **The creator is a participant** from creation, so the organizer can contribute
//!   and challenge.
//! - **Content verbs require the thread to be `open`** and the actor to be a
//!   participant in `invited` or `accepted` state.
//!
//! # The projection
//!
//! The projection keeps only what validation and inspection need (state,
//! participants, counters, close reason, ceiling id, budget); the event log carries
//! the full content. `inspect` reconstructs the timeline from the log — never from
//! SQLite/psql surgery (the `.6.1` acceptance).

use std::collections::{BTreeMap, BTreeSet};

use reasonbraid_core::{
    AgentRoleId, BudgetDimensions, EventId, ParticipationState, TenantId, ThreadId, ThreadState,
    ThreadTransition, TransitionError, UtcTimestamp,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Postgres;

use crate::charters::DecisionRule;
use crate::decisions::{BallotChoice, Tally};

pub const AGGREGATE_TYPE: &str = "thread";

/// Operation names (the `CommandEnvelope.operation` values this module accepts).
/// For each citation, the index of the FIRST citation naming the same §12.1
/// reference — its `(uri, digest)` PAIR (`SIGNOFF-REPAIR.11.14.3.7`).
///
/// A citation whose answer is its own index is registered; every other one
/// reuses the `resource_id` that first registration returned. ⭐ De-duplicating
/// the WORK is derived rather than chosen: a reference's identity is that pair
/// (`.11.14.3.2`), so a repeat can only fetch back the row the first citation
/// just wrote.
///
/// ⛔ The RECORD is not de-duplicated, and this function is why that is
/// structural: it returns one answer per citation, so the caller emits one
/// `RegisteredEvidenceRef` per citation, in order, with its own note.
///
/// ⚠️ Keyed on the PAIR, never on the locator. One locator at two digests is two
/// references (§12.6's changed page), so collapsing them here would erase the
/// distinction `.11.14.3.2` exists to keep.
///
/// It is a free function so it can be falsified directly. The live control can
/// see the O(n) over DISTINCT citations, but nothing the product exposes reveals
/// how many times the store was reached for a repeated one — the row count is 1
/// either way, because the pair replay already returns the existing row. A
/// PostgreSQL scan-counter instrument was tried and discarded: it read the same
/// value with and without the de-duplication, so its assertion could not fail.
fn first_citation_of_each_pair(citations: &[EvidenceRef]) -> Vec<usize> {
    let mut first: std::collections::HashMap<(&str, Option<&str>), usize> =
        std::collections::HashMap::with_capacity(citations.len());
    citations
        .iter()
        .enumerate()
        .map(|(index, citation)| {
            let pair = (citation.uri.as_str(), citation.digest.as_deref());
            *first.entry(pair).or_insert(index)
        })
        .collect()
}

pub const OP_CREATE: &str = "thread.create";
pub const OP_INVITE: &str = "thread.invite";
pub const OP_CONTRIBUTE: &str = "thread.contribute";
pub const OP_CHALLENGE: &str = "thread.challenge";
pub const OP_REVISE: &str = "thread.revise";
pub const OP_CLOSE: &str = "thread.close";
pub const OP_CANCEL: &str = "thread.cancel";
pub const OP_ACCEPT_INVITATION: &str = "thread.accept_invitation";
pub const OP_DECLINE_INVITATION: &str = "thread.decline_invitation";
pub const OP_REMOVE_PARTICIPANT: &str = "thread.remove_participant";
pub const OP_JOIN: &str = "thread.join";
pub const OP_ADVANCE_ROUND: &str = "thread.advance_round";

/// The event types committed for the operations above.
pub const EVENT_CREATED: &str = "thread.created";
pub const EVENT_INVITED: &str = "thread.participant_invited";
pub const EVENT_CONTRIBUTED: &str = "thread.contribution_submitted";
pub const EVENT_CHALLENGED: &str = "thread.challenge_posted";
pub const EVENT_REVISED: &str = "thread.revision_submitted";
pub const EVENT_CLOSED: &str = "thread.closed";
pub const EVENT_CANCELLED: &str = "thread.cancelled";
pub const EVENT_INVITATION_ACCEPTED: &str = "thread.invitation_accepted";
pub const EVENT_INVITATION_DECLINED: &str = "thread.invitation_declined";
pub const EVENT_PARTICIPANT_REMOVED: &str = "thread.participant_removed";
pub const EVENT_JOINED: &str = "thread.participant_joined";
pub const EVENT_ROUND_ADVANCED: &str = "thread.round_advanced";

/// The thread-work kinds an inbox payload carries (`PHASE-0.6.2`): an invitation
/// dispatches a `contribute` work item to the invited role's node; a challenge of a
/// role's contribution dispatches a `revise` work item to that role's node. The
/// node's journal treats exactly these kinds as thread work.
pub const WORK_CONTRIBUTE: &str = reasonbraid_core::WorkKind::Contribute.as_str();
pub const WORK_REVISE: &str = reasonbraid_core::WorkKind::Revise.as_str();

/// The reservation dimensions one work item requests (a single provider call with
/// a modest token and wall-clock allowance — covered by [`DEFAULT_BUDGET`]).
pub const WORK_RESERVATION: BudgetDimensions = BudgetDimensions {
    calls: Some(1),
    input_tokens: Some(2_000),
    output_tokens: Some(2_000),
    wall_clock_seconds: Some(120),
};

/// The dev-profile default thread budget when a create body names none: every
/// dimension metered (the fail-closed `BudgetDimensions::covers` refuses requests for
/// dimensions a ceiling does not meter).
pub const DEFAULT_BUDGET: BudgetDimensions = BudgetDimensions {
    calls: Some(10),
    input_tokens: Some(10_000),
    output_tokens: Some(10_000),
    wall_clock_seconds: Some(600),
};

// ── Operation bodies (client-supplied intent) ────────────────────────────────────

// Leaves: .1.4.3, SIGNOFF-REPAIR.11.74.1.
/// Thread classification (`ROADMAP.md` §3.2's scope fields, the dev registry):
/// `general` is the default; `confidential` marks a thread whose provider use and
/// retention are restricted. Two controls act on it: work on a `confidential`
/// thread is not dispatched to a node unless the deployment registers an evaluator
/// qualified for it, and none is registered (ADR-034); and a tenant holding a
/// `confidential` thread cannot be exported. Nothing else reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    #[default]
    General,
    Confidential,
}

impl Classification {
    /// The wire name (the snake_case registry form).
    pub fn as_str(self) -> &'static str {
        match self {
            Classification::General => "general",
            Classification::Confidential => "confidential",
        }
    }

    /// The evaluator-access control (`.1.4.3`, the `.1.4.1` contract):
    /// whether the deployment's evaluator registry qualifies a profile for
    /// THIS classification. The dev registry qualifies its built-ins for
    /// `general` only — `confidential` has NO qualified evaluator, so the
    /// dispatch is the typed refusal (ADR-034: a classification without the
    /// controls is never a silent general). A future confidential-qualified
    /// profile flips this arm by joining the registry.
    pub fn has_qualified_evaluator(self) -> bool {
        matches!(self, Classification::General)
    }
}

// Leaves: .1.3.2.
/// Participant rules (`ROADMAP.md` §20.3: explicit participants first): explicit
/// invites on by default, join requests off by default. A thread that turns join
/// requests on admits a role that asks through `thread.join`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParticipantRules {
    #[serde(default = "default_true")]
    pub allow_explicit_invites: bool,
    #[serde(default)]
    pub allow_join_requests: bool,
}

fn default_true() -> bool {
    true
}

fn default_workflow_steps() -> Vec<String> {
    vec![
        "solicit".to_owned(),
        "synthesize".to_owned(),
        "decide".to_owned(),
    ]
}

impl Default for ParticipantRules {
    fn default() -> Self {
        ParticipantRules {
            allow_explicit_invites: true,
            allow_join_requests: false,
        }
    }
}

/// `thread.create` body: the tenant the thread belongs to, the subject/objective,
/// and the optional budget, classification, workflow profile, and participant
/// rules. The thread id itself is server-assigned.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateBody {
    pub tenant_id: TenantId,
    pub subject: String,
    pub objective: String,
    #[serde(default)]
    pub budget: Option<BudgetSpec>,
    #[serde(default)]
    pub classification: Option<Classification>,
    /// The validated workflow-profile reference (ADR-016: the id of a
    /// registered profile — the unknown id is the typed refusal at the
    /// create boundary).
    #[serde(default)]
    pub workflow_profile: Option<String>,
    // Leaves: .5.2.
    /// The routing case class (ADR-031): a submitted input the create boundary
    /// routes through the rule table ONLY when no explicit profile is named — the
    /// explicit profile always outranks the rule.
    #[serde(default)]
    pub routing_class: Option<String>,
    #[serde(default)]
    pub participant_rules: Option<ParticipantRules>,
    // Leaves: SIGNOFF-REPAIR.8.1.1.2.
    /// The rule the thread is decided under (ROADMAP §3.2 + §13.3). Typed, so a
    /// name outside §13.3's seven families is the deserialization refusal; the
    /// create boundary then refuses a family nothing can evaluate, and the command
    /// transaction checks the tenant's charter after authorization. Absent → the
    /// thread declares no rule and its close stays caller-asserted, visibly
    /// (`docs/decisions/2026-09-22_a-counted-rule-derives-its-outcome-and-a-rule-it-cannot-count-is-refused.md`
    /// §6).
    #[serde(default)]
    pub decision_rule: Option<DecisionRule>,
    // Leaves: SIGNOFF-REPAIR.11.4.7.2.1.2.2.
    /// What the thread is expected to produce (ROADMAP §26 step 2 names it beside
    /// the objective). Free text, read by the human who closes the thread and shown
    /// beside the stop reason; nothing evaluates it. Optional: an advisory thread
    /// has no artifact. Refused before authorization when blank, longer than 2,000
    /// characters, or holding a control character other than a newline or a tab.
    #[serde(default)]
    pub expected_artifact: Option<String>,
    /// The causation lineage of an AUTONOMOUS initiation
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.1`). Server-set only: `skip` means no
    /// request body can supply it, so a human create can never claim a place in
    /// an autonomous chain. `POST /v1/threads/auto` sets it after
    /// [`auto_lineage`] has checked depth and cycles.
    #[serde(skip)]
    pub lineage: Option<AutoLineage>,
}

/// The deepest chain of autonomous initiations a thread may sit at (ROADMAP
/// §3.2 *recursion depth*, §14.1 *autonomous child threads and recursion
/// depth*, §10.7 *maximum autonomous depth*). A human-created thread is depth 0;
/// a thread a role initiates is one deeper than the thread that caused it, or 1
/// when it names no cause. ⚠️ A dev-profile constant: §14.1 makes it a budget
/// dimension, so a tenant profile will own the number when profiles exist.
pub const MAX_AUTONOMOUS_DEPTH: u32 = 3;

/// Where an autonomous initiation sits: the thread that caused it, its depth,
/// and every role that auto-initiated along the chain, this one included.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AutoLineage {
    pub caused_by: Option<ThreadId>,
    pub depth: u32,
    pub initiators: Vec<String>,
    /// The grant that admitted the initiation
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.3`), set by the handler once it is
    /// known; the thread carries it so a call opened on it later can read the
    /// grant's audience bound.
    pub initiating_grant: Option<String>,
}

/// Why an autonomous initiation was refused its place in a chain.
#[derive(Debug, Clone, PartialEq)]
pub enum LineageRefusal {
    /// The role names as its cause a thread it does not participate in.
    NotAParticipant,
    /// The role already auto-initiated a thread on this chain (§10.7 *cycle
    /// detection for agent-initiated calls*).
    Cycle { role: String },
    /// The chain would exceed the ceiling in force: the grant's `max_depth`
    /// when it declares one, else [`MAX_AUTONOMOUS_DEPTH`].
    TooDeep { depth: u32, ceiling: u32 },
}

impl std::fmt::Display for LineageRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAParticipant => write!(
                f,
                "the role names as its cause a thread it has not accepted participation in"
            ),
            Self::Cycle { role } => write!(
                f,
                "autonomous initiation cycle: `{role}` already initiated a thread on this causation \
                 chain"
            ),
            Self::TooDeep { depth, ceiling } => write!(
                f,
                "autonomous initiation depth {depth} exceeds the maximum of {ceiling}"
            ),
        }
    }
}

/// The lineage of an autonomous initiation by `role`, caused by `parent` (the
/// thread's id and projection) or by nothing it declares. Pure, so every
/// refusal is decided from stored facts before anything is written.
///
/// ⚠️ **Causation is DECLARED.** A role that names no cause starts a new chain
/// at depth 1, and nothing here can tell a spontaneous wake from an omitted
/// cause. What is enforced is that a DECLARED cause is honest: the role must
/// participate in it, and it cannot rejoin its own chain or grow it past the
/// limit. Bounding how often a role may start a chain is the rate gate
/// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.1`, the role's `initiator` quota).
///
/// `ceiling` is the deepest position this initiation may take: the admitting
/// grant's `max_depth` when it declares one, else [`MAX_AUTONOMOUS_DEPTH`]
/// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.2`). Issuance refuses a grant above the
/// site constant, so the ceiling never exceeds it; a chain-starting initiation
/// sits at depth 1, and a ceiling of 1 admits only those.
pub fn auto_lineage(
    role: &str,
    parent: Option<(&ThreadId, &ThreadProjection)>,
    ceiling: u32,
) -> Result<AutoLineage, LineageRefusal> {
    let Some((parent_id, parent)) = parent else {
        return Ok(AutoLineage {
            caused_by: None,
            depth: 1,
            initiators: vec![role.to_owned()],
            initiating_grant: None,
        });
    };
    if parent.participants.get(role) != Some(&ParticipationState::Accepted) {
        return Err(LineageRefusal::NotAParticipant);
    }
    if parent.autonomous_initiators.iter().any(|r| r == role) {
        return Err(LineageRefusal::Cycle {
            role: role.to_owned(),
        });
    }
    let depth = parent.autonomous_depth + 1;
    if depth > ceiling {
        return Err(LineageRefusal::TooDeep { depth, ceiling });
    }
    let mut initiators = parent.autonomous_initiators.clone();
    initiators.push(role.to_owned());
    Ok(AutoLineage {
        caused_by: Some(*parent_id),
        depth,
        initiators,
        initiating_grant: None,
    })
}

/// The longest expected-artifact description a thread accepts, in characters.
pub const EXPECTED_ARTIFACT_MAX_CHARS: usize = 2000;

/// The create boundary's check on a declared expected artifact: a value that is
/// present says something. ⛔ A blank one is refused rather than stored, since a
/// stored blank would read as *this thread was asked to produce nothing* when
/// the caller only sent an empty field — and absence already says "none".
/// Control characters other than newline and tab are refused, because the value
/// is printed verbatim in the CLI and the console.
pub fn validate_expected_artifact(value: &str) -> Result<(), ThreadError> {
    if value.trim().is_empty() {
        return Err(ThreadError::InvalidCommand(
            "`expected_artifact` is blank; omit it when the thread has no artifact".to_owned(),
        ));
    }
    let chars = value.chars().count();
    if chars > EXPECTED_ARTIFACT_MAX_CHARS {
        return Err(ThreadError::InvalidCommand(format!(
            "`expected_artifact` is {chars} characters; at most {EXPECTED_ARTIFACT_MAX_CHARS}"
        )));
    }
    if value
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(ThreadError::InvalidCommand(
            "`expected_artifact` contains a control character".to_owned(),
        ));
    }
    Ok(())
}

/// The rule a thread was created under, as the charter answered for it: the
/// family, its threshold when it has one, and the content address of the
/// charter that allowed it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredRule {
    pub rule: DecisionRule,
    pub threshold: Option<f64>,
    pub charter_digest: String,
}

/// The create boundary's PURE checks on a declared rule — the ones that need no
/// tenant data, so they run before authorization and reveal nothing.
///
/// ⛔ A family nothing can evaluate is refused rather than accepted and then
/// closed on the closer's word, which would be the declared-but-unread rule
/// `.11.4.7.2.1.2` decision 2 forbids. ⛔ A counted family on a profile with no
/// `vote` step could only ever count an empty ballot box.
pub fn validate_declared_rule(rule: DecisionRule, steps: &[String]) -> Result<(), ThreadError> {
    match crate::decisions::evaluation(rule) {
        crate::decisions::Evaluation::Uncountable => Err(ThreadError::InvalidCommand(format!(
            "the decision rule `{}` has no bar the server can evaluate yet \
             (SIGNOFF-REPAIR.8.1.1.4.1), so a thread cannot be decided under it",
            rule.as_str()
        ))),
        crate::decisions::Evaluation::Counted if !steps.iter().any(|s| s == "vote") => {
            Err(ThreadError::InvalidCommand(format!(
                "the decision rule `{}` is counted from ballots, and this workflow profile has \
                 no `vote` step to cast them in",
                rule.as_str()
            )))
        }
        _ => Ok(()),
    }
}

/// A budget specification for a new thread; an unspecified dimension takes the
/// default: 10 calls, 10,000 input tokens, 10,000 output tokens and 600 seconds of
/// wall clock.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BudgetSpec {
    #[serde(default)]
    pub calls: Option<u64>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub wall_clock_seconds: Option<u64>,
}

/// `thread.invite` body: the target tenant + thread scope and the invited agent role.
/// The longest invitation TTL (`SIGNOFF-REPAIR.11.39`): a year. A bound turns
/// the caller's integer into a policy instead of arithmetic that panics at
/// `TimeDelta::seconds` or at the addition.
pub const INVITATION_TTL_MAX_SECONDS: i64 = 365 * 24 * 60 * 60;

// Leaves: .1.3.1.
/// `expires_in_seconds` is the typed optional invitation TTL; `None` = the
/// invitation never expires — expiry is DERIVED from the recorded `expires_at` at
/// read/accept time, never swept.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InviteBody {
    pub tenant_id: TenantId,
    pub agent_role: String,
    #[serde(default)]
    pub expires_in_seconds: Option<i64>,
    // Leaves: SIGNOFF-REPAIR.11.4.7.2.1.3.1.
    /// The seat the role is invited to; absent → an ordinary participant.
    #[serde(default)]
    pub seat: Seat,
}

// Leaves: SIGNOFF-REPAIR.11.4.7.2.1.3.1.
/// A participant's seat (ROADMAP §13.5).
///
/// ⛔ A `moderator` is a participant RESTRICTED to ADR-030's five moderation kinds —
/// the closed vocabulary that already carries §13.5's permitted acts — and every
/// other verb is refused `unauthorized`. The seat adds no authority; it removes it
/// (`docs/decisions/2026-09-22_a-moderator-is-a-seat-restricted-to-the-moderation-vocabulary.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Seat {
    #[default]
    Participant,
    Moderator,
}

// Leaves: .1.3.1.
/// `thread.accept_invitation` body: the actor IS the invited role — the invitation
/// (a pending record naming this actor) is the acceptance capability; the scope
/// field rides like every other command body.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AcceptInvitationBody {
    pub tenant_id: TenantId,
}

// Leaves: .1.3.1.
/// `thread.decline_invitation` body: same shape as the accept — the invited role
/// refuses the pending offer.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclineInvitationBody {
    pub tenant_id: TenantId,
}

// Leaves: .1.3.2.
/// `thread.join` body: the actor is the joining role — a thread whose
/// `allow_join_requests` is on admits it as an ACCEPTED participant through the
/// self-request path (no invitation; the event records `via: "join_request"`).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JoinBody {
    pub tenant_id: TenantId,
}

// Leaves: .1.5.2.
/// `thread.advance_round` body: the scope only — the new round is SERVER-assigned
/// (current + 1); the client never names one.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AdvanceRoundBody {
    pub tenant_id: TenantId,
}

// Leaves: .1.3.1.
/// `thread.remove_participant` body: a tenant_admin revokes one participant
/// (invited or accepted) — `revoked` in the projection, the event names the removed
/// principal.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveParticipantBody {
    pub tenant_id: TenantId,
    pub participant: String,
}

// Leaves: PHASE-1.5.1, .11.14.3.2.
/// `thread.contribute` body: the scope and the contribution content. The structured
/// contribution kinds (`ROADMAP.md` §8.5's initial message kinds a CONTRIBUTION can
/// carry): `position` is the stated default — a contribution without a `kind` IS a
/// position. `evidence_reference` marks a contribution whose whole point is a
/// reference; ANY kind may carry `evidence_refs` alongside it, and every one of
/// them REGISTERS the §12.1 resource reference it names (ROADMAP §13.2 step 2).
/// Out-of-registry values are typed refusals (deny-unknown at the body boundary),
/// never silently stored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ContributionKind {
    #[default]
    Position,
    Claim,
    Assumption,
    EvidenceReference,
    // Leaves: .2.4.2.
    /// The evidence request — targets ONE claim digest of THIS thread (the
    /// `target_claim_digest` body field) and is NOT an acquisition (no budget, no
    /// resolver authority).
    EvidenceRequest,
    Question,
    Summary,
    // Leaves: .2.4.2.
    /// The adjudication verdict — the attributable record (`verdict` body field:
    /// the judged digest + the rule + the §13.4 outcome), legal on the `adjudicate`
    /// step only.
    Verdict,
    // Leaves: .11.14.3.1.
    /// The evidence assessment — the §12.7 record linking ONE claim of this thread
    /// to ONE snapshot this tenant cited, legal on the `assess` step only. This is
    /// the step's payload; before it existed, `assess` was a step two shipped
    /// profiles declared and nothing could execute on.
    Assessment,
    // Leaves: SIGNOFF-REPAIR.8.1.1.2.
    /// One electorate member's ballot under the thread's declared rule — legal on
    /// the `vote` step only, once per member. The close counts these; nobody
    /// asserts the count.
    Ballot,
    // Leaves: .3.2.
    /// The moderation kinds — the CLOSED vocabulary. A moderation action is a
    /// contribution, never a new authority: the capability-shaped fields
    /// (verdict/claims/evidence_refs/target) are refused on these kinds, so the
    /// §13.5 prohibitions hold by construction.
    Classify,
    RequestClarification,
    ProposeClose,
    DraftSummary,
    IdentifyUnanswered,
}

impl ContributionKind {
    /// Whether this kind is one of the ADR-030 moderation kinds (the closed
    /// set — the capability-shaped fields refuse on them).
    pub fn is_moderation_kind(&self) -> bool {
        matches!(
            self,
            ContributionKind::Classify
                | ContributionKind::RequestClarification
                | ContributionKind::ProposeClose
                | ContributionKind::DraftSummary
                | ContributionKind::IdentifyUnanswered
        )
    }
}

// Leaves: PHASE-1.5.1.
/// One evidence reference attached to a contribution: a URI, an optional expected
/// digest, and an optional human note. REFERENCES only — accepting a reference is
/// not a promise the core can resolve it, and acquisition stays Phase 4
/// (`ROADMAP.md` §3.7).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRef {
    pub uri: String,
    /// Absent fields are OMITTED on the wire (never serialized as `null`) — the
    /// event body carries only what the contributor stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One evidence reference as the EVENT records it (`.11.14.3.2`, ROADMAP §13.2
/// step 2): what the contributor stated, plus the §12.1 `resource_references`
/// row the citation registered.
///
/// ⛔ Serialize-only, and a separate type rather than an optional field on
/// [`EvidenceRef`]: `resource_id` is the SERVER's, and a `deny_unknown_fields`
/// INPUT type carrying it would have let a caller supply one — the same reason
/// ADR-029 keeps a claim's digest off the wire.
#[derive(Debug, Clone, Serialize)]
pub struct RegisteredEvidenceRef {
    pub uri: String,
    /// Absent fields stay OMITTED, exactly as [`EvidenceRef`] serializes them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The reference this citation resolves to. §13.2 registers it at step 2;
    /// step 6 acquires against it.
    pub resource_id: String,
}

// Leaves: .2.2.
/// `thread.contribute` body: the scope, the contribution content, the structured
/// kind (default `position`), the evidence references it cites, and (ADR-029) the
/// structured claims riding the contribution.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContributeBody {
    pub tenant_id: TenantId,
    pub content: String,
    #[serde(default)]
    pub kind: ContributionKind,
    #[serde(default)]
    pub evidence_refs: Vec<EvidenceRef>,
    /// The ADR-029 structured claims: the client submits the CONTENT only —
    /// the digest is computed server-side and never trusted from the wire.
    #[serde(default)]
    pub claims: Vec<ClaimInput>,
    // Leaves: .2.4.2.
    /// The evidence request's target — ONE claim digest of THIS thread. Legal only
    /// on an `evidence_request`-kind contribution.
    #[serde(default)]
    pub target_claim_digest: Option<String>,
    // Leaves: .2.4.2.
    /// The adjudication verdict — legal only on a `verdict`-kind contribution.
    #[serde(default)]
    pub verdict: Option<VerdictInput>,
    // Leaves: .11.14.3.1.
    /// The assessment. Legal only on an `assessment`-kind contribution, on the
    /// `assess` step.
    #[serde(default)]
    pub assessment: Option<AssessmentInput>,
    // Leaves: .3.2.
    /// The moderated event's id — legal only on a moderation-kind contribution; the
    /// reference must exist in the thread.
    #[serde(default)]
    pub ref_event_id: Option<String>,
    // Leaves: .3.3.
    /// The synthesis record — legal only on a `summary`-kind contribution during
    /// the `synthesize` step.
    #[serde(default)]
    pub synthesis: Option<SynthesisInput>,
    // Leaves: SIGNOFF-REPAIR.8.1.1.2.
    /// The ballot — legal only on a `ballot`-kind contribution.
    #[serde(default)]
    pub ballot: Option<BallotInput>,
    // Leaves: SIGNOFF-REPAIR.4.4.10.3.1.
    /// Where `content` holds a U+FFFD that stands for a U+0000 no store can hold:
    /// `[start, length]` runs over the content's Unicode scalars, each non-empty,
    /// in ascending order without touching, inside the content, and covering only
    /// U+FFFD.
    #[serde(default)]
    pub nul_positions: Vec<[u64; 2]>,
}

// Leaves: SIGNOFF-REPAIR.8.1.1.2.
/// One ballot. The choice is the whole record: the voter is the contribution's
/// author, and the electorate it counts against was fixed when the `vote` step
/// opened.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BallotInput {
    pub choice: BallotChoice,
}

// Leaves: .3.3, .2.4.1.
/// The synthesis record (ADR-030): derived content, auditable by construction — the
/// synthesizer identity/configuration, the INPUT EVENT RANGE (the event log's
/// version range — the transformation is re-derivable from the named events), the
/// source links, and the coverage report (the shapes, generalized). The synthesis
/// never mutates a prior event: it is itself an event.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SynthesisInput {
    pub synthesizer: String,
    pub input_from: i64,
    pub input_to: i64,
    pub sources: Vec<String>,
    pub coverage: Vec<CoverageItem>,
}

// Leaves: .2.4.2, SIGNOFF-REPAIR.8.1.1.3.
/// The adjudication verdict input (ADR-029): the judged digest and the §13.4
/// outcome declared. The record is attributable (the contribution's author rides
/// the event) — never a silent rewrite; the canonical outcome persists (the legacy
/// aliases never do).
///
/// ⛔ **The rule is NOT an input**. ADR-029 has the verdict name *the rule it
/// applies*, and the rule a verdict applies is the thread's: the event records the
/// thread's declared `decision_rule` (or null), derived by the server. It used to
/// be free text, so one adjudicator could record `rule: "unanimity"` on a thread
/// that declared no rule at all
/// (`docs/decisions/2026-09-22_a-verdict-applies-its-threads-rule-and-cannot-claim-a-count.md`).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VerdictInput {
    pub target_digest: String,
    pub outcome: CloseOutcome,
}

/// The outcomes that name a TALLY — a count of ballots one adjudicator cannot
/// make (`SIGNOFF-REPAIR.8.1.1.3`; `.8.1.1`'s record §5 derives exactly these
/// three from a count). A verdict is one person's attributable judgement, so it
/// may not declare one; under a counted rule the thread's close derives it.
pub fn names_a_count(outcome: CloseOutcome) -> bool {
    matches!(
        outcome,
        CloseOutcome::AcceptedUnanimously
            | CloseOutcome::AcceptedWithRecordedObjections
            | CloseOutcome::NoQuorum
    )
}

/// One structured claim riding a contribution (`PHASE-5.2.2`, ADR-029): the
/// content + the SERVER-COMPUTED digest (the ADR-011 `sha256:<hex>` shape).
/// An objection names this digest; since the server derived it, a forged
/// digest simply fails the membership check.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ClaimRecord {
    pub content: String,
    pub digest: String,
}

// Leaves: SIGNOFF-REPAIR.11.14.3.1, SIGNOFF-REPAIR.11.14.2, SIGNOFF-REPAIR.11.14.1.
/// One evidence assessment riding an `assess`-step contribution (ROADMAP §12.7 +
/// §13.2 step 6).
///
/// The claim is named by its SERVER-COMPUTED digest and checked for membership of
/// THIS thread, so the identifier cannot be invented — the defect measured on the
/// standalone route. The snapshot must be one this tenant CITED, and the excerpt
/// must appear in its acquired bytes, because §12.7 is explicit that citation
/// existence alone never satisfies an evidence gate.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssessmentInput {
    /// A claim digest of THIS thread.
    pub claim_digest: String,
    /// A snapshot this thread's tenant cited.
    pub snapshot_id: String,
    /// One of the five §12.7 assessments.
    pub assessment: String,
    /// The excerpt, which must appear in the snapshot's raw bytes.
    pub excerpt: String,
    /// The entailment rationale — why the excerpt bears on the claim.
    pub rationale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<String>,
    // ⛔ No `verifier` (`SIGNOFF-REPAIR.7.4.7`): the contributor used to name one,
    // and ROADMAP §12.8's verifier is a second party's act, which no step
    // performs. A payload naming one is refused as an unknown field.
    #[serde(default = "unassessed")]
    pub source_authority: String,
    #[serde(default = "unassessed")]
    pub freshness: String,
    #[serde(default = "unassessed")]
    pub independence: String,
    #[serde(default = "unassessed")]
    pub uncertainty: String,
}

fn unassessed() -> String {
    "unassessed".to_owned()
}

// Leaves: PHASE-5.2.2.
/// The client-side claim input: content only.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClaimInput {
    pub content: String,
}

// Leaves: .2.2.
/// `thread.challenge` body: the scope, the challenged contribution event, the
/// challenge text, and (ADR-029) the optional targeted claim digest — the
/// structured objection names ONE claim inside the target contribution.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChallengeBody {
    pub tenant_id: TenantId,
    pub target_event_id: String,
    pub content: String,
    #[serde(default)]
    pub claim_digest: Option<String>,
}

/// `thread.revise` body: the scope, the challenge being answered, and the revision.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviseBody {
    pub tenant_id: TenantId,
    pub target_event_id: String,
    pub content: String,
    // Leaves: SIGNOFF-REPAIR.4.4.10.3.1.
    /// Where `content` holds a U+FFFD that stands for a U+0000 no store can hold,
    /// in the same `[start, length]` runs as on `thread.contribute`.
    #[serde(default)]
    pub nul_positions: Vec<[u64; 2]>,
}

/// Validate a `nul_positions` claim against the content it describes
/// (`SIGNOFF-REPAIR.4.4.10.3.1`). No store can hold U+0000, so a node replaces
/// each one with U+FFFD and states where; the claim makes that replacement
/// LOSSLESS (the original is the content with those scalars set back to U+0000)
/// and visible to every reader of the event. It is only trustworthy if checked:
/// canonical runs `[start, len]` over Unicode scalar indices, each non-empty,
/// in order, never adjacent to the previous one (two runs that touch are one),
/// in bounds, and covering nothing but U+FFFD. The same rule holds for any
/// author, so a marked scalar always was a replaced NUL.
pub fn check_nul_positions(content: &str, runs: &[[u64; 2]]) -> Result<(), ThreadError> {
    if runs.is_empty() {
        return Ok(());
    }
    let scalars: Vec<char> = content.chars().collect();
    let refuse = |why: String| Err(ThreadError::InvalidCommand(format!("nul_positions: {why}")));
    let mut previous_end: Option<u64> = None;
    for &[start, len] in runs {
        if len == 0 {
            return refuse(format!("the run at {start} is empty"));
        }
        if previous_end.is_some_and(|end| start <= end) {
            return refuse(format!(
                "the run at {start} is out of order or touches the one before it"
            ));
        }
        let Some(end) = start.checked_add(len) else {
            return refuse(format!("the run at {start} overflows"));
        };
        if end > scalars.len() as u64 {
            return refuse(format!(
                "the run at {start} ends past the content's {} scalars",
                scalars.len()
            ));
        }
        if let Some(at) = (start..end).find(|&at| scalars[at as usize] != '\u{FFFD}') {
            return refuse(format!("scalar {at} is not U+FFFD"));
        }
        previous_end = Some(end);
    }
    Ok(())
}

/// Attach a validated `nul_positions` claim to an event body, omitted when
/// there is none, so an ordinary contribution's body is unchanged.
fn with_nul_positions(mut body: Value, runs: &[[u64; 2]]) -> Value {
    if !runs.is_empty() {
        body["nul_positions"] = serde_json::json!(runs);
    }
    body
}

// Leaves: .2.4.1, .1.5.3.
/// The close outcome (§13.4): the TWELVE valid terminals with the two legacy wire
/// words kept as aliases — `decided` (the stated default, a close without an
/// outcome IS a decision) → `accepted_by_rule`, `inconclusive` → `deadlocked`. The
/// canonical names persist (the event + the projection); the legacy words never do.
/// The family rule (the refusal, generalized): a DECISION-family terminal carrying
/// a non-empty unresolved register is the typed refusal — listing what prevented a
/// decision while claiming one would be dishonest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CloseOutcome {
    /// The legacy wire word — canonicalized to `accepted_by_rule` at persist.
    #[default]
    Decided,
    /// The legacy wire word — canonicalized to `deadlocked` at persist.
    Inconclusive,
    AcceptedUnanimously,
    AcceptedWithRecordedObjections,
    AcceptedByRule,
    AdvisoryAnswerOnly,
    Deadlocked,
    NoQuorum,
    InsufficientEvidence,
    BudgetExhausted,
    Expired,
    Cancelled,
    HumanDecisionRequired,
    UnsafeToContinue,
}

impl CloseOutcome {
    /// Whether this terminal is in the DECISION family (the `decided` side of
    /// the `.1.5.3` rule): a non-empty unresolved register is the typed
    /// refusal. The failure family accepts (and honestly should carry) it.
    pub fn is_decision_family(&self) -> bool {
        matches!(
            self,
            CloseOutcome::Decided
                | CloseOutcome::AcceptedUnanimously
                | CloseOutcome::AcceptedWithRecordedObjections
                | CloseOutcome::AcceptedByRule
                | CloseOutcome::AdvisoryAnswerOnly
        )
    }

    /// The §13.4 canonical terminal name — the legacy words never persist.
    pub fn canonical(&self) -> &'static str {
        match self {
            CloseOutcome::Decided => "accepted_by_rule",
            CloseOutcome::Inconclusive => "deadlocked",
            CloseOutcome::AcceptedUnanimously => "accepted_unanimously",
            CloseOutcome::AcceptedWithRecordedObjections => "accepted_with_recorded_objections",
            CloseOutcome::AcceptedByRule => "accepted_by_rule",
            CloseOutcome::AdvisoryAnswerOnly => "advisory_answer_only",
            CloseOutcome::Deadlocked => "deadlocked",
            CloseOutcome::NoQuorum => "no_quorum",
            CloseOutcome::InsufficientEvidence => "insufficient_evidence",
            CloseOutcome::BudgetExhausted => "budget_exhausted",
            CloseOutcome::Expired => "expired",
            CloseOutcome::Cancelled => "cancelled",
            CloseOutcome::HumanDecisionRequired => "human_decision_required",
            CloseOutcome::UnsafeToContinue => "unsafe_to_continue",
        }
    }
}

// Leaves: .2.4.1.
/// One coverage item of the minority report (ADR-029 + §13.5): the
/// objection/uncertainty item, whether the synthesis INCLUDED it, and the reason
/// when it was excluded. The coverage report makes the synthesizer's choices
/// checkable.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoverageItem {
    pub item: String,
    pub included: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

// Leaves: .2.4.1.
/// The minority report riding the close (ADR-029 + §13.5): derived content — the
/// synthesizer identity/configuration, the input event range, the source links, and
/// the coverage report. It rides the close EVENT; the ledger carries it, the
/// inspection reconstructs it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MinorityReportInput {
    pub synthesizer: String,
    pub input_event_range: String,
    pub sources: Vec<String>,
    pub coverage: Vec<CoverageItem>,
}

// Leaves: .2.4.1, SIGNOFF-REPAIR.8.1.1.2.
/// `thread.close` body: the scope, the stop reason (preserved for the audit view),
/// the outcome (the §13.4 terminal; `decided`/`inconclusive` stay accepted
/// aliases), the unresolved register (the items that prevented a decision — refused
/// on a decision-family terminal), and the minority report.
///
/// The outcome is OPTIONAL: under a declared rule an omitted outcome closes with
/// the one the server derives, and an asserted one must agree with it. A thread
/// that declares no rule reads an omitted outcome as `decided`, exactly as before.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CloseBody {
    pub tenant_id: TenantId,
    pub reason: String,
    #[serde(default)]
    pub outcome: Option<CloseOutcome>,
    #[serde(default)]
    pub unresolved: Vec<String>,
    #[serde(default)]
    pub minority_report: Option<MinorityReportInput>,
}

// Leaves: PHASE-1.1.3.
/// `thread.cancel` body: the scope and the abandonment reason — preserved for the
/// audit view, distinct from a decided close.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelBody {
    pub tenant_id: TenantId,
    pub reason: String,
}

// ── Projection ────────────────────────────────────────────────────────────────────

/// The recorded offer facts for one invitation (`.1.3.1`): when it was offered and
/// when it expires. The participants map carries the lifecycle STATE (the core
/// machine); this map carries the TIME facts — and expiry is DERIVED from
/// `expires_at` (an `invited` entry whose `expires_at` passed reads as `expired`,
/// exactly like the channel's lease presence: no sweeper, no stored flag).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InvitationMeta {
    pub invited_at: UtcTimestamp,
    pub expires_at: Option<UtcTimestamp>,
}

/// The minimal thread projection stored in `aggregate_state.state`. It keeps only
/// what validation and inspection need; content lives in the event log. The
/// `PHASE-1.1.3` and `.1.3.1` fields are additive and `#[serde(default)]`-ed, so a
/// projection written before them still parses.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadProjection {
    pub schema: u64,
    pub thread_id: ThreadId,
    pub subject: String,
    pub objective: String,
    /// What the thread is expected to produce, as declared at creation
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.2.2`). Absent on every thread created before
    /// the field existed, and on one that declared none.
    #[serde(default)]
    pub expected_artifact: Option<String>,
    pub state: ThreadState,
    /// The creating principal's wire id (`hpr_…`/`rol_…`).
    pub created_by: String,
    /// Principal wire id → participation state. The creator is `accepted` from day one.
    pub participants: BTreeMap<String, ParticipationState>,
    pub contributions: u64,
    pub revisions: u64,
    /// Structured claims riding contributions (`.2.2`; the ADR-029 counter —
    /// the records themselves live in the event log).
    #[serde(default)]
    pub structured_claims: u64,
    /// Challenges that no revision has answered (the unresolved register).
    pub open_challenges: u64,
    pub close_reason: Option<String>,
    /// The §13.4 canonical close terminal (`.2.4.1`; additive — the legacy
    /// projections close without one).
    #[serde(default)]
    pub close_outcome: Option<String>,
    #[serde(default)]
    pub classification: Classification,
    #[serde(default)]
    pub workflow_profile: String,
    /// The resolved profile's step sequence (the ADR-016 composition) —
    /// the projection records it so the inspection shows the plan.
    #[serde(default = "default_workflow_steps")]
    pub workflow_steps: Vec<String>,
    /// The current step index (0 = the first; the close advances to the
    /// terminal step).
    #[serde(default)]
    pub workflow_step: usize,
    #[serde(default)]
    pub participant_rules: ParticipantRules,
    #[serde(default)]
    pub cancel_reason: Option<String>,
    /// Role wire id → the recorded offer facts (`.1.3.1`; additive).
    #[serde(default)]
    pub invitations: BTreeMap<String, InvitationMeta>,
    /// The thread's current round (`.1.5.2`; additive — a projection written
    /// before it defaults to round 1). Server-assigned: contributions land in
    /// the CURRENT round; `thread.advance_round` is the only mover.
    #[serde(default = "default_round")]
    pub current_round: u64,
    /// `SIGNOFF-REPAIR.8.1.1.2`: the declared rule, its charter threshold and
    /// the charter's content address (additive — a projection written before
    /// them is a thread that declared no rule).
    #[serde(default)]
    pub decision_rule: Option<DecisionRule>,
    #[serde(default)]
    pub approval_threshold: Option<f64>,
    #[serde(default)]
    pub charter_digest: Option<String>,
    /// The electorate, fixed when the thread entered its `vote` step (§13.2
    /// step 10); `None` until then.
    #[serde(default)]
    pub electorate: Option<BTreeSet<String>>,
    /// Electorate member → the ballot they cast. At most one each.
    #[serde(default)]
    pub ballots: BTreeMap<String, BallotChoice>,
    /// Where the close outcome came from (`SIGNOFF-REPAIR.8.1.1.2`). Recorded
    /// rather than inferred, because a policy decision rests on it
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.2.3.1`); `None` on a thread closed before it
    /// existed, which a policy decision therefore refuses.
    #[serde(default)]
    pub close_provenance: Option<crate::decisions::Provenance>,
    /// Principals seated as moderator (`SIGNOFF-REPAIR.11.4.7.2.1.3.1`).
    /// Restricted to the moderation vocabulary, and never in the electorate.
    #[serde(default)]
    pub moderators: BTreeSet<String>,
    /// The autonomous-initiation lineage (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.1`):
    /// 0 / none / empty for a thread a human created, and for every thread
    /// created before the lineage existed.
    #[serde(default)]
    pub autonomous_depth: u32,
    #[serde(default)]
    pub caused_by: Option<ThreadId>,
    #[serde(default)]
    pub autonomous_initiators: Vec<String>,
    /// The grant that admitted an autonomous initiation
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.3`); `None` for a thread a human
    /// created, and for every thread created before the field existed.
    #[serde(default)]
    pub initiating_grant: Option<String>,
    pub ceiling_id: String,
    pub budget: BudgetDimensions,
}

/// Round 1 is the stated default (`.1.5.2`): a projection without the field is a
/// thread that never advanced.
fn default_round() -> u64 {
    1
}

// ── Errors ────────────────────────────────────────────────────────────────────────

/// A deterministic domain rejection. The HTTP layer maps each variant to a typed
/// §9.8 reason code and status.
#[derive(Debug)]
pub enum ThreadError {
    /// The body/operation is not a command this module accepts (or is malformed).
    InvalidCommand(String),
    /// The core state machine refused the move (or the thread is not `open` for a
    /// content verb).
    InvalidTransition(TransitionError),
    /// The aggregate has no row for this (tenant, thread) — reported as `scope_hidden`,
    /// never as a confirmed cross-tenant existence fact.
    ThreadNotFound,
    /// The actor has a grant but is not a participant of this thread.
    NotAParticipant { principal: String },
    /// The invite names a role that already has an OPEN membership (invited or
    /// accepted); a terminal record (declined/expired/left/revoked) may be re-invited.
    AlreadyParticipant { principal: String },
    /// The actor is invited but has not accepted yet — explicit participants first
    /// (`.1.3.1`): `thread.accept_invitation` before acting.
    InvitationPending { principal: String },
    /// The actor has no pending invitation to accept or decline.
    NoPendingInvitation { principal: String },
    /// The pending invitation's `expires_at` has passed (derived, `.1.3.1`).
    InvitationExpired { principal: String },
    /// The stored projection does not parse (the database was modified outside the
    /// supported surface — the "no database surgery" acceptance's failure mode).
    CorruptState(String),
    /// The quota check refused the command (`.1.3.2`): the recorded denial
    /// rides the caller's transaction — the refusal is never silent. The
    /// carried error names the exact verdict (exceeded vs unconfigured vs a
    /// storage failure).
    QuotaRefused(crate::quota::QuotaError),
    /// A moderator attempted a verb outside its seat (`SIGNOFF-REPAIR.11.4.7.2.1.3.1`);
    /// `prohibition` names the §13.5 clause the refusal enforces.
    ModeratorRestricted {
        principal: String,
        act: String,
        prohibition: &'static str,
    },
}

impl std::fmt::Display for ThreadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThreadError::InvalidCommand(msg) => write!(f, "invalid command: {msg}"),
            ThreadError::InvalidTransition(e) => write!(f, "{e}"),
            ThreadError::ThreadNotFound => write!(f, "thread not found"),
            ThreadError::NotAParticipant { principal } => {
                write!(
                    f,
                    "principal `{principal}` is not a participant of this thread"
                )
            }
            ThreadError::AlreadyParticipant { principal } => {
                write!(
                    f,
                    "principal `{principal}` already has an open membership in this thread"
                )
            }
            ThreadError::InvitationPending { principal } => {
                write!(
                    f,
                    "principal `{principal}` is invited but has not accepted yet — \
                     thread.accept_invitation first"
                )
            }
            ThreadError::NoPendingInvitation { principal } => {
                write!(
                    f,
                    "principal `{principal}` has no pending invitation in this thread"
                )
            }
            ThreadError::InvitationExpired { principal } => {
                write!(f, "principal `{principal}`'s invitation has expired")
            }
            ThreadError::CorruptState(detail) => {
                write!(f, "the stored thread state is corrupt: {detail}")
            }
            ThreadError::QuotaRefused(e) => {
                write!(f, "the quota refused the command: {e}")
            }
            ThreadError::ModeratorRestricted {
                principal,
                act,
                prohibition,
            } => write!(
                f,
                "principal `{principal}` is seated as moderator, which may use only the \
                 moderation kinds — `{act}` is refused: {prohibition}"
            ),
        }
    }
}

impl std::error::Error for ThreadError {}

// ── Preparation ───────────────────────────────────────────────────────────────────

/// The fully validated result of preparing one command: everything the transaction
/// needs to write, and the semantic result stored for idempotent replay.
pub struct PreparedCommand {
    pub event_id: EventId,
    pub event_type: &'static str,
    pub event_body: Value,
    pub next_state: Value,
    /// The success result (`{"ok": true, …}`); failures are stored by the caller.
    pub result: Value,
    /// `thread.create` only: the budget ceiling to write in the SAME transaction.
    pub ceiling: Option<(String, BudgetDimensions)>,
}

/// The semantic result every accepted command stores (and a replay returns verbatim).
fn success_result(
    thread_id: &ThreadId,
    event_id: &EventId,
    event_type: &str,
    state: ThreadState,
) -> Value {
    json!({
        "ok": true,
        "thread_id": thread_id.to_string(),
        "event_id": event_id.to_string(),
        "event_type": event_type,
        "thread_state": state.as_str(),
    })
}

fn ceiling_for(spec: Option<&BudgetSpec>) -> BudgetDimensions {
    match spec {
        None => DEFAULT_BUDGET,
        Some(spec) => BudgetDimensions {
            calls: spec.calls.or(DEFAULT_BUDGET.calls),
            input_tokens: spec.input_tokens.or(DEFAULT_BUDGET.input_tokens),
            output_tokens: spec.output_tokens.or(DEFAULT_BUDGET.output_tokens),
            wall_clock_seconds: spec
                .wall_clock_seconds
                .or(DEFAULT_BUDGET.wall_clock_seconds),
        },
    }
}

/// Prepare a `thread.create` — pure: a new thread has no prior state. The thread id
/// is server-assigned (the client proposes intent, never aggregate identity).
pub fn prepare_create(
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    principal: &str,
    body: &CreateBody,
    workflow_steps: Vec<String>,
    declared: Option<DeclaredRule>,
) -> PreparedCommand {
    let budget = ceiling_for(body.budget.as_ref());
    let ceiling_id = format!("ceil_{thread_id}");
    let mut projection = ThreadProjection {
        invitations: BTreeMap::new(),
        current_round: default_round(),
        schema: 1,
        thread_id: *thread_id,
        subject: body.subject.clone(),
        objective: body.objective.clone(),
        expected_artifact: body.expected_artifact.clone(),
        state: ThreadState::Open,
        created_by: principal.to_string(),
        participants: BTreeMap::from([(principal.to_string(), ParticipationState::Accepted)]),
        contributions: 0,
        revisions: 0,
        structured_claims: 0,
        open_challenges: 0,
        close_reason: None,
        close_outcome: None,
        classification: body.classification.unwrap_or_default(),
        workflow_profile: body
            .workflow_profile
            .clone()
            .unwrap_or_else(|| crate::workflows::DEFAULT_PROFILE_ID.to_owned()),
        workflow_steps,
        workflow_step: 0,
        participant_rules: body.participant_rules.clone().unwrap_or_default(),
        cancel_reason: None,
        decision_rule: declared.as_ref().map(|d| d.rule),
        approval_threshold: declared.as_ref().and_then(|d| d.threshold),
        charter_digest: declared.map(|d| d.charter_digest),
        electorate: None,
        ballots: BTreeMap::new(),
        close_provenance: None,
        moderators: BTreeSet::new(),
        autonomous_depth: body.lineage.as_ref().map_or(0, |l| l.depth),
        caused_by: body.lineage.as_ref().and_then(|l| l.caused_by),
        autonomous_initiators: body
            .lineage
            .as_ref()
            .map(|l| l.initiators.clone())
            .unwrap_or_default(),
        initiating_grant: body
            .lineage
            .as_ref()
            .and_then(|l| l.initiating_grant.clone()),
        ceiling_id: ceiling_id.clone(),
        budget,
    };
    // A profile whose FIRST step is `vote` opens the ballot at creation, when
    // the creator is the only accepted participant.
    open_vote_if_entered(&mut projection);
    let event_id = EventId::new();
    let event_body = json!({
        "operation": OP_CREATE,
        "thread_id": thread_id.to_string(),
        "tenant_id": tenant_id.to_string(),
        "actor_principal_id": principal,
        "subject": body.subject,
        "objective": body.objective,
        "expected_artifact": projection.expected_artifact,
        "autonomous_depth": projection.autonomous_depth,
        "caused_by": projection.caused_by.map(|t| t.to_string()),
        "autonomous_initiators": projection.autonomous_initiators,
        "initiating_grant": projection.initiating_grant,
        "budget": budget,
        "classification": projection.classification,
        "workflow_profile": projection.workflow_profile,
        "workflow_steps": projection.workflow_steps,
        "participant_rules": projection.participant_rules,
        "decision_rule": projection.decision_rule,
        "approval_threshold": projection.approval_threshold,
        "charter_digest": projection.charter_digest,
        "electorate": projection.electorate,
    });
    PreparedCommand {
        event_id,
        event_type: EVENT_CREATED,
        event_body,
        next_state: serde_json::to_value(&projection).expect("projection serializes"),
        result: success_result(thread_id, &event_id, EVENT_CREATED, ThreadState::Open),
        ceiling: Some((ceiling_id, budget)),
    }
}

/// Require the thread to be `open` for a content/lifecycle verb; the rejection is a
/// core-machine-shaped [`TransitionError`] (the §9.8 `invalid_transition` path).
fn require_open(projection: &ThreadProjection, verb: &'static str) -> Result<(), ThreadError> {
    if projection.state != ThreadState::Open {
        return Err(ThreadError::InvalidTransition(TransitionError {
            aggregate: "Thread",
            from: projection.state.as_str(),
            event: verb,
        }));
    }
    Ok(())
}

/// The actor may act only as an ACCEPTED participant (`.1.3.1`: explicit
/// participants first — the auto-accept on first contribution is gone). An
/// invited-but-unaccepted role gets the typed `invitation_pending` refusal that
/// names the accept verb.
fn ensure_participant(projection: &ThreadProjection, principal: &str) -> Result<(), ThreadError> {
    match projection.participants.get(principal) {
        None => Err(ThreadError::NotAParticipant {
            principal: principal.to_string(),
        }),
        Some(ParticipationState::Accepted) => Ok(()),
        Some(ParticipationState::Invited) => Err(ThreadError::InvitationPending {
            principal: principal.to_string(),
        }),
        Some(_) => Err(ThreadError::NotAParticipant {
            principal: principal.to_string(),
        }),
    }
}

/// The moderator's seat, as a pure function of the command
/// (`SIGNOFF-REPAIR.11.4.7.2.1.3.1`, ROADMAP §13.5).
///
/// A moderator may respond to its own invitation and post a moderation-kind
/// contribution; ADR-030 already refuses the capability-shaped fields on those
/// kinds. Every other verb is refused and the refusal names the §13.5
/// prohibition it enforces — so the six are enforced by name, not by absence.
pub fn moderator_may(principal: &str, operation: &str, body: &Value) -> Result<(), ThreadError> {
    let kind_name = |kind: ContributionKind| {
        serde_json::to_value(kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    let refuse = |act: String, prohibition: &'static str| {
        Err(ThreadError::ModeratorRestricted {
            principal: principal.to_string(),
            act,
            prohibition,
        })
    };
    match operation {
        OP_ACCEPT_INVITATION | OP_DECLINE_INVITATION => Ok(()),
        OP_CONTRIBUTE => {
            let kind: ContributionKind = body
                .get("kind")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?
                .unwrap_or_default();
            match kind {
                k if k.is_moderation_kind() => Ok(()),
                ContributionKind::Ballot => refuse(
                    "a ballot".to_string(),
                    "a moderator cannot add a vote or approval",
                ),
                ContributionKind::Verdict => refuse(
                    "a verdict".to_string(),
                    "a moderator cannot add a vote or approval",
                ),
                ContributionKind::EvidenceReference | ContributionKind::Assessment => refuse(
                    format!("a `{}` contribution", kind_name(kind)),
                    "a moderator cannot fabricate evidence or change citations",
                ),
                other => refuse(
                    format!("a `{}` contribution", kind_name(other)),
                    "a moderator takes no position of its own; it may only moderate",
                ),
            }
        }
        OP_REVISE => refuse(
            OP_REVISE.to_string(),
            "a moderator cannot change a proposal",
        ),
        OP_CHALLENGE => refuse(
            OP_CHALLENGE.to_string(),
            "a moderator takes no position of its own; it may only moderate",
        ),
        OP_INVITE | OP_REMOVE_PARTICIPANT | OP_JOIN => refuse(
            operation.to_string(),
            "a moderator cannot change the electorate",
        ),
        OP_ADVANCE_ROUND => refuse(
            operation.to_string(),
            "a moderator proposes round closure (`propose_close`); it does not advance the round",
        ),
        OP_CLOSE | OP_CANCEL => refuse(
            operation.to_string(),
            "a moderator cannot decide the thread or change its quorum",
        ),
        other => refuse(
            other.to_string(),
            "a moderator may use only the moderation kinds",
        ),
    }
}

/// Whether this thread's declared rule is counted from ballots.
fn counts_ballots(projection: &ThreadProjection) -> bool {
    projection.decision_rule.is_some_and(|rule| {
        crate::decisions::evaluation(rule) == crate::decisions::Evaluation::Counted
    })
}

/// Fix the electorate when the thread stands on its `vote` step for the first
/// time (§13.2 step 10, *snapshot electorate*): the participants who have
/// ACCEPTED at that moment. A participant who joins later is not in it, and a
/// thread whose rule counts no ballots records none.
fn open_vote_if_entered(projection: &mut ThreadProjection) {
    let on_vote = projection
        .workflow_steps
        .get(projection.workflow_step)
        .is_some_and(|step| step == "vote");
    if on_vote && projection.electorate.is_none() && counts_ballots(projection) {
        projection.electorate = Some(
            projection
                .participants
                .iter()
                .filter(|(_, state)| **state == ParticipationState::Accepted)
                .map(|(principal, _)| principal.clone())
                // A moderator may not vote (§13.5), so counting one would
                // leave a ballot outstanding forever.
                .filter(|principal| !projection.moderators.contains(principal))
                .collect(),
        );
    }
}

/// The ballot box as it stands: the electorate's size and the ballots cast. A
/// vote that never opened has an empty electorate, which counts as `no_quorum`.
pub(crate) fn tally_of(projection: &ThreadProjection) -> Tally {
    Tally::of(
        projection.electorate.as_ref().map_or(0, |e| e.len() as u64),
        projection.ballots.values(),
    )
}

/// The derived expiry predicate (`.1.3.1`): a pending invitation whose recorded
/// `expires_at` has passed IS expired — a time fact, like the channel's lease
/// presence. No sweeper, no stored `expired` flag.
fn invitation_is_expired(meta: &InvitationMeta, now: UtcTimestamp) -> bool {
    meta.expires_at.is_some_and(|at| at <= now)
}

/// The inspection view of a projection: `invited` entries whose invitation has
/// expired read as `expired` (derived at read time; the stored projection is
/// untouched — the next accept/decline enforces the same predicate).
pub fn derived_view(mut projection: ThreadProjection) -> ThreadProjection {
    let now = UtcTimestamp::now();
    for (role, state) in projection.participants.iter_mut() {
        if *state == ParticipationState::Invited
            && projection
                .invitations
                .get(role)
                .is_some_and(|m| invitation_is_expired(m, now))
        {
            *state = ParticipationState::Expired;
        }
    }
    projection
}

/// The event type of one event in this thread, if it exists (the challenge/revise
/// target check).
async fn event_type_in_thread<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    event_id: &str,
) -> Result<Option<String>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_scalar(
        "SELECT event_type FROM event_log \
         WHERE event_id = $1 AND tenant_id = $2 AND aggregate_id = $3",
    )
    .bind(event_id)
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .fetch_optional(&mut *tx)
    .await
}

/// The event BODY + version of one event in this thread (`.2.2`: the structured
/// challenge validates its claim digest against the target contribution's
/// server-computed claim records — the body, not the projection, carries them;
/// `.2.3`: the blind-target guard needs the version for the commitment scan).
async fn event_body_and_version_in_thread<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    event_id: &str,
) -> Result<Option<(serde_json::Value, i64)>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_as(
        "SELECT body, aggregate_version FROM event_log \
         WHERE event_id = $1 AND tenant_id = $2 AND aggregate_id = $3",
    )
    .bind(event_id)
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .fetch_optional(&mut *tx)
    .await
}

/// `.3.3` (ADR-030): the thread's highest event-log version — the synthesis's
/// input range must name events that exist.
async fn max_event_version_in_thread<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
) -> Result<Option<i64>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_scalar(
        "SELECT MAX(aggregate_version) FROM event_log WHERE tenant_id = $1 AND aggregate_id = $2",
    )
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .fetch_one(&mut *tx)
    .await
}

/// `.2.4.2` (ADR-029): whether ONE claim digest is a claim of ANY contribution
/// of this thread — the evidence request targets a claim that exists HERE (the
/// request is not an acquisition, and it cannot demand evidence for a claim
/// that was never made). The JSONB containment matches the server-computed
/// `claims[].digest` records.
async fn claim_exists_in_thread<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    claim_digest: &str,
) -> Result<bool, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM event_log \
         WHERE tenant_id = $1 AND aggregate_id = $2 \
         AND body -> 'claims' @> jsonb_build_array(jsonb_build_object('digest', $3::text)))",
    )
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .bind(claim_digest)
    .fetch_one(&mut *tx)
    .await
}

/// `.2.3` (ADR-029): whether a blind contribution's phase has committed — a
/// LATER event that is either a round advance carrying `blind_committed: true`
/// (the commitment point) or the close/cancel (which ends the phase with the
/// thread). The version bound makes the scan replay-precise.
async fn blind_phase_committed<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    after_version: i64,
) -> Result<bool, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM event_log \
         WHERE tenant_id = $1 AND aggregate_id = $2 AND aggregate_version > $3 \
         AND (event_type IN ('thread.closed', 'thread.cancelled') \
         OR (event_type = 'thread.round_advanced' AND body ->> 'blind_committed' = 'true')))",
    )
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .bind(after_version)
    .fetch_one(&mut *tx)
    .await
}

/// The `author` of one contribution/challenge event in this thread, if the event
/// exists and carries one (`PHASE-0.6.2`: the challenge dispatch sends its revise
/// work to the challenged contribution's author — a role's node — while a human
/// author revises through the CLI, so no dispatch happens).
pub(crate) async fn event_author_in_thread<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    event_id: &str,
) -> Result<Option<String>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    let body: Option<Value> = sqlx::query_scalar(
        "SELECT body FROM event_log \
         WHERE event_id = $1 AND tenant_id = $2 AND aggregate_id = $3",
    )
    .bind(event_id)
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .fetch_optional(&mut *tx)
    .await?;
    Ok(body.and_then(|b| b.get("author").and_then(|a| a.as_str()).map(str::to_string)))
}

/// Build the inbox payload for one thread work item (`PHASE-0.6.2`): the work
/// kind, the role it is for, the thread context the node's request carries, the
/// revise target when present, and the reservation (or the denial reason when the
/// ceiling refused to reserve).
///
/// Built through [`reasonbraid_core::WorkItem`] since `PHASE-8.6.5.2`, the type the
/// published `work-item` schema is generated from, so what is served cannot drift
/// from what is published.
pub fn work_payload(
    kind: reasonbraid_core::WorkKind,
    agent_role: &str,
    subject: &str,
    objective: &str,
    target_event_id: Option<&str>,
    reservation: Option<&reasonbraid_core::ReservationReference>,
    reservation_reason: Option<&str>,
) -> Value {
    serde_json::to_value(reasonbraid_core::WorkItem {
        kind,
        agent_role: agent_role.to_string(),
        subject: subject.to_string(),
        objective: objective.to_string(),
        reservation: reservation.cloned(),
        reservation_reason: reservation_reason.map(str::to_string),
        // The §14.6 retry authorization (`.2.3`): the dev profile dispatches
        // nothing with a possible-duplicate risk — the flag rides the wire so
        // the node's retry gate is typed, and it stays false until a surface
        // (Phase 5+ correction machinery) authorizes a risky re-run.
        allow_possible_duplicate: false,
        target_event_id: target_event_id.map(str::to_string),
    })
    .expect("a work item serializes")
}

/// Prepare a command against an EXISTING thread: read the locked projection, validate
/// the operation against the core state machines and the dev rules, and build the
/// next projection + event. The caller holds the transaction; the `FOR UPDATE` read
/// here is the same row the aggregate library's fresh apply re-reads
/// (`agg::apply_fresh_in_tx`, `PHASE-1.1.1`), so the version derived there matches
/// the state validated here.
pub(crate) async fn prepare_thread_command<'e, E>(
    mut tx: E,
    tenant_id: &TenantId,
    thread_id: &ThreadId,
    operation: &str,
    principal: &str,
    body: &Value,
) -> Result<PreparedCommand, ThreadError>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    let row: Option<(i64, Value)> = sqlx::query_as(
        "SELECT aggregate_version, state FROM aggregate_state \
         WHERE tenant_id = $1 AND aggregate_id = $2 FOR UPDATE",
    )
    .bind(tenant_id.to_string())
    .bind(thread_id.to_string())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| ThreadError::CorruptState(e.to_string()))?;
    let Some((_, state_json)) = row else {
        return Err(ThreadError::ThreadNotFound);
    };
    let mut projection: ThreadProjection =
        serde_json::from_value(state_json).map_err(|e| ThreadError::CorruptState(e.to_string()))?;
    // `SIGNOFF-REPAIR.11.4.7.2.1.3.1`: the moderator's seat binds before any
    // verb runs.
    if projection.moderators.contains(principal) {
        moderator_may(principal, operation, body)?;
    }

    let event_id = EventId::new();
    let (event_type, event_body, next_state) = match operation {
        OP_INVITE => {
            let body: InviteBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            require_open(&projection, "invite")?;
            if !projection.participant_rules.allow_explicit_invites {
                return Err(ThreadError::InvalidCommand(
                    "the thread does not allow explicit invitations (allow_explicit_invites is off)"
                        .to_string(),
                ));
            }
            let role: AgentRoleId = body.agent_role.parse().map_err(|_| {
                ThreadError::InvalidCommand(format!(
                    "agent_role `{}` is not a valid role identifier",
                    body.agent_role
                ))
            })?;
            // `SIGNOFF-REPAIR.11.39`: only a role enrolled in THIS tenant can be
            // offered a seat. Another tenant's role could never accept (its
            // accept is refused there), so the offer would sit dangling. One
            // message for "elsewhere" and "nowhere", so a refusal does not
            // confirm that another tenant's role exists.
            let enrolled_in: Option<String> =
                sqlx::query_scalar("SELECT tenant_id FROM agent_roles WHERE role_id = $1")
                    .bind(role.to_string())
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|e| ThreadError::CorruptState(e.to_string()))?;
            if enrolled_in.as_deref() != Some(tenant_id.to_string().as_str()) {
                return Err(ThreadError::InvalidCommand(format!(
                    "agent_role `{}` is not a role enrolled in this tenant",
                    body.agent_role
                )));
            }
            // `PARTICIPATION.3.2.3`: a RETIRED role is offered no seat; it could
            // never accept, and the invitation would wait for ever.
            let retired: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = $1)",
            )
            .bind(role.to_string())
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| ThreadError::CorruptState(e.to_string()))?;
            if retired {
                return Err(ThreadError::InvalidCommand(format!(
                    "agent_role `{}` is retired and can be offered no seat",
                    body.agent_role
                )));
            }
            if let Some(secs) = body.expires_in_seconds {
                if !(1..=INVITATION_TTL_MAX_SECONDS).contains(&secs) {
                    return Err(ThreadError::InvalidCommand(format!(
                        "expires_in_seconds must be between 1 and {INVITATION_TTL_MAX_SECONDS} \
                         (365 days); got {secs}"
                    )));
                }
            }
            // An OPEN membership (invited or accepted) refuses a second offer; a
            // terminal record (declined/expired/left/revoked) may be re-invited —
            // the new offer overwrites the meta (`.1.3.1`).
            match projection.participants.get(body.agent_role.as_str()) {
                Some(ParticipationState::Invited) | Some(ParticipationState::Accepted) => {
                    return Err(ThreadError::AlreadyParticipant {
                        principal: body.agent_role.clone(),
                    });
                }
                _ => {}
            }
            let now = UtcTimestamp::now();
            let expires_at = body
                .expires_in_seconds
                .map(|seconds| {
                    // The TTL has already been checked against the one-year cap.
                    now.checked_add_millis(seconds * 1_000).ok_or_else(|| {
                        ThreadError::InvalidCommand(
                            "the invitation expiry is outside the supported UTC range".into(),
                        )
                    })
                })
                .transpose()?;
            // The per-tenant INVITE quota (`.1.3.2`, ADR-034 §16.11): the
            // invitation-storm bound — the check rides THIS transaction (a
            // use/denial event commits with the invitation; a refusal is a
            // recorded event, never silent; the unconfigured scope refuses
            // fail-closed).
            crate::quota::check_in_tx(
                &mut *tx,
                &tenant_id.to_string(),
                crate::quota::SCOPE_TENANT,
                &tenant_id.to_string(),
                now,
            )
            .await
            .map_err(ThreadError::QuotaRefused)?;
            projection
                .participants
                .insert(body.agent_role.clone(), ParticipationState::Invited);
            // A re-invitation seats the role afresh, so a former moderator
            // invited as a participant is no longer restricted — and vice versa.
            match body.seat {
                Seat::Moderator => projection.moderators.insert(body.agent_role.clone()),
                Seat::Participant => projection.moderators.remove(&body.agent_role),
            };
            projection.invitations.insert(
                body.agent_role.clone(),
                InvitationMeta {
                    invited_at: now,
                    expires_at,
                },
            );
            (
                EVENT_INVITED,
                json!({
                    "operation": OP_INVITE,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "agent_role": role.to_string(),
                    "seat": body.seat,
                    "invited_at": now.to_rfc3339(),
                    "expires_at": expires_at.map(|at| at.to_rfc3339()),
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_ACCEPT_INVITATION => {
            let body: AcceptInvitationBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            let _ = body;
            require_open(&projection, "accept_invitation")?;
            if !projection.participants.contains_key(principal) {
                return Err(ThreadError::NoPendingInvitation {
                    principal: principal.to_string(),
                });
            }
            if projection.participants[principal] != ParticipationState::Invited {
                return Err(ThreadError::NoPendingInvitation {
                    principal: principal.to_string(),
                });
            }
            // Expiry is DERIVED: a pending offer past its `expires_at` refuses
            // here (and reads as `expired` in the inspection view).
            if let Some(meta) = projection.invitations.get(principal) {
                if invitation_is_expired(meta, UtcTimestamp::now()) {
                    return Err(ThreadError::InvitationExpired {
                        principal: principal.to_string(),
                    });
                }
            }
            projection
                .participants
                .insert(principal.to_string(), ParticipationState::Accepted);
            (
                EVENT_INVITATION_ACCEPTED,
                json!({
                    "operation": OP_ACCEPT_INVITATION,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "agent_role": principal,
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_DECLINE_INVITATION => {
            let body: DeclineInvitationBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            let _ = body;
            require_open(&projection, "decline_invitation")?;
            if !projection.participants.contains_key(principal) {
                return Err(ThreadError::NoPendingInvitation {
                    principal: principal.to_string(),
                });
            }
            if projection.participants[principal] != ParticipationState::Invited {
                return Err(ThreadError::NoPendingInvitation {
                    principal: principal.to_string(),
                });
            }
            if let Some(meta) = projection.invitations.get(principal) {
                if invitation_is_expired(meta, UtcTimestamp::now()) {
                    return Err(ThreadError::InvitationExpired {
                        principal: principal.to_string(),
                    });
                }
            }
            projection
                .participants
                .insert(principal.to_string(), ParticipationState::Declined);
            (
                EVENT_INVITATION_DECLINED,
                json!({
                    "operation": OP_DECLINE_INVITATION,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "agent_role": principal,
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_REMOVE_PARTICIPANT => {
            let body: RemoveParticipantBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            require_open(&projection, "remove_participant")?;
            match projection.participants.get(body.participant.as_str()) {
                Some(ParticipationState::Invited) | Some(ParticipationState::Accepted) => {
                    projection
                        .participants
                        .insert(body.participant.clone(), ParticipationState::Revoked);
                    (
                        EVENT_PARTICIPANT_REMOVED,
                        json!({
                            "operation": OP_REMOVE_PARTICIPANT,
                            "thread_id": thread_id.to_string(),
                            "tenant_id": tenant_id.to_string(),
                            "actor_principal_id": principal,
                            "removed_principal": body.participant,
                        }),
                        serde_json::to_value(&projection).expect("projection serializes"),
                    )
                }
                _ => {
                    return Err(ThreadError::InvalidCommand(format!(
                        "principal `{}` is not an invited or accepted participant",
                        body.participant
                    )));
                }
            }
        }
        OP_JOIN => {
            let body: JoinBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            let _ = body;
            require_open(&projection, "join")?;
            // `.1.3.2`: the self-request path requires the thread's join door open.
            if !projection.participant_rules.allow_join_requests {
                return Err(ThreadError::InvalidCommand(
                    "the thread does not allow join requests (allow_join_requests is off)"
                        .to_string(),
                ));
            }
            // An OPEN membership refuses (already joined/invited); a terminal
            // record (declined/expired/revoked) may join — the fresh membership
            // overwrites it.
            match projection.participants.get(principal) {
                Some(ParticipationState::Invited) | Some(ParticipationState::Accepted) => {
                    return Err(ThreadError::AlreadyParticipant {
                        principal: principal.to_string(),
                    });
                }
                _ => {}
            }
            projection
                .participants
                .insert(principal.to_string(), ParticipationState::Accepted);
            (
                EVENT_JOINED,
                json!({
                    "operation": OP_JOIN,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "agent_role": principal,
                    "via": "join_request",
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_ADVANCE_ROUND => {
            let body: AdvanceRoundBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            let _ = body;
            require_open(&projection, "advance_round")?;
            ensure_participant(&projection, principal)?;
            // `.2.3`/`.2.4.2` (ADR-016/029): the round advance IS the step
            // advance — the composition executes one step per round (clamped
            // at the terminal step; the close still seats it). The
            // `blind_committed` flag rides the event when the advance moved
            // PAST `blind_solicit` (the blind phase's commitment point — the
            // read surface's redaction scan keys on it). No new verb: the
            // existing transition.
            let commits_blind = projection
                .workflow_steps
                .get(projection.workflow_step)
                .map(|s| s.as_str())
                == Some("blind_solicit");
            projection.current_round += 1;
            projection.workflow_step = (projection.workflow_step + 1)
                .min(projection.workflow_steps.len().saturating_sub(1));
            // `SIGNOFF-REPAIR.8.1.1.2`: entering `vote` fixes the electorate,
            // and the event names it, so the count is re-derivable from the log.
            let opened = projection.electorate.is_none();
            open_vote_if_entered(&mut projection);
            let electorate =
                (opened && projection.electorate.is_some()).then(|| projection.electorate.clone());
            (
                EVENT_ROUND_ADVANCED,
                json!({
                    "operation": OP_ADVANCE_ROUND,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "round": projection.current_round,
                    "blind_committed": commits_blind,
                    "electorate": electorate.flatten(),
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_CONTRIBUTE => {
            let body: ContributeBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            check_nul_positions(&body.content, &body.nul_positions)?;
            require_open(&projection, "contribute")?;
            ensure_participant(&projection, principal)?;
            // `.2.2` (ADR-029): structured claims ride a `claim`-kind
            // contribution only — the kind is part of the claim's identity
            // (a position carrying claims would blur what is being claimed).
            if !body.claims.is_empty() && body.kind != ContributionKind::Claim {
                return Err(ThreadError::InvalidCommand(
                    "structured claims ride a `claim`-kind contribution only".to_string(),
                ));
            }
            // The current step name (the `.2.4.2`/`.3.2` gates).
            let step = projection
                .workflow_steps
                .get(projection.workflow_step)
                .map(|s| s.as_str());
            // `.3.2` (ADR-030): the moderation kinds FIRST — the CLOSED
            // vocabulary IS the structural prohibition. The capability-shaped
            // fields refuse on them (no vote/verdict, no evidence fabrication,
            // no claim targeting); the `ref_event_id` rides only moderation
            // kinds and must exist in the thread (the action can never erase —
            // it references, never rewrites).
            if body.kind.is_moderation_kind() {
                if body.verdict.is_some()
                    || body.ballot.is_some()
                    || body.assessment.is_some()
                    || !body.claims.is_empty()
                    || !body.evidence_refs.is_empty()
                    || body.target_claim_digest.is_some()
                {
                    return Err(ThreadError::InvalidCommand(
                        "a moderation action carries no verdict, ballot, assessment, claims, \
                         evidence references, or claim target — the prohibition is the vocabulary's \
                         negative space"
                            .to_string(),
                    ));
                }
                if step != Some("moderate") {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the moderation action requires the current step to be `moderate` \
                         (it is `{}`)",
                        step.unwrap_or("none")
                    )));
                }
                if let Some(ref_event_id) = body.ref_event_id.clone() {
                    match event_type_in_thread(&mut *tx, tenant_id, thread_id, &ref_event_id)
                        .await
                        .map_err(|e| ThreadError::CorruptState(e.to_string()))?
                    {
                        Some(_) => {}
                        None => {
                            return Err(ThreadError::InvalidCommand(format!(
                                "the moderated event `{ref_event_id}` does not exist in this thread"
                            )))
                        }
                    }
                }
            } else if body.ref_event_id.is_some() {
                return Err(ThreadError::InvalidCommand(
                    "the moderated-event reference rides a moderation kind only".to_string(),
                ));
            }
            // `.2.4.2` (ADR-029): the kind-specific fields ride their kind —
            // the target names a claim only for an evidence request, the
            // verdict only for a verdict.
            if body.target_claim_digest.is_some() && body.kind != ContributionKind::EvidenceRequest
            {
                return Err(ThreadError::InvalidCommand(
                    "the claim target rides an `evidence_request`-kind contribution only"
                        .to_string(),
                ));
            }
            if body.verdict.is_some() && body.kind != ContributionKind::Verdict {
                return Err(ThreadError::InvalidCommand(
                    "the verdict rides a `verdict`-kind contribution only".to_string(),
                ));
            }
            if body.assessment.is_some() && body.kind != ContributionKind::Assessment {
                return Err(ThreadError::InvalidCommand(
                    "the assessment rides an `assessment`-kind contribution only".to_string(),
                ));
            }
            // The evidence_reference kind CARRIES evidence — an empty refs
            // list would claim support it does not show.
            if body.kind == ContributionKind::EvidenceReference && body.evidence_refs.is_empty() {
                return Err(ThreadError::InvalidCommand(
                    "an `evidence_reference` contribution requires at least one evidence reference"
                        .to_string(),
                ));
            }
            // The step gates (the ADR-016 composition executing): the request
            // belongs to the `evidence_request` step, the verdict to the
            // `adjudicate` step.
            if body.kind == ContributionKind::EvidenceRequest {
                let Some(target) = body.target_claim_digest.clone() else {
                    return Err(ThreadError::InvalidCommand(
                        "an `evidence_request` contribution requires `target_claim_digest`"
                            .to_string(),
                    ));
                };
                if step != Some("evidence_request") {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the `evidence_request` contribution requires the current step to be \
                         `evidence_request` (it is `{}`)",
                        step.unwrap_or("none")
                    )));
                }
                if !claim_exists_in_thread(&mut *tx, tenant_id, thread_id, &target)
                    .await
                    .map_err(|e| ThreadError::CorruptState(e.to_string()))?
                {
                    return Err(ThreadError::InvalidCommand(format!(
                        "claim digest `{target}` is not a claim of this thread"
                    )));
                }
            }
            if body.kind == ContributionKind::Verdict && step != Some("adjudicate") {
                return Err(ThreadError::InvalidCommand(format!(
                    "the `verdict` contribution requires the current step to be `adjudicate` \
                     (it is `{}`)",
                    step.unwrap_or("none")
                )));
            }
            // `SIGNOFF-REPAIR.8.1.1.3`, AFTER the step gate so a verdict out of
            // turn keeps that refusal: a verdict names what it judges, and it
            // may not claim a count.
            if body.kind == ContributionKind::Verdict {
                let Some(verdict) = body.verdict.as_ref() else {
                    return Err(ThreadError::InvalidCommand(
                        "a `verdict` contribution requires `verdict`".to_string(),
                    ));
                };
                if names_a_count(verdict.outcome) {
                    return Err(ThreadError::InvalidCommand(format!(
                        "`{}` names a count of ballots, and a verdict is one adjudicator's \
                         judgement (ADR-029) — a count is cast as ballots under a counted rule",
                        verdict.outcome.canonical()
                    )));
                }
            }
            // `SIGNOFF-REPAIR.8.1.1.2`: a ballot is cast on the `vote` step,
            // under a rule that counts ballots, by a member of the electorate
            // fixed when voting opened — once.
            if body.ballot.is_some() && body.kind != ContributionKind::Ballot {
                return Err(ThreadError::InvalidCommand(
                    "the ballot rides a `ballot`-kind contribution only".to_string(),
                ));
            }
            let cast = if body.kind == ContributionKind::Ballot {
                let Some(ballot) = body.ballot.as_ref() else {
                    return Err(ThreadError::InvalidCommand(
                        "a `ballot` contribution requires `ballot`".to_string(),
                    ));
                };
                if !counts_ballots(&projection) {
                    return Err(ThreadError::InvalidCommand(
                        match projection.decision_rule {
                            Some(rule) => format!(
                                "this thread's decision rule `{}` counts no ballots",
                                rule.as_str()
                            ),
                            None => "this thread declares no decision rule, so there is no ballot \
                                 to cast"
                                .to_string(),
                        },
                    ));
                }
                if step != Some("vote") {
                    return Err(ThreadError::InvalidCommand(format!(
                        "a ballot requires the current step to be `vote` (it is `{}`)",
                        step.unwrap_or("none")
                    )));
                }
                if !projection
                    .electorate
                    .as_ref()
                    .is_some_and(|e| e.contains(principal))
                {
                    return Err(ThreadError::InvalidCommand(format!(
                        "principal `{principal}` is not in the electorate fixed when this \
                         thread's vote opened"
                    )));
                }
                if projection.ballots.contains_key(principal) {
                    return Err(ThreadError::InvalidCommand(format!(
                        "principal `{principal}` has already cast a ballot, and a ballot is final"
                    )));
                }
                Some(ballot.choice)
            } else {
                None
            };
            // `.3.3` (ADR-030): the synthesis rides a `summary`-kind
            // contribution on the `synthesize` step — derived content whose
            // input range must name events that EXIST (the transformation is
            // re-derivable, never a claim over nothing).
            if body.synthesis.is_some() {
                if body.kind != ContributionKind::Summary {
                    return Err(ThreadError::InvalidCommand(
                        "the synthesis rides a `summary`-kind contribution only".to_string(),
                    ));
                }
                if step != Some("synthesize") {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the synthesis requires the current step to be `synthesize` \
                         (it is `{}`)",
                        step.unwrap_or("none")
                    )));
                }
                let Some(record) = body.synthesis.as_ref() else {
                    unreachable!("the is_some guard holds above");
                };
                if record.input_from < 1 || record.input_from > record.input_to {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the synthesis input range {}..{} is invalid (1 <= from <= to)",
                        record.input_from, record.input_to
                    )));
                }
                let max_version = max_event_version_in_thread(&mut *tx, tenant_id, thread_id)
                    .await
                    .map_err(|e| ThreadError::CorruptState(e.to_string()))?
                    .unwrap_or(0);
                if record.input_to > max_version {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the synthesis input range {}..{} exceeds the thread's event log \
                         (max version {max_version})",
                        record.input_from, record.input_to
                    )));
                }
            }
            // `.11.14.3.2` (ROADMAP §13.2 step 2, "register context and
            // resource references"): a citation registers the §12.1 reference
            // it names, on THIS transaction — so the contribution event and the
            // row its citation resolves to commit together or not at all.
            // ⛔ Registering, not refusing: step 2 registers and step 6
            // acquires, so citing something the network has not yet fetched is
            // the flow working
            // (`docs/decisions/2026-09-16_a-citation-registers-the-reference-it-names.md`).
            let submitted_by = crate::resources::actor_handle(principal);
            let first_of_pair = first_citation_of_each_pair(&body.evidence_refs);
            let mut evidence_refs: Vec<RegisteredEvidenceRef> =
                Vec::with_capacity(body.evidence_refs.len());
            // ⭐ The registration work is DE-DUPLICATED within one contribution
            // (`SIGNOFF-REPAIR.11.14.3.7`), and this is derived rather than
            // chosen: a reference's identity is the `(original_locator,
            // expected_digest)` PAIR (`.11.14.3.2`), so two citations naming the
            // same pair name ONE row — the second registration is a lookup that
            // can only return what the first just wrote.
            //
            // ⛔ It de-duplicates the WORK, never the record. Every citation the
            // contributor wrote still rides the event below, in its own order,
            // with its own note; only the trip to the store is shared. A
            // contribution that cites one pair three times with three different
            // notes still shows three citations.
            //
            // ⚠️ This is not a bound. It removes the trivially amplifying case
            // without inventing a number — the cost of N DISTINCT citations is
            // unchanged, and what limits that today is the request body, not a
            // quota. The leaf records the measurement.
            let mut registered: Vec<Option<String>> = vec![None; body.evidence_refs.len()];
            for (index, citation) in body.evidence_refs.iter().enumerate() {
                if first_of_pair[index] != index {
                    let resource_id = registered[first_of_pair[index]]
                        .clone()
                        .expect("the first citation of a pair is registered before its repeats");
                    evidence_refs.push(RegisteredEvidenceRef {
                        uri: citation.uri.clone(),
                        digest: citation.digest.clone(),
                        note: citation.note.clone(),
                        resource_id,
                    });
                    continue;
                }
                let Some(scheme) = crate::resources::scheme_of(&citation.uri) else {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the evidence reference `{}` carries no URI scheme — a citation \
                         registers a §12.1 resource reference, and that contract names one",
                        citation.uri
                    )));
                };
                let reference = crate::resources::ResourceReference {
                    original_locator: citation.uri.clone(),
                    scheme: scheme.to_owned(),
                    media_type_hint: None,
                    expected_digest: citation.digest.clone(),
                    fragment_or_selector: None,
                    credential_binding_ref: None,
                    owning_node_or_capability: None,
                    // The contributor states neither, so the row takes the
                    // values `migrations/0023` declares as its column defaults
                    // — which an explicit INSERT would otherwise bypass.
                    visibility_scope: "network".to_owned(),
                    purpose: None,
                    retention_class: None,
                    risk_class: "low".to_owned(),
                };
                // The thread's tenant registers the citation's reference, so a
                // contributor's own tenant can read the §12.1 row it just
                // created (`SIGNOFF-REPAIR.11.14.3.4`).
                let registrant = crate::resources::Registrant {
                    tenant_id: tenant_id.to_string(),
                    principal: submitted_by.clone(),
                    // A contributor cites a URI; it never names a credential,
                    // which is why the reference above carries `None` too.
                    credential_binding_ref: None,
                };
                let outcome = match crate::resources::submit(
                    &mut *tx,
                    &reference,
                    &submitted_by,
                    &registrant,
                )
                .await
                {
                    Ok(outcome) => outcome,
                    // A store fault is the server's problem and must not be
                    // reported as though the caller's input were wrong
                    // (`.7.4.2`); every other variant IS about the input.
                    Err(crate::resources::ReferenceError::Storage(cause)) => {
                        return Err(ThreadError::CorruptState(cause.to_string()))
                    }
                    Err(error) => return Err(ThreadError::InvalidCommand(error.to_string())),
                };
                registered[index] = Some(outcome.resource_id.clone());
                evidence_refs.push(RegisteredEvidenceRef {
                    uri: citation.uri.clone(),
                    digest: citation.digest.clone(),
                    note: citation.note.clone(),
                    resource_id: outcome.resource_id,
                });
            }
            // `.11.14.3.1` (ROADMAP §13.2 step 6): the `assess` step's payload.
            // Every gate below already existed somewhere; what was missing was
            // the step that composes them, which is why two shipped profiles
            // declared `assess` and nothing could execute on it.
            let recorded_assessment = if body.kind == ContributionKind::Assessment {
                let Some(input) = body.assessment.as_ref() else {
                    return Err(ThreadError::InvalidCommand(
                        "an `assessment` contribution requires an `assessment` payload".to_string(),
                    ));
                };
                if step != Some("assess") {
                    return Err(ThreadError::InvalidCommand(format!(
                        "the `assessment` contribution requires the current step to be `assess` \
                         (it is `{}`)",
                        step.unwrap_or("none")
                    )));
                }
                // The claim is named by a digest the SERVER computed, and it
                // must be a claim of THIS thread — the same check an evidence
                // request already gets, and the reason the identifier cannot be
                // invented the way the standalone route's `claim_id` can.
                if !claim_exists_in_thread(&mut *tx, tenant_id, thread_id, &input.claim_digest)
                    .await
                    .map_err(|e| ThreadError::CorruptState(e.to_string()))?
                {
                    return Err(ThreadError::InvalidCommand(format!(
                        "claim digest `{}` is not a claim of this thread",
                        input.claim_digest
                    )));
                }
                // The evidence must be evidence this tenant ACQUIRED. Without
                // this, an assessment would be a way to learn that a snapshot
                // exists — the enumeration `.11.14.1` closed on the read side.
                if !crate::snapshots::is_cited_by(
                    &mut *tx,
                    &input.snapshot_id,
                    &tenant_id.to_string(),
                )
                .await
                .map_err(|e| ThreadError::CorruptState(e.to_string()))?
                {
                    return Err(ThreadError::InvalidCommand(format!(
                        "snapshot `{}` is not cited by this tenant — assess evidence this \
                         deliberation acquired",
                        input.snapshot_id
                    )));
                }
                // The store owns the §12.7 vocabulary, the excerpt validation
                // against the acquired bytes, and the replay. It runs on THIS
                // transaction, so the contribution event and the assessment row
                // commit together or not at all.
                let submission = crate::claims::AssessmentSubmission {
                    claim_id: input.claim_digest.clone(),
                    snapshot_id: input.snapshot_id.clone(),
                    assessment: input.assessment.clone(),
                    author: principal.to_owned(),
                    excerpt: input.excerpt.clone(),
                    selector: input.selector.clone(),
                    rationale: input.rationale.clone(),
                    source_authority: input.source_authority.clone(),
                    freshness: input.freshness.clone(),
                    independence: input.independence.clone(),
                    uncertainty: input.uncertainty.clone(),
                };
                // The `thread` namespace: this identifier is a digest the server
                // minted and membership-checked above, which is what makes it
                // a different kind of identifier from the standalone route's
                // caller label (`.11.14.3.3`).
                match crate::claims::submit(
                    &mut *tx,
                    &submission,
                    &tenant_id.to_string(),
                    crate::claims::ClaimNamespace::Thread,
                )
                .await
                {
                    Ok(assessment_id) => Some(assessment_id),
                    // A store fault is the server's problem and must not be
                    // reported as though the caller's input were wrong
                    // (`.7.4.2`); every other variant IS about the input.
                    Err(crate::claims::AssessmentError::Storage(cause)) => {
                        return Err(ThreadError::CorruptState(cause.to_string()))
                    }
                    Err(error) => return Err(ThreadError::InvalidCommand(error.to_string())),
                }
            } else {
                None
            };
            // `.2.2` (ADR-029): the digest is SERVER-computed over the claim
            // content — the client never supplies it, so an objection can
            // only name a digest the server derived.
            let claims: Vec<ClaimRecord> = body
                .claims
                .iter()
                .map(|c| ClaimRecord {
                    content: c.content.clone(),
                    digest: crate::fetcher::digest_sha256_hex(c.content.as_bytes()),
                })
                .collect();
            projection.structured_claims += claims.len() as u64;
            projection.contributions += 1;
            if let Some(choice) = cast {
                projection.ballots.insert(principal.to_string(), choice);
            }
            // `.2.3` (ADR-029): a contribution posted while the CURRENT step is
            // `blind_solicit` is blind — the marker rides the event; the read
            // surface defers its content until the commitment point.
            let blind = projection
                .workflow_steps
                .get(projection.workflow_step)
                .map(|s| s.as_str())
                == Some("blind_solicit");
            (
                EVENT_CONTRIBUTED,
                with_nul_positions(
                    json!({
                        "operation": OP_CONTRIBUTE,
                        "thread_id": thread_id.to_string(),
                        "tenant_id": tenant_id.to_string(),
                        "actor_principal_id": principal,
                        "author": principal,
                        "content": body.content,
                        "kind": body.kind,
                        "evidence_refs": evidence_refs,
                        "claims": claims,
                        "target_claim_digest": body.target_claim_digest,
                        "ref_event_id": body.ref_event_id,
                        "synthesis": body.synthesis,
                        "ballot": cast.map(|choice| json!({ "choice": choice })),
                        // The rule is the THREAD's, derived (`.8.1.1.3`): null when the
                        // thread declared none, never an adjudicator's word.
                        "verdict": body.verdict.as_ref().map(|v| json!({
                            "target_digest": v.target_digest,
                            "rule": projection.decision_rule.map(|r| r.as_str()),
                            "outcome": v.outcome.canonical(),
                        })),
                        "assessment": body.assessment.as_ref().map(|a| json!({
                            "claim_digest": a.claim_digest,
                            "snapshot_id": a.snapshot_id,
                            "assessment": a.assessment,
                            "excerpt": a.excerpt,
                            "rationale": a.rationale,
                            "selector": a.selector,
                            "assessment_id": recorded_assessment,
                        })),
                        "round": projection.current_round,
                        "blind": blind,
                    }),
                    &body.nul_positions,
                ),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_CHALLENGE => {
            let body: ChallengeBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            require_open(&projection, "challenge")?;
            ensure_participant(&projection, principal)?;
            match event_type_in_thread(&mut *tx, tenant_id, thread_id, &body.target_event_id)
                .await
                .map_err(|e| ThreadError::CorruptState(e.to_string()))?
            {
                Some(t) if t == EVENT_CONTRIBUTED => {}
                Some(t) => {
                    return Err(ThreadError::InvalidCommand(format!(
                        "challenge target `{}` is a `{t}` event, not a contribution",
                        body.target_event_id
                    )))
                }
                None => {
                    return Err(ThreadError::InvalidCommand(format!(
                        "challenge target `{}` does not exist in this thread",
                        body.target_event_id
                    )))
                }
            }
            // `.2.3` (ADR-029): a NON-AUTHOR cannot target a still-blind
            // contribution — the objection would name content the challenger
            // cannot read. The author (and the post-commitment readers) may.
            // The commitment point: a later round-advance that committed the
            // blind phase, or the close/cancel.
            let (target_body, target_version) = event_body_and_version_in_thread(
                &mut *tx,
                tenant_id,
                thread_id,
                &body.target_event_id,
            )
            .await
            .map_err(|e| ThreadError::CorruptState(e.to_string()))?
            .ok_or_else(|| {
                ThreadError::InvalidCommand(format!(
                    "challenge target `{}` does not exist in this thread",
                    body.target_event_id
                ))
            })?;
            if target_body.get("blind").and_then(|b| b.as_bool()) == Some(true)
                && target_body.get("author").and_then(|a| a.as_str()) != Some(principal)
                && !blind_phase_committed(&mut *tx, tenant_id, thread_id, target_version)
                    .await
                    .map_err(|e| ThreadError::CorruptState(e.to_string()))?
            {
                return Err(ThreadError::InvalidCommand(format!(
                    "challenge target `{}` is blind until the round advance",
                    body.target_event_id
                )));
            }
            // `.2.2` (ADR-029): the structured objection names ONE claim inside
            // the target contribution — a digest that is not among the target's
            // server-computed claim digests is the typed refusal (the digest is
            // never matched against client-supplied text).
            if let Some(claim_digest) = body.claim_digest.clone() {
                let claims: Vec<ClaimRecord> = target_body
                    .get("claims")
                    .and_then(|c| serde_json::from_value(c.clone()).ok())
                    .unwrap_or_default();
                if !claims.iter().any(|c| c.digest == claim_digest) {
                    return Err(ThreadError::InvalidCommand(format!(
                        "claim digest `{claim_digest}` is not a claim of contribution `{}`",
                        body.target_event_id
                    )));
                }
            }
            projection.open_challenges += 1;
            (
                EVENT_CHALLENGED,
                json!({
                    "operation": OP_CHALLENGE,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "author": principal,
                    "target_event_id": body.target_event_id,
                    "claim_digest": body.claim_digest,
                    "content": body.content,
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_REVISE => {
            let body: ReviseBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            check_nul_positions(&body.content, &body.nul_positions)?;
            require_open(&projection, "revise")?;
            ensure_participant(&projection, principal)?;
            match event_type_in_thread(&mut *tx, tenant_id, thread_id, &body.target_event_id)
                .await
                .map_err(|e| ThreadError::CorruptState(e.to_string()))?
            {
                Some(t) if t == EVENT_CHALLENGED => {}
                Some(t) => {
                    return Err(ThreadError::InvalidCommand(format!(
                        "revision target `{}` is a `{t}` event, not a challenge",
                        body.target_event_id
                    )))
                }
                None => {
                    return Err(ThreadError::InvalidCommand(format!(
                        "revision target `{}` does not exist in this thread",
                        body.target_event_id
                    )))
                }
            }
            projection.open_challenges = projection.open_challenges.saturating_sub(1);
            projection.revisions += 1;
            (
                EVENT_REVISED,
                with_nul_positions(
                    json!({
                        "operation": OP_REVISE,
                        "thread_id": thread_id.to_string(),
                        "tenant_id": tenant_id.to_string(),
                        "actor_principal_id": principal,
                        "author": principal,
                        "target_event_id": body.target_event_id,
                        "content": body.content,
                    }),
                    &body.nul_positions,
                ),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_CLOSE => {
            let body: CloseBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            // `SIGNOFF-REPAIR.8.1.1.2` (§13.2 step 11): under a declared rule
            // the outcome is DERIVED — counted from the ballots, or from who
            // closes — and an asserted outcome that disagrees is refused. With
            // no rule it stays the closer's word, and the event now says so.
            let tally = tally_of(&projection);
            let closed = crate::decisions::classify_close(
                projection.decision_rule,
                projection.approval_threshold,
                &tally,
                principal == projection.created_by,
                body.outcome,
            )
            .map_err(|refusal| ThreadError::InvalidCommand(refusal.to_string()))?;
            let outcome = closed.outcome;
            // `.2.4.1` (the `.1.5.3` refusal, generalized to the family): a
            // DECISION-family terminal must not carry an unresolved register —
            // listing the items that prevented a decision while claiming one
            // would be dishonest. The failure family accepts it.
            if outcome.is_decision_family() && !body.unresolved.is_empty() {
                return Err(ThreadError::InvalidCommand(
                    "a decision terminal cannot carry unresolved items — name a failure terminal \
                     (deadlocked, no_quorum, insufficient_evidence, budget_exhausted, expired, \
                     cancelled, human_decision_required, unsafe_to_continue)"
                        .to_string(),
                ));
            }
            // Fold open → closing → terminal (both core edges validated; one
            // terminal event records the result). A thread already `closing`
            // only finalizes. The terminal state is the OUTCOME family: the
            // decision family → closed, the failure family → the honest
            // `Inconclusive` state (the core machine's edge, `.1.5.3`).
            let terminal = match projection.state {
                ThreadState::Open => {
                    ThreadState::Open
                        .apply(ThreadTransition::BeginClose)
                        .map_err(ThreadError::InvalidTransition)?;
                    if outcome.is_decision_family() {
                        ThreadState::Closing
                            .apply(ThreadTransition::FinalizeClose)
                            .expect("finalize_close from closing is deterministic")
                    } else {
                        ThreadState::Closing
                            .apply(ThreadTransition::FinalizeInconclusive)
                            .expect("finalize_inconclusive from closing is deterministic")
                    }
                }
                ThreadState::Closing => {
                    if outcome.is_decision_family() {
                        ThreadState::Closing
                            .apply(ThreadTransition::FinalizeClose)
                            .expect("finalize_close from closing is deterministic")
                    } else {
                        ThreadState::Closing
                            .apply(ThreadTransition::FinalizeInconclusive)
                            .expect("finalize_inconclusive from closing is deterministic")
                    }
                }
                other => {
                    return Err(ThreadError::InvalidTransition(TransitionError {
                        aggregate: "Thread",
                        from: other.as_str(),
                        event: "close",
                    }))
                }
            };
            projection.state = terminal;
            projection.close_reason = Some(body.reason.clone());
            // The canonical terminal persists; the legacy words never do.
            projection.close_outcome = Some(outcome.canonical().to_string());
            projection.close_provenance = Some(closed.provenance);
            // The profile's terminal step (the ADR-016 sequence's last).
            projection.workflow_step = projection.workflow_steps.len().saturating_sub(1);
            (
                EVENT_CLOSED,
                json!({
                    "operation": OP_CLOSE,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "reason": body.reason,
                    "outcome": outcome.canonical(),
                    "outcome_provenance": closed.provenance,
                    "decision_rule": projection.decision_rule,
                    "tally": counts_ballots(&projection).then_some(tally),
                    "unresolved": body.unresolved,
                    "minority_report": body.minority_report,
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        OP_CANCEL => {
            let body: CancelBody = serde_json::from_value(body.clone())
                .map_err(|e| ThreadError::InvalidCommand(e.to_string()))?;
            // The abandonment terminal (`PHASE-1.1.3`): `open` or `closing` →
            // `cancelled`, one core-machine edge, one event, reason preserved.
            // Distinct from a decided close; the two terminals never mix.
            let cancelled = match projection.state {
                ThreadState::Open => ThreadState::Open
                    .apply(ThreadTransition::Cancel)
                    .map_err(ThreadError::InvalidTransition)?,
                ThreadState::Closing => ThreadState::Closing
                    .apply(ThreadTransition::Cancel)
                    .map_err(ThreadError::InvalidTransition)?,
                other => {
                    return Err(ThreadError::InvalidTransition(TransitionError {
                        aggregate: "Thread",
                        from: other.as_str(),
                        event: "cancel",
                    }))
                }
            };
            projection.state = cancelled;
            projection.cancel_reason = Some(body.reason.clone());
            (
                EVENT_CANCELLED,
                json!({
                    "operation": OP_CANCEL,
                    "thread_id": thread_id.to_string(),
                    "tenant_id": tenant_id.to_string(),
                    "actor_principal_id": principal,
                    "reason": body.reason,
                }),
                serde_json::to_value(&projection).expect("projection serializes"),
            )
        }
        other => {
            return Err(ThreadError::InvalidCommand(format!(
                "unknown thread operation `{other}`"
            )))
        }
    };

    Ok(PreparedCommand {
        event_id,
        event_type,
        event_body,
        next_state,
        result: success_result(thread_id, &event_id, event_type, projection.state),
        ceiling: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_invitation_dates_keep_their_precision_and_expire_at_equality() {
        let wire = json!({
            "invited_at": "2026-09-07T15:00:00.123456789Z",
            "expires_at": "2026-09-07T15:00:01.123456789Z",
        });
        let timed: InvitationMeta = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(&timed).unwrap(), wire);
        assert!(!invitation_is_expired(&timed, timed.invited_at));
        assert!(invitation_is_expired(&timed, timed.expires_at.unwrap()));

        let without_expiry: InvitationMeta = serde_json::from_value(json!({
            "invited_at": wire["invited_at"],
        }))
        .unwrap();
        assert!(!invitation_is_expired(
            &without_expiry,
            timed.expires_at.unwrap()
        ));
    }

    /// `SIGNOFF-REPAIR.4.4.10.3.1` — a claim rides the event body exactly when
    /// there is one: an ordinary contribution's body is unchanged, key and all.
    #[test]
    fn with_nul_positions_attaches_only_a_present_claim() {
        let body = serde_json::json!({ "content": "a\u{FFFD}b" });
        assert_eq!(with_nul_positions(body.clone(), &[]), body);
        assert_eq!(
            with_nul_positions(body, &[[1, 1]]),
            serde_json::json!({ "content": "a\u{FFFD}b", "nul_positions": [[1, 1]] })
        );
    }

    /// `SIGNOFF-REPAIR.4.4.10.3.1` — the claim is accepted exactly when it is
    /// canonical, in bounds and over U+FFFD only; each refusal names its rule.
    #[test]
    fn check_nul_positions_accepts_only_a_true_canonical_claim() {
        let r = '\u{FFFD}';
        let content: String = ['a', r, r, 'b', r, 'é', r].iter().collect();
        let ok = |runs: &[[u64; 2]]| check_nul_positions(&content, runs).is_ok();
        let why = |runs: &[[u64; 2]]| match check_nul_positions(&content, runs) {
            Err(ThreadError::InvalidCommand(m)) => m,
            other => panic!("expected a refusal, got {other:?}"),
        };
        assert!(ok(&[]));
        assert!(ok(&[[1, 2]]));
        assert!(ok(&[[1, 1]]), "a run may cover part of a U+FFFD stretch");
        assert!(
            ok(&[[1, 2], [4, 1], [6, 1]]),
            "the last scalar is in bounds"
        );
        assert!(
            ok(&[[2, 1], [4, 1]]),
            "a gap of one scalar keeps runs apart"
        );
        assert!(why(&[[1, 0]]).contains("empty"));
        assert!(why(&[[0, 1]]).contains("scalar 0 is not U+FFFD"));
        assert!(why(&[[1, 3]]).contains("scalar 3 is not U+FFFD"));
        assert!(why(&[[6, 2]]).contains("ends past"));
        assert!(why(&[[7, 1]]).contains("ends past"), "one past the end");
        assert!(
            why(&[[1, 1], [2, 1]]).contains("touches"),
            "adjacent runs are one"
        );
        assert!(why(&[[4, 1], [1, 1]]).contains("out of order"));
        assert!(
            why(&[[1, 2], [1, 2]]).contains("out of order"),
            "a repeated run"
        );
        assert!(why(&[[u64::MAX, 2]]).contains("overflows"));
        assert!(
            why(&[[5, 1]]).contains("scalar 5 is not U+FFFD"),
            "é counts as one scalar"
        );
    }

    /// The evaluator-access registry (`.1.4.3`): the dev registry qualifies
    /// `general` only — `confidential` has NO qualified evaluator, so the
    /// dispatch refuses (never a silent general).
    #[test]
    fn the_evaluator_registry_qualifies_general_only() {
        assert!(Classification::General.has_qualified_evaluator());
        assert!(
            !Classification::Confidential.has_qualified_evaluator(),
            "the dev registry registers no confidential-qualified evaluator"
        );
        assert_eq!(Classification::Confidential.as_str(), "confidential");
        assert_eq!(Classification::General.as_str(), "general");
    }

    /// The close fold validates BOTH core edges: a closed thread rejects a second
    /// close, and the projection lands on `closed` with the reason preserved.
    #[test]
    fn close_fold_is_deterministic_and_terminal() {
        // A pure check that the fold is the documented one (the DB-backed path is
        // covered by the live-PG `command_api` suite).
        let from_open = ThreadState::Open
            .apply(ThreadTransition::BeginClose)
            .unwrap()
            .apply(ThreadTransition::FinalizeClose)
            .unwrap();
        assert_eq!(from_open, ThreadState::Closed);
        assert!(ThreadState::Closed
            .apply(ThreadTransition::BeginClose)
            .is_err());
    }

    /// Budget specs fill unspecified dimensions from the defaults — every dimension
    /// of a dev thread's ceiling is metered (fail-closed reservation coverage).
    #[test]
    fn budget_spec_defaults_every_dimension() {
        let dims = ceiling_for(Some(&BudgetSpec {
            calls: Some(1),
            input_tokens: None,
            output_tokens: None,
            wall_clock_seconds: None,
        }));
        assert_eq!(dims.calls, Some(1));
        assert_eq!(dims.input_tokens, DEFAULT_BUDGET.input_tokens);
        assert_eq!(dims.output_tokens, DEFAULT_BUDGET.output_tokens);
        assert_eq!(dims.wall_clock_seconds, DEFAULT_BUDGET.wall_clock_seconds);

        let all_default = ceiling_for(None);
        assert_eq!(all_default, DEFAULT_BUDGET);
    }

    /// The create projection seats the creator as an accepted participant — the
    /// organizer can contribute and challenge without a separate accept verb.
    #[test]
    fn create_projection_seats_the_creator() {
        let tenant: TenantId = "ten_00000000-0000-7000-8000-000000000001".parse().unwrap();
        let thread: ThreadId = "thr_00000000-0000-7000-8000-000000000001".parse().unwrap();
        let prepared = prepare_create(
            &tenant,
            &thread,
            "hpr_00000000-0000-7000-8000-000000000001",
            &CreateBody {
                tenant_id: tenant,
                subject: "subject".to_string(),
                objective: "objective".to_string(),
                budget: None,
                classification: None,
                workflow_profile: None,
                routing_class: None,
                participant_rules: None,
                decision_rule: None,
                expected_artifact: None,
                lineage: None,
            },
            default_workflow_steps(),
            None,
        );
        let projection: ThreadProjection =
            serde_json::from_value(prepared.next_state).expect("projection parses");
        assert_eq!(projection.state, ThreadState::Open);
        assert_eq!(
            projection.participants["hpr_00000000-0000-7000-8000-000000000001"],
            ParticipationState::Accepted
        );
        // The `.1.1.3` defaults are stated, not empty: general / `quick_advice` /
        // explicit-invites-only.
        assert_eq!(projection.classification, Classification::General);
        assert_eq!(
            projection.workflow_profile,
            crate::workflows::DEFAULT_PROFILE_ID
        );
        assert_eq!(projection.cancel_reason, None);
        assert!(
            projection.participant_rules.allow_explicit_invites,
            "explicit invites on by default"
        );
        assert!(
            !projection.participant_rules.allow_join_requests,
            "join requests off by default"
        );
        assert_eq!(projection.ceiling_id, format!("ceil_{thread}"));
        assert_eq!(
            prepared.ceiling.as_ref().map(|(id, _)| id.as_str()),
            Some(format!("ceil_{thread}").as_str())
        );
        assert_eq!(prepared.event_type, EVENT_CREATED);
    }

    /// `SIGNOFF-REPAIR.11.14.3.7`: the citation de-duplication, falsified
    /// directly — because no product surface can see it.
    ///
    /// ⚠️ This test exists in this form for a measured reason. The live control
    /// can observe that N DISTINCT citations register N references, but a
    /// REPEATED pair produces one row either way: `resources::submit`'s replay
    /// returns the existing row, so the count is 1 with or without the
    /// de-duplication. A `pg_stat_user_tables` scan-counter instrument was
    /// written and discarded — it reported the same value against the repaired
    /// and the unrepaired handler, so its assertion could not fail, which is a
    /// control that measures nothing.
    #[test]
    fn the_citation_pairs_are_de_duplicated_by_pair_not_by_locator() {
        let cite = |uri: &str, digest: Option<&str>| EvidenceRef {
            uri: uri.to_owned(),
            digest: digest.map(str::to_owned),
            note: None,
        };

        // Distinct locators: every citation registers.
        let distinct = [
            cite("https://a.example/1", None),
            cite("https://a.example/2", None),
            cite("https://a.example/3", None),
        ];
        assert_eq!(
            super::first_citation_of_each_pair(&distinct),
            vec![0, 1, 2],
            "distinct pairs each register"
        );

        // The same pair repeated: one registration, and the repeats point AT it.
        let repeated = [
            cite("https://a.example/report", None),
            cite("https://a.example/report", None),
            cite("https://a.example/report", None),
        ];
        assert_eq!(
            super::first_citation_of_each_pair(&repeated),
            vec![0, 0, 0],
            "a repeated pair registers once"
        );

        // ⛔ Keyed on the PAIR. One locator at two digests is TWO references
        // (§12.6's changed page), and an implementation keyed on the locator
        // alone would answer `[0, 0, 0, 0]` here.
        let a = "sha256:aaaa";
        let b = "sha256:bbbb";
        let pairs = [
            cite("https://a.example/page", Some(a)),
            cite("https://a.example/page", Some(b)),
            cite("https://a.example/page", Some(a)),
            cite("https://a.example/page", None),
        ];
        assert_eq!(
            super::first_citation_of_each_pair(&pairs),
            vec![0, 1, 0, 3],
            "the pair is the key: two digests and the unpinned form are three \
             references, and the repeat of the first points at it"
        );

        // The order is preserved and the length matches, which is what keeps the
        // RECORD undeduplicated: one answer per citation, in order.
        assert_eq!(super::first_citation_of_each_pair(&[]).len(), 0);
        assert_eq!(
            super::first_citation_of_each_pair(&repeated).len(),
            repeated.len()
        );
    }

    fn steps(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| (*s).to_owned()).collect()
    }

    /// `SIGNOFF-REPAIR.8.1.1.2`: the create boundary's pure refusals.
    /// §10.7's depth and cycle controls, decided from the parent's stored
    /// lineage: a declared cause must be a thread the role participates in, a
    /// role cannot rejoin its own chain, and no chain grows past the limit.
    #[test]
    fn an_autonomous_initiation_is_bounded_by_depth_and_refuses_a_cycle() {
        let parent_id = ThreadId::new();
        let mut parent: ThreadProjection = serde_json::from_value(
            prepare_create(
                &TenantId::new(),
                &parent_id,
                "hpr_00000000-0000-7000-8000-000000000001",
                &CreateBody {
                    tenant_id: TenantId::new(),
                    subject: "s".into(),
                    objective: "o".into(),
                    budget: None,
                    classification: None,
                    workflow_profile: None,
                    routing_class: None,
                    participant_rules: None,
                    decision_rule: None,
                    expected_artifact: None,
                    lineage: None,
                },
                default_workflow_steps(),
                None,
            )
            .next_state,
        )
        .unwrap();
        assert_eq!(
            parent.autonomous_depth, 0,
            "a human-created thread is depth 0"
        );

        // No declared cause: a new chain at depth 1.
        let root = auto_lineage("rol_a", None, MAX_AUTONOMOUS_DEPTH).unwrap();
        assert_eq!(
            (root.depth, root.caused_by, root.initiators.as_slice()),
            (1, None, &["rol_a".to_owned()][..])
        );

        // A cause the role does not participate in is refused.
        let site = MAX_AUTONOMOUS_DEPTH;
        assert_eq!(
            auto_lineage("rol_a", Some((&parent_id, &parent)), site),
            Err(LineageRefusal::NotAParticipant)
        );
        parent
            .participants
            .insert("rol_a".into(), ParticipationState::Accepted);
        let child = auto_lineage("rol_a", Some((&parent_id, &parent)), site).unwrap();
        assert_eq!((child.depth, child.caused_by), (1, Some(parent_id)));

        // The chain carries its initiators: rejoining is a cycle.
        parent.autonomous_depth = 2;
        parent.autonomous_initiators = vec!["rol_a".into(), "rol_b".into()];
        assert_eq!(
            auto_lineage("rol_a", Some((&parent_id, &parent)), site),
            Err(LineageRefusal::Cycle {
                role: "rol_a".into()
            })
        );

        // The depth limit is inclusive: MAX is reachable, MAX + 1 is not.
        parent
            .participants
            .insert("rol_c".into(), ParticipationState::Accepted);
        let deepest = auto_lineage("rol_c", Some((&parent_id, &parent)), site).unwrap();
        assert_eq!(deepest.depth, MAX_AUTONOMOUS_DEPTH);
        assert_eq!(deepest.initiators, ["rol_a", "rol_b", "rol_c"]);
        parent.autonomous_depth = MAX_AUTONOMOUS_DEPTH;
        assert_eq!(
            auto_lineage("rol_c", Some((&parent_id, &parent)), site),
            Err(LineageRefusal::TooDeep {
                depth: MAX_AUTONOMOUS_DEPTH + 1,
                ceiling: site,
            })
        );

        // A grant's own ceiling is lower than the site's: the same parent at
        // depth 2 admits depth 3 under the site ceiling and refuses it under a
        // grant ceiling of 2 — and the refusal names the ceiling in force.
        parent.autonomous_depth = 2;
        assert_eq!(
            auto_lineage("rol_c", Some((&parent_id, &parent)), 2),
            Err(LineageRefusal::TooDeep {
                depth: 3,
                ceiling: 2
            })
        );
        assert!(LineageRefusal::TooDeep {
            depth: 3,
            ceiling: 2
        }
        .to_string()
        .contains("maximum of 2"));
        // A chain-starting initiation is depth 1, so a ceiling of 1 admits it.
        assert_eq!(auto_lineage("rol_d", None, 1).unwrap().depth, 1);
    }

    /// The expected artifact is optional, but a value that is present must say
    /// something: blank, over-long and control-bearing values are refused.
    #[test]
    fn an_expected_artifact_is_refused_blank_overlong_or_with_control_characters() {
        assert!(validate_expected_artifact("a go/no-go recommendation\nwith evidence").is_ok());
        for bad in [
            "",
            "   \n\t",
            "bell\u{7}",
            &"x".repeat(EXPECTED_ARTIFACT_MAX_CHARS + 1),
        ] {
            assert!(
                matches!(
                    validate_expected_artifact(bad),
                    Err(ThreadError::InvalidCommand(_))
                ),
                "{bad:?} must be refused"
            );
        }
        assert!(validate_expected_artifact(&"é".repeat(EXPECTED_ARTIFACT_MAX_CHARS)).is_ok());
    }

    #[test]
    fn a_declared_rule_is_refused_when_nothing_could_evaluate_it() {
        for rule in [DecisionRule::RoleWeighted, DecisionRule::HumanCommittee] {
            let err = validate_declared_rule(rule, &steps(&["vote"])).unwrap_err();
            assert!(
                err.to_string().contains("SIGNOFF-REPAIR.8.1.1.4.1"),
                "the refusal names the deferred leaf that owns the design: {err}"
            );
        }
        let err = validate_declared_rule(DecisionRule::Unanimity, &steps(&["solicit", "decide"]))
            .unwrap_err();
        assert!(err.to_string().contains("no `vote` step"), "{err}");
        assert!(
            validate_declared_rule(DecisionRule::Unanimity, &steps(&["solicit", "vote"])).is_ok()
        );
        assert!(
            validate_declared_rule(DecisionRule::OwnerDecides, &steps(&["solicit", "decide"]))
                .is_ok(),
            "a rule that counts no ballots needs no vote step"
        );
    }

    /// A profile whose first step is `vote` fixes the electorate at creation,
    /// and only under a rule that counts ballots.
    #[test]
    fn the_electorate_is_fixed_when_the_vote_step_is_entered() {
        let tenant: TenantId = "ten_00000000-0000-7000-8000-000000000001".parse().unwrap();
        let thread: ThreadId = "thr_00000000-0000-7000-8000-000000000001".parse().unwrap();
        let creator = "hpr_00000000-0000-7000-8000-000000000001";
        let body = |rule| CreateBody {
            tenant_id: tenant,
            subject: "s".into(),
            objective: "o".into(),
            budget: None,
            classification: None,
            workflow_profile: None,
            routing_class: None,
            participant_rules: None,
            decision_rule: rule,
            expected_artifact: None,
            lineage: None,
        };
        let declared = |rule| DeclaredRule {
            rule,
            threshold: None,
            charter_digest: "sha256:00".into(),
        };
        let projection = |prepared: PreparedCommand| -> ThreadProjection {
            serde_json::from_value(prepared.next_state).unwrap()
        };
        let counted = projection(prepare_create(
            &tenant,
            &thread,
            creator,
            &body(Some(DecisionRule::Unanimity)),
            steps(&["vote"]),
            Some(declared(DecisionRule::Unanimity)),
        ));
        assert_eq!(
            counted.electorate,
            Some(BTreeSet::from([creator.to_owned()]))
        );
        assert_eq!(counted.charter_digest.as_deref(), Some("sha256:00"));
        let uncounted = projection(prepare_create(
            &tenant,
            &thread,
            creator,
            &body(Some(DecisionRule::OwnerDecides)),
            steps(&["vote"]),
            Some(declared(DecisionRule::OwnerDecides)),
        ));
        assert_eq!(
            uncounted.electorate, None,
            "owner_decides counts no ballots"
        );
    }

    /// `SIGNOFF-REPAIR.11.4.7.2.1.3.1`: the moderator's seat over every verb.
    #[test]
    fn a_moderator_may_only_moderate() {
        let m = "rol_00000000-0000-7000-8000-00000000000m";
        let kind = |k: &str| json!({ "kind": k });
        for k in [
            "classify",
            "request_clarification",
            "propose_close",
            "draft_summary",
            "identify_unanswered",
        ] {
            assert!(moderator_may(m, OP_CONTRIBUTE, &kind(k)).is_ok(), "{k}");
        }
        assert!(moderator_may(m, OP_ACCEPT_INVITATION, &json!({})).is_ok());
        assert!(moderator_may(m, OP_DECLINE_INVITATION, &json!({})).is_ok());

        let refused = |op: &str, body: Value, clause: &str| {
            let err = moderator_may(m, op, &body).expect_err(op).to_string();
            assert!(err.contains(clause), "{op} names `{clause}`: {err}");
        };
        refused(OP_CONTRIBUTE, kind("ballot"), "add a vote");
        refused(OP_CONTRIBUTE, kind("verdict"), "add a vote");
        refused(
            OP_CONTRIBUTE,
            kind("evidence_reference"),
            "fabricate evidence",
        );
        refused(OP_CONTRIBUTE, kind("assessment"), "fabricate evidence");
        refused(OP_CONTRIBUTE, json!({}), "no position of its own");
        refused(OP_CONTRIBUTE, kind("claim"), "no position of its own");
        refused(OP_REVISE, json!({}), "change a proposal");
        refused(OP_CHALLENGE, json!({}), "no position of its own");
        for op in [OP_INVITE, OP_REMOVE_PARTICIPANT, OP_JOIN] {
            refused(op, json!({}), "change the electorate");
        }
        refused(OP_ADVANCE_ROUND, json!({}), "propose_close");
        for op in [OP_CLOSE, OP_CANCEL] {
            refused(op, json!({}), "change its quorum");
        }
    }
}

/// Command schemas and the operation catalogue, derived from authored body types.
/// Export ignored local files with `cargo test -p reasonbraid-server --lib
/// write_command_schemas -- --ignored`. ADR-036 still requires a new
/// `PROTOCOL_VERSION` when a core field changes.
#[cfg(test)]
mod published_schemas {
    use super::*;
    use schemars::{schema_for, Schema};
    use serde_json::{json, Value};

    /// Each operation and the schema its body type generates now.
    fn operations() -> Vec<(&'static str, Schema)> {
        vec![
            (OP_CREATE, schema_for!(CreateBody)),
            (OP_INVITE, schema_for!(InviteBody)),
            (OP_ACCEPT_INVITATION, schema_for!(AcceptInvitationBody)),
            (OP_DECLINE_INVITATION, schema_for!(DeclineInvitationBody)),
            (OP_REMOVE_PARTICIPANT, schema_for!(RemoveParticipantBody)),
            (OP_JOIN, schema_for!(JoinBody)),
            (OP_ADVANCE_ROUND, schema_for!(AdvanceRoundBody)),
            (OP_CONTRIBUTE, schema_for!(ContributeBody)),
            (OP_CHALLENGE, schema_for!(ChallengeBody)),
            (OP_REVISE, schema_for!(ReviseBody)),
            (OP_CLOSE, schema_for!(CloseBody)),
            (OP_CANCEL, schema_for!(CancelBody)),
        ]
    }

    /// The catalogue as it should read: the version, the envelope, and each
    /// operation's endpoint and body schema.
    fn catalogue() -> Value {
        let operations: Vec<Value> = operations()
            .into_iter()
            .map(|(operation, _)| {
                let endpoint = if operation == OP_CREATE {
                    "POST /v1/threads"
                } else {
                    "POST /v1/threads/{thread_id}/commands"
                };
                json!({
                    "operation": operation,
                    "endpoint": endpoint,
                    "body_schema": format!("{operation}.schema.json"),
                })
            })
            .collect();
        json!({
            "protocol_version": reasonbraid_core::PROTOCOL_VERSION,
            "serves": {
                "min": reasonbraid_core::PREVIOUS_PROTOCOL_VERSION,
                "max": reasonbraid_core::PROTOCOL_VERSION,
            },
            "envelope_schema": "crates/reasonbraid-core/schema/command-envelope.schema.json",
            "previous_envelope_schema": "crates/reasonbraid-core/schema/0.4/command-envelope.schema.json",
            "operations": operations,
        })
    }

    #[test]
    fn command_schemas_keep_the_published_vocabulary_strict() {
        let contracts: &[(&str, &[&str], &[&str])] = &[
            (
                OP_CREATE,
                &[
                    "tenant_id",
                    "subject",
                    "objective",
                    "budget",
                    "classification",
                    "workflow_profile",
                    "routing_class",
                    "participant_rules",
                    "decision_rule",
                    "expected_artifact",
                ],
                &["tenant_id", "subject", "objective"],
            ),
            (
                OP_INVITE,
                &["tenant_id", "agent_role", "expires_in_seconds", "seat"],
                &["tenant_id", "agent_role"],
            ),
            (OP_ACCEPT_INVITATION, &["tenant_id"], &["tenant_id"]),
            (OP_DECLINE_INVITATION, &["tenant_id"], &["tenant_id"]),
            (
                OP_REMOVE_PARTICIPANT,
                &["tenant_id", "participant"],
                &["tenant_id", "participant"],
            ),
            (OP_JOIN, &["tenant_id"], &["tenant_id"]),
            (OP_ADVANCE_ROUND, &["tenant_id"], &["tenant_id"]),
            (
                OP_CONTRIBUTE,
                &[
                    "tenant_id",
                    "content",
                    "kind",
                    "evidence_refs",
                    "claims",
                    "target_claim_digest",
                    "verdict",
                    "assessment",
                    "ref_event_id",
                    "synthesis",
                    "ballot",
                    "nul_positions",
                ],
                &["tenant_id", "content"],
            ),
            (
                OP_CHALLENGE,
                &["tenant_id", "target_event_id", "content", "claim_digest"],
                &["tenant_id", "target_event_id", "content"],
            ),
            (
                OP_REVISE,
                &["tenant_id", "target_event_id", "content", "nul_positions"],
                &["tenant_id", "target_event_id", "content"],
            ),
            (
                OP_CLOSE,
                &[
                    "tenant_id",
                    "reason",
                    "outcome",
                    "unresolved",
                    "minority_report",
                ],
                &["tenant_id", "reason"],
            ),
            (
                OP_CANCEL,
                &["tenant_id", "reason"],
                &["tenant_id", "reason"],
            ),
        ];
        let generated = operations();
        assert_eq!(generated.len(), contracts.len());
        for (operation, fields, required) in contracts {
            let (_, schema) = generated
                .iter()
                .find(|(name, _)| name == operation)
                .expect("each authored contract has a schema");
            crate::published::assert_object_contract(
                &serde_json::to_value(schema).unwrap(),
                fields,
                required,
            );
        }
    }

    /// `PHASE-8.6.3.6`: the descriptions speak to someone without this
    /// repository: no task leaf, backlog number or Rust item (`crate::published`).
    #[test]
    fn the_published_descriptions_speak_to_an_outside_reader() {
        let mut internal = Vec::new();
        for (operation, schema) in operations() {
            let published = serde_json::to_value(schema).unwrap();
            internal.extend(
                crate::published::internal_references(&published)
                    .into_iter()
                    .map(|description| format!("{operation}: {description}")),
            );
        }
        assert!(
            internal.is_empty(),
            "{} description(s) cite the codebase:\n{}",
            internal.len(),
            internal.join("\n---\n")
        );
    }

    /// The catalogue names every operation this module defines, read from the
    /// source rather than listed, so a new `OP_` constant cannot ship unpublished.
    #[test]
    fn the_catalogue_names_every_operation() {
        let source = include_str!("threads.rs");
        let defined: std::collections::BTreeSet<&str> = source
            .lines()
            .filter_map(|line| line.strip_prefix("pub const OP_"))
            .filter_map(|rest| rest.split('"').nth(1))
            .collect();
        let catalogue = catalogue();
        assert_eq!(
            catalogue["protocol_version"],
            reasonbraid_core::PROTOCOL_VERSION
        );
        assert_eq!(
            catalogue["serves"]["min"],
            reasonbraid_core::PREVIOUS_PROTOCOL_VERSION
        );
        assert_eq!(
            catalogue["serves"]["max"],
            reasonbraid_core::PROTOCOL_VERSION
        );
        assert_eq!(
            catalogue["envelope_schema"],
            "crates/reasonbraid-core/schema/command-envelope.schema.json"
        );
        assert_eq!(
            catalogue["previous_envelope_schema"],
            "crates/reasonbraid-core/schema/0.4/command-envelope.schema.json"
        );
        let entries = catalogue["operations"].as_array().unwrap();
        assert_eq!(entries.len(), defined.len());
        let published: std::collections::BTreeSet<&str> = entries
            .iter()
            .map(|entry| {
                let operation = entry["operation"].as_str().unwrap();
                let endpoint = match operation {
                    "thread.create" => "POST /v1/threads",
                    "thread.invite"
                    | "thread.accept_invitation"
                    | "thread.decline_invitation"
                    | "thread.remove_participant"
                    | "thread.join"
                    | "thread.advance_round"
                    | "thread.contribute"
                    | "thread.challenge"
                    | "thread.revise"
                    | "thread.close"
                    | "thread.cancel" => "POST /v1/threads/{thread_id}/commands",
                    _ => panic!("operation has no published endpoint: {operation}"),
                };
                assert_eq!(entry["endpoint"], endpoint);
                assert_eq!(entry["body_schema"], format!("{operation}.schema.json"));
                operation
            })
            .collect();
        assert_eq!(
            defined.len(),
            12,
            "the operations this module defines: {defined:?}"
        );
        assert_eq!(
            defined, published,
            "an operation is defined and not published, or the reverse"
        );
    }

    /// `PHASE-8.6.3.4`: the published protocol page's command example is a
    /// current command: an envelope at this protocol version whose body is a
    /// `thread.create` body.
    #[test]
    fn the_published_protocol_page_shows_a_current_command() {
        let page = include_str!("../../../docs/book/src/protocol.md");
        let example = page
            .split_once("<!-- command-example -->")
            .and_then(|(_, after)| after.split_once("```json\n"))
            .and_then(|(_, after)| after.split_once("```"))
            .map(|(block, _)| block)
            .expect("the page's command example");
        let envelope: reasonbraid_core::CommandEnvelope =
            serde_json::from_str(example).expect("the example is a command envelope");
        assert_eq!(
            envelope.protocol_version,
            reasonbraid_core::PROTOCOL_VERSION
        );
        assert_eq!(envelope.operation, OP_CREATE);
        serde_json::from_value::<CreateBody>(envelope.body)
            .expect("the example's body is a thread.create body");
    }

    #[test]
    #[ignore = "writes the published schemas; run after changing an operation's body"]
    fn write_command_schemas() {
        for (operation, generated) in operations() {
            crate::published::write_schema(
                "command",
                &format!("{operation}.schema.json"),
                &generated,
            );
        }
        crate::published::write_schema("command", "catalogue.json", &catalogue());
    }
}

/// `PHASE-8.6.5.2`: building the work item through [`reasonbraid_core::WorkItem`]
/// changed nothing on the wire. Each case is compared with the object the
/// hand-built `json!` produced before, so a node that read the old payload reads
/// this one.
#[cfg(test)]
mod typed_work_item {
    use super::*;
    use reasonbraid_core::{BudgetDimensions, ReservationReference, WorkKind};

    /// The payload exactly as the hand-built version wrote it.
    fn as_before(
        kind: &str,
        target_event_id: Option<&str>,
        reservation: Option<&ReservationReference>,
        reservation_reason: Option<&str>,
    ) -> Value {
        let mut payload = json!({
            "kind": kind,
            "agent_role": "rol_00000000-0000-7000-8000-000000000001",
            "subject": "a subject",
            "objective": "an objective",
            "reservation": reservation,
            "reservation_reason": reservation_reason,
            "allow_possible_duplicate": false,
        });
        if let Some(target) = target_event_id {
            payload["target_event_id"] = json!(target);
        }
        payload
    }

    #[test]
    fn the_typed_work_item_is_the_payload_it_replaced() {
        let reservation = ReservationReference {
            reservation_id: "res_1".to_string(),
            dimensions: BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(4000),
                output_tokens: Some(2000),
                wall_clock_seconds: Some(120),
            },
            issued_at: "2026-10-02T10:00:00Z".parse().unwrap(),
            expires_at: "2026-10-02T10:10:00Z".parse().unwrap(),
        };
        let role = "rol_00000000-0000-7000-8000-000000000001";
        for (kind, target, reservation, reason) in [
            (WorkKind::Contribute, None, Some(&reservation), None),
            (WorkKind::Revise, Some("evt_1"), Some(&reservation), None),
            (
                WorkKind::Contribute,
                None,
                None,
                Some("budget denied the dispatch: spent"),
            ),
        ] {
            let built = work_payload(
                kind,
                role,
                "a subject",
                "an objective",
                target,
                reservation,
                reason,
            );
            assert_eq!(built, as_before(kind.as_str(), target, reservation, reason));
            let read: reasonbraid_core::WorkItem = serde_json::from_value(built).unwrap();
            assert_eq!(read.kind, kind, "and it reads back as the type");
        }
    }
}
