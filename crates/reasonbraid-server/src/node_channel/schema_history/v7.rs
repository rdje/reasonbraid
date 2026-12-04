//! Preserved authored channel 7 contract declarations.
//!
//! Source revision: 5dd969899ccef3707d254554b914f04bcd0eadd4, before 6abd87cb
//! freezes these publications for channel 8. Node-channel source blob:
//! 8f034e1ac653acc73839245daa4471439604b6f6; work source blob:
//! 77f85107fd11a65693880bfc563af431a0a50e86. Application methods are omitted;
//! the preserved declarations reproduce the original schema. The original
//! Chrono fields use a local date-time schema; auxiliary Serialize derives on
//! enrollment/poll requests support test-only reuse.
//! Shared Extensions, reservation and versioned WorkReportV7 contracts remain
//! core sources. These test-only declarations are not a production decoder.

use reasonbraid_core::{Extensions, ReservationReference, UtcTimestamp};
use schemars::{json_schema, schema_for, JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Date-time shape published by the original schema recipe.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct HistoricalDateTime(UtcTimestamp);

impl JsonSchema for HistoricalDateTime {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "DateTime".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "format": "date-time" })
    }
}

// Leaves: .1.2.2.
/// The reconnect exchange (`§17.4` steps 2–3): the node reports its durable resume
/// facts and proves possession of its workload certificate's key; the server
/// replies with the replay, the reconciliation guidance, and a fresh lease (fencing
/// token + expiry).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HandshakeRequest {
    pub channel_version: u32,
    pub node_id: String,
    /// Highest command cursor the node has durably recorded.
    pub last_acked_cursor: i64,
    /// Local operations that have not reached a terminal state.
    pub pending_operations: Vec<String>,
    /// Attempts the node's recovery classified `outcome_unknown`.
    pub ambiguous_attempts: Vec<AmbiguousAttempt>,
    // Leaves: .1.2.1, .1.2.2.
    /// The node's workload certificate (hex DER) — the leaf the enrollment issued
    /// (or rotation refreshed).
    pub cert_der: String,
    /// ECDSA P-256 signature, hex-encoded, over the coverage bytes the published
    /// protocol page specifies (`docs/book/src/protocol.md`), made with the
    /// certificate's private key. A handshake without a valid proof is refused
    /// `401 unauthorized` before any ledger fact is read.
    pub proof_signature: String,
    // Leaves: SIGNOFF-REPAIR.4.2.2.
    /// A fresh value the node chooses for THIS request. It rides the signed
    /// coverage and is consumed once, so a captured request is refused the second
    /// time it is presented.
    pub nonce: String,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. It is not part of the signed bytes; the
    /// server decides nothing on it and, while no key is registered as
    /// preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

// Leaves: .1.2.2.
/// The rotate exchange: the node presents its CURRENT certificate and receives a
/// FRESH key + certificate for the same node id.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RotateRequest {
    pub channel_version: u32,
    pub node_id: String,
    pub cert_der: String,
    pub proof_signature: String,
    // Leaves: SIGNOFF-REPAIR.4.2.2.
    /// A fresh value the node chooses for this request, as on the handshake: it
    /// rides the signed coverage and is consumed once, so a captured rotation is
    /// refused the second time it is presented.
    pub nonce: String,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. It is not part of the signed bytes; the
    /// server decides nothing on it and, while no key is registered as
    /// preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RotateResponse {
    pub node_id: String,
    pub cert_der: String,
    pub key_der: String,
    pub cert_fingerprint: String,
    pub cert_expires_at: HistoricalDateTime,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// One ambiguous attempt the node reports for reconciliation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AmbiguousAttempt {
    pub attempt_id: String,
    pub operation_id: String,
}

// Leaves: .1.5.2.
/// One inbox row replayed to the node, in cursor order. The decision fields
/// (ADR-008) carry the ADMISSION decision the node caches: a row enqueued before
/// migration 0013 has none — the node treats that as fail-closed (no cached
/// decision, no dispatch).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub struct ReplayCommand {
    pub cursor: i64,
    pub command_id: String,
    pub tenant_id: String,
    pub thread_id: String,
    pub payload: Value,
    /// The admitting authorization record id.
    pub authz_ref: Option<String>,
    /// The policy digest the record bound.
    pub policy_digest: Option<String>,
    /// The decision time — the node-side freshness TTL runs from it.
    pub decided_at: Option<HistoricalDateTime>,
    /// The tenant's revocation epoch AT DECISION TIME (a later bump invalidates).
    pub revocation_epoch: Option<i64>,
}

/// Reconciliation guidance for one of the node's ambiguous attempts (`§11.4`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Directive {
    /// The server holds a receipt for this operation's event: the node's ambiguity is
    /// over — mark the attempt `reconciled` with the receipt as the evidence.
    Adjudicated {
        attempt_id: String,
        terminal: String,
        evidence: String,
    },
    /// The server holds no receipt and cannot decide: the attempt stays
    /// `outcome_unknown` until a provider proof or an operator adjudicates it.
    NeedsAdjudication { attempt_id: String, reason: String },
}

/// A server-held receipt for one of the node's pending operations — lets the node mark
/// its locally-emitted event acknowledged after a crash that lost the acknowledgement.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KnownEvent {
    pub operation_id: String,
    pub event_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HandshakeResponse {
    pub channel_version: u32,
    /// Highest cursor in this node's inbox ledger.
    pub current_cursor: i64,
    /// Inbox rows with `cursor > reported last_acked_cursor`, in cursor order.
    pub replay: Vec<ReplayCommand>,
    /// Adjudication for each ambiguous attempt the node reported.
    pub directives: Vec<Directive>,
    /// Server receipts covering the node's pending operations.
    pub known_events: Vec<KnownEvent>,
    /// The lease this handshake issued: the fresh fencing token (the only token
    /// that renews the lease or guards `events`/`ack`/`poll`) and its expiry.
    pub fencing_token: String,
    pub lease_expires_at: HistoricalDateTime,
    // Leaves: .2.2.
    /// The lease EPOCH this handshake's token was issued under: every fenced write
    /// carries it, so a stale session's writes and renewals are refused even when
    /// they race a newer handshake.
    pub lease_epoch: i64,
    // Leaves: SIGNOFF-REPAIR.5.3.5.3.2, .5.3.6.
    /// The CURRENT revocation epoch of every tenant this node may act for NOW — its
    /// own, and each tenant with an identity bound to it (ADR-008); the node adopts
    /// the set wholesale. The node stores them per tenant and
    /// evaluates each cached admission decision against ITS tenant's epoch at the
    /// dispatch boundary. Until this map the response carried one epoch, the node's
    /// own tenant's, and a node holding two tenants' work would have judged one
    /// tenant's admission by the other's revocations.
    pub revocation_epochs: BTreeMap<String, i64>,
    // Leaves: SIGNOFF-REPAIR.3.4.3.1.2.
    /// The server's own clock at the moment it answered. The node measures its
    /// offset against this and evaluates the server instants it was sent in the
    /// server's terms.
    pub server_time: HistoricalDateTime,
    // Leaves: SIGNOFF-REPAIR.5.3.5.1.1.
    /// How many OPEN recruitment calls, inside their join window, are offered to
    /// this node's role and unanswered by it — the prompt half of §10.5's
    /// advertisement. It is a NOTIFICATION, not work: an offer has no admission and
    /// nothing to run, so it never rides the inbox; the node reads the offers as
    /// its role (`GET /v1/calls/offered`). Zero when the node is not a role's node.
    pub offers_pending: i64,
    // Leaves: PHASE-8.6.4.4.
    /// The oldest and newest channel versions this server serves: in every
    /// answer to a version-6 handshake, and absent from an answer to version 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serves: Option<ChannelVersionRange>,
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

// Leaves: PHASE-8.6.4.4.
/// The channel versions a server serves (ADR-036 §4): its own, `max`, and the
/// one before it, `min`. A request in a version outside them is refused
/// `protocol_incompatible`, and the refusal's message names them.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChannelVersionRange {
    pub min: u32,
    pub max: u32,
}

/// A node-emitted event (a result, with its ORIGINAL id — `§17.4` step 5).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventSubmission {
    pub channel_version: u32,
    pub node_id: String,
    pub event_id: String,
    pub operation_id: String,
    pub payload: Value,
    /// The fencing token this node's latest handshake issued.
    pub fencing_token: String,
    // Leaves: .2.2.
    /// The lease epoch the fencing token was issued under: a write from a fenced
    /// epoch is refused even if its token check raced past a newer handshake.
    pub lease_epoch: i64,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. The server decides nothing on it and, while
    /// no key is registered as preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventReceipt {
    pub channel_version: u32,
    /// `false` when the server already holds this event id (a redelivery).
    pub accepted: bool,
    // Leaves: SIGNOFF-REPAIR.4.4.2.
    /// Present when the event was a work result the server REFUSED to fold: the
    /// receipt still commits — the node did emit it — but the node is told the work
    /// did not land, and why. Absent on a plain receipt, an applied result and a
    /// redelivery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<ResultRefusal>,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// Why the server refused to fold a node's work result: the stable §9.8 code
/// and the safe message the rejection was stored with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResultRefusal {
    pub code: String,
    pub message: String,
}

/// The node acknowledges that it durably holds commands up to `ack_cursor`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AckRequest {
    pub channel_version: u32,
    pub node_id: String,
    pub ack_cursor: i64,
    /// The fencing token this node's latest handshake issued.
    pub fencing_token: String,
    // Leaves: .2.2.
    /// The lease epoch the fencing token was issued under.
    pub lease_epoch: i64,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. The server decides nothing on it and, while
    /// no key is registered as preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AckResponse {
    pub channel_version: u32,
    /// Inbox rows this acknowledgement marked (idempotent: 0 on a re-ack).
    pub acknowledged: i64,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

// Leaves: .1.2.2.
/// The live delivery tail request. `poll` is a POST because the fencing token is a
/// credential and never rides a query string.
#[derive(Serialize, Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PollRequest {
    pub channel_version: u32,
    pub node_id: String,
    pub after_cursor: i64,
    /// The fencing token this node's latest handshake issued.
    pub fencing_token: String,
    // Leaves: .2.2.
    /// The lease epoch the fencing token was issued under.
    pub lease_epoch: i64,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. The server decides nothing on it and, while
    /// no key is registered as preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PollResponse {
    pub channel_version: u32,
    pub current_cursor: i64,
    pub commands: Vec<ReplayCommand>,
    // Leaves: SIGNOFF-REPAIR.5.3.5.3.2.
    /// Every held tenant's CURRENT revocation epoch, as the handshake carries it —
    /// the node's freshness reference for each cached admission decision, per
    /// tenant.
    pub revocation_epochs: BTreeMap<String, i64>,
    // Leaves: SIGNOFF-REPAIR.3.4.3.1.2.
    /// The server's own clock at the moment it answered. The node measures its
    /// offset against this and evaluates the server instants it was sent in the
    /// server's terms, instead of comparing them to its own clock and calling the
    /// difference staleness.
    pub server_time: HistoricalDateTime,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

// Leaves: backlog 13.
/// The lease renewal: a heartbeat extends a LIVE lease — the fencing token must be the
/// one the latest handshake issued. An expired or fenced lease is refused; only a fresh
/// handshake (a new certificate proof) restores it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeartbeatRequest {
    pub channel_version: u32,
    pub node_id: String,
    pub fencing_token: String,
    // Leaves: .2.2.
    /// The lease epoch the fencing token was issued under: the renewal only lands
    /// if the row STILL carries that epoch — a heartbeat racing a newer handshake
    /// loses instead of extending the new session.
    pub lease_epoch: i64,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. The server decides nothing on it and, while
    /// no key is registered as preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, PartialEq, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeartbeatResponse {
    pub channel_version: u32,
    /// Echoed: the fencing token the renewal was granted to (unchanged — the
    /// handshake is the only rotation point).
    pub fencing_token: String,
    pub lease_expires_at: HistoricalDateTime,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

// Leaves: SIGNOFF-REPAIR.4.1.4, .6.1, PHASE-8.6.3, .1.6.1.
/// The `POST /v1/nodes/enroll` body: the channel version, the one-time token an
/// administrator of the tenant issued (`POST /v1/nodes/enroll-tokens`), the
/// node's id, the host claim the token was bound to and the token's nonce. The
/// node proves itself afterwards with the workload certificate this enrolment
/// returns. The provider, model, harness and configuration the node starts with
/// ride the same body and are recorded as its incarnation when the node id is the
/// role id it serves (a plain `nod_…` node serves no role and records none).
#[derive(Serialize, Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = version_6_requires_its_version)]
pub struct NodeEnrollRequest {
    // Leaves: PHASE-8.6.4.5.1. Version 5's enrolment carried no version, so an
    // absent one is 5; `null` is refused rather than read as absent.
    /// The channel version this enrolment speaks. An absent version refers to
    /// retired version 5 and is refused with the supported range.
    #[serde(default, deserialize_with = "present_version")]
    #[schemars(with = "u32")]
    pub channel_version: Option<u32>,
    pub token_id: String,
    pub node_id: String,
    pub host_claim: String,
    pub nonce: String,
    // Leaves: PHASE-8.6.4, .6.4.5.1. Version 5's vocabulary only, so version 6's
    // schema leaves it out: since channel version 3 nothing reads the secret.
    /// Version 5 only: a secret the node chose, which the server stored and never
    /// read.
    #[serde(default)]
    #[schemars(skip)]
    pub key_secret: Option<String>,
    /// §8.1: the provider backend (e.g. `anthropic`, `openai`, `fake`).
    #[serde(default)]
    pub provider: Option<String>,
    /// §8.1: the model/harness version the node starts with.
    #[serde(default)]
    pub model: Option<String>,
    /// §8.1: the harness (the adapter family — `claude`, `codex`, `fake`, …).
    #[serde(default)]
    pub harness: Option<String>,
    /// §8.1: free-form configuration facts (stored verbatim, never interpreted).
    #[serde(default)]
    pub config: Option<Value>,
    // Leaves: PHASE-8.6.4.5.1.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6 and refused in version 5. The server decides nothing on it and, while
    /// no key is registered as preserved, stores none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct NodeEnrollResponse {
    pub node_id: String,
    pub host_id: String,
    // Leaves: .1.2.1.
    /// The issued workload leaf (hex DER): CN `node:<node_id>`, SAN = the token's
    /// host claim, 10-minute validity (ADR-007).
    pub cert_der: String,
    // Leaves: .1.2.1.
    /// The leaf's private key (hex DER) — server-generated, dev-escrowed (the
    /// trust-store stance; the Internet profile re-evaluates).
    pub key_der: String,
    // Leaves: .1.2.2.
    /// sha256 over the cert DER — the node-id → current-fingerprint binding the
    /// handshake gates on.
    pub cert_fingerprint: String,
    pub cert_expires_at: HistoricalDateTime,
    // Leaves: .1.6.1.
    /// The incarnation row this enrollment wrote — present when the node id is the
    /// role wire id it serves (a plain `nod_…` node serves no role and records no
    /// incarnation).
    pub incarnation_id: Option<String>,
    // Leaves: PHASE-8.6.4.5.1.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// Version 6's enrolment schema requires `channel_version`. The type cannot say
/// so, since an absent one is how version 5 is read, and version 5's schema is
/// the frozen copy.
fn version_6_requires_its_version(schema: &mut schemars::Schema) {
    if let Some(version) = schema
        .get_mut("properties")
        .and_then(|properties| properties.get_mut("channel_version"))
        .and_then(Value::as_object_mut)
    {
        version.remove("default");
    }
    if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
        required.insert(0, json!("channel_version"));
    }
}

/// `channel_version` when it is present: a number, never `null`, which would
/// otherwise read as absent and so as version 5.
fn present_version<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u32>, D::Error> {
    u32::deserialize(deserializer).map(Some)
}

/// What a work item asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    /// Answer the thread: the result becomes the role's contribution.
    Contribute,
    /// Revise the role's contribution that a participant challenged, named by
    /// `target_event_id`: the result becomes the revision.
    Revise,
}

/// One unit of thread work the server hands a node: the `payload` of a command a
/// poll returns. The node acts as `agent_role`, and reports with a `work_result`
/// (or gives the work up with a `work_dead_lettered`) naming the command's
/// `command_id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkItem {
    pub kind: WorkKind,
    /// The agent role the work is for. The node acts as this role, and the
    /// result is that role's.
    pub agent_role: String,
    /// The thread's subject.
    pub subject: String,
    /// The thread's objective: what an answer is for.
    pub objective: String,
    /// The budget the server holds for this work. A node contacts no provider
    /// without one that is still held: null means the server refused to reserve,
    /// and `reservation_reason` says why.
    pub reservation: Option<ReservationReference>,
    /// Why there is no reservation; null when there is one.
    pub reservation_reason: Option<String>,
    /// Whether the node may run an attempt again when the outcome of an earlier
    /// one is unknown, at the risk of the provider running it twice. Ordinary
    /// dispatch sends `false`; an administrator's explicit possible-duplicate
    /// authorization sends `true` with a fresh command and reservation.
    pub allow_possible_duplicate: bool,
    /// For `revise`, the event id of the contribution to revise. Absent for
    /// `contribute`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_event_id: Option<String>,
}

pub(crate) fn messages() -> Vec<(&'static str, Schema)> {
    vec![
        ("enroll-request", schema_for!(NodeEnrollRequest)),
        ("enroll-response", schema_for!(NodeEnrollResponse)),
        ("handshake-request", schema_for!(HandshakeRequest)),
        ("handshake-response", schema_for!(HandshakeResponse)),
        ("rotate-request", schema_for!(RotateRequest)),
        ("rotate-response", schema_for!(RotateResponse)),
        ("events-request", schema_for!(EventSubmission)),
        ("events-receipt", schema_for!(EventReceipt)),
        ("ack-request", schema_for!(AckRequest)),
        ("ack-response", schema_for!(AckResponse)),
        ("poll-request", schema_for!(PollRequest)),
        ("poll-response", schema_for!(PollResponse)),
        ("heartbeat-request", schema_for!(HeartbeatRequest)),
        ("heartbeat-response", schema_for!(HeartbeatResponse)),
    ]
}

pub(crate) fn work_item_schema() -> Schema {
    schema_for!(WorkItem)
}

pub(crate) fn work_report_schema() -> Schema {
    schema_for!(reasonbraid_core::WorkReportV7)
}

pub(crate) fn payloads() -> Vec<(&'static str, Schema)> {
    vec![
        ("work-item", work_item_schema()),
        ("work-report", work_report_schema()),
    ]
}

pub(crate) fn schemas() -> Vec<(&'static str, Schema)> {
    messages().into_iter().chain(payloads()).collect()
}
