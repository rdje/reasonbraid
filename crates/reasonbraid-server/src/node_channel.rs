//! The node channel, server side (`PHASE-0.3.2`; authenticated by `PHASE-1.2.2`).
//!
//! The control plane owns desired commands and delivery attempts (`ROADMAP.md` §17.1).
//! This module is the server half of the node channel (§9.3's node-channel profile,
//! minimal: HTTP/1 JSON over the loopback dev profile — the authenticated streaming
//! profile arrives with ADR-006's formal record; `.1.2.2` adds the Phase 1
//! authentication layer on top of the transport):
//!
//! - [`NodeChannelState`] — the durable state behind the channel: a per-node inbox with
//!   a monotonic cursor and acknowledgement state (`node_inbox`), deduplicated
//!   receipts of node-emitted events (`node_events`, keyed on the node-assigned id),
//!   the lease/presence store (`node_leases`, `migrations/0009_node_leases.sql`), and
//!   the enrollment identity (`node_keys`).
//! - [`node_router`] — the HTTP surface: `handshake` (the authenticated reconnect
//!   exchange), `events` (node results with original ids), `ack` (cursor
//!   acknowledgement), `poll` (the live delivery path after reconciliation),
//!   `heartbeat` (lease renewal), `presence` (observable online/offline state), and
//!   `enroll` (the `.1.2.1` one-time-token enrollment).
//!
//! # Authentication (`.1.2.2`, backlog 13)
//!
//! The channel is authenticated end to end, on the `.6.1` dev stance (the server IS
//! the dev trust store):
//!
//! - the handshake carries a **certificate proof**: an ECDSA P-256 signature over the
//!   channel fields, made with the private key of the workload certificate the node
//!   received at enrolment (channel version 3, `PHASE-2.1.2.2`, replaced version 2's
//!   HMAC key-proof over the dev secret); a handshake without a valid proof is
//!   refused `401 unauthorized` before any ledger fact is read;
//! - a successful handshake issues a **lease** with a fresh **fencing token** — the
//!   only token that renews the lease (`heartbeat`) or guards `events`/`ack`/`poll`;
//!   a later handshake rotates the token and fences the old one (stale traffic gets
//!   `401`, never silently accepted);
//! - expiry is a database fact (`lease_expires_at`, 60 s dev TTL) — written AND
//!   compared on the database's own clock (`.4.2.3.1`), so the TTL a node gets is
//!   the TTL the presence surface publishes: a heartbeat only renews a LIVE lease;
//!   once expired, presence shows `offline` and channel traffic is refused until the
//!   node re-proves its key with a new handshake.
//!
//! # Replay and trust
//!
//! Replay is computed from the cursor the node REPORTS: the node is authoritative for
//! what it durably holds (`§17.4` step 2), the server replays everything after it, and
//! the node's journal deduplicates by command id — so a redelivery after a crash
//! between journaling and acknowledgement never doubles anything. A node that reports
//! a cursor AHEAD of this server's ledger is refused: its journal saw commands this
//! server cannot reproduce (a `journal_lost`-class anomaly, `§11.4`).
//!
//! # Reconciliation
//!
//! The handshake turns the node's pending/ambiguous journal entries into two concrete
//! server facts: a `Directive` per ambiguous attempt (adjudicated when the server holds
//! a receipt for the operation's event, otherwise the ambiguity stays bounded and
//! visible), and a `KnownEvent` per pending operation the server already holds (so a
//! lost event acknowledgement can be recovered).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use reasonbraid_core::Extensions;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres};

/// The node channel's wire protocol version. History, as
/// `docs/book/src/node-channel.md` states it: 1 the cursor-resuming channel
/// (`PHASE-0.3.2`); 2 the key-proof handshake, fencing-token leases and heartbeats
/// (`PHASE-1.2.2`); 3 the certificate proof and rotation (`PHASE-2.1.2.2`); 4 the
/// cached-decision fields (`PHASE-2.1.5.2`); 5 the lease epoch (`PHASE-2.2.2`),
/// and the handshake's required `nonce` (`SIGNOFF-REPAIR.4.2.2`), which ADR-036
/// rules part of version 5 as shipped; 6 the `extensions` slot and the served
/// range (`PHASE-8.6.4.4`, ADR-036); 7 adds known-failure reports and drops the
/// four legacy ignored work-report fields;8 adds independent measured calls.
pub const CHANNEL_VERSION: u32 = 8;

/// The previous channel version, which this server still serves (ADR-036's
/// window): version7 keeps its strict known-failure and success vocabulary,
/// extension/range/enrollment fields and legacy one-call accounting semantics.
/// Other versions are `protocol_incompatible`.
pub const PREVIOUS_CHANNEL_VERSION: u32 = 7;

/// The dev-profile lease TTL: a heartbeat renews a LIVE lease by this much. 60 s
/// gives the demo's 15 s heartbeat cadence a 4× margin; a process that stops
/// heartbeating is visibly `offline` within a minute.
pub const LEASE_TTL: ChronoDuration = ChronoDuration::seconds(60);

/// The cursor acknowledgement, as ONE statement both call sites bind
/// (`SIGNOFF-REPAIR.11.24.1.1.2.1`).
///
/// `acknowledged_at` means *the node process durably holds this command*
/// (`migrations/0075`). A cursor ack covers a RANGE, and [`NodeChannelState::
/// replay`] withholds rows the node must not receive — so the plain
/// `cursor <= $2` this used to be wrote that receipt for rows the transport
/// never carried. Reproduced through the public surface: quarantine row 2 of
/// three, let the tail hand the node 1 and 3, and row 2 gains an
/// `acknowledged_at` when the node acks cursor 3.
///
/// ⛔ Not a cosmetic column. `acknowledged_at` is the retention prune's DELETE
/// predicate, and `a_fenced_acknowledgement_cannot_mark_another_sessions_
/// delivery` (`.4.2.4`) already recorded that harm model for the same shape: a
/// false receipt makes work that was never delivered eligible for deletion. The
/// quarantine case is shielded by that predicate's `quarantined_at IS NULL` —
/// but `POST /v1/nodes/replay` clears the quarantine and leaves the false
/// receipt behind, taking the shield with it.
///
/// ⚠️ **The exclusion is the PER-ROW withholding reasons only, and that line is
/// argued rather than convenient.** `replay` also withholds for two per-NODE
/// facts — no usable certificate (`.4.1.3.1`), and a profile whose availability
/// holds it (`crate::wake`: zero concurrency, `manual_only`, outside its
/// operating hours). Those describe the node's standing NOW, not whether any row was
/// carried, so including them would suppress TRUE receipts for rows the node
/// demonstrably holds. The per-row reasons are the ones about which the server
/// has positive knowledge that this tail did not carry the row.
///
/// ⭐ **AND IT NOW KEYS ON THE OFFER ITSELF** (`SIGNOFF-REPAIR.11.24.1.1.1.1`).
/// The two per-row clauses above were a PROXY for *was this row carried*,
/// evaluated at ACK TIME; `migrations/0078` records the fact they stood in for,
/// and `offered_at IS NOT NULL` replaces both. The proxy was wrong in both
/// directions, and the replacement fixes both:
///
///   * it UNDER-recorded — a row offered and then quarantined was excluded
///     although the node demonstrably held it, so the receipt was suppressed
///     and the row re-delivered (the residual `.11.24.1.1.2.1` recorded);
///   * it OVER-recorded, which is the dangerous direction and was not noticed
///     then. A cursor ack is a wire input bounded only by `current_cursor`, so
///     a node may ack PAST rows this tail never offered it — one enqueued after
///     its last poll, say. Those rows are neither quarantined nor
///     authority-ended, so the proxy admitted them, and `acknowledged_at` is the
///     retention prune's DELETE predicate: undelivered work became eligible for
///     deletion on a number the node supplied. That is `.4.2.4`'s harm model
///     reached by a second route.
///
/// ⛔ **The pre-`0078` cohort is answered, not omitted.** Those rows have
/// `offered_at IS NULL` whatever their history, and that NULL means *not
/// offered since the migration* — never *never offered*. It costs nothing, and
/// the reason is the tail's own shape rather than an estimate: a row with no
/// `acknowledged_at` is still in the tail, so the node's next poll offers it,
/// marks it, and the next ack receipts it. The only pre-`0078` rows that never
/// regain a receipt are ones the tail withholds — which the superseded clauses
/// excluded too, or which were never carried and should never have been marked.
///
/// ⚠️ **The two per-NODE reasons stay honoured, and the mechanism is better
/// than the clause that used to say so.** `replay` also withholds for no usable
/// certificate (`.4.1.3.1`) and a profile whose availability holds it; those
/// describe the node's standing NOW, not whether a row was carried. Keying on a
/// recorded offer is exactly the distinction that clause was reaching for: a row
/// carried BEFORE the node lost its certificate keeps its receipt, and one never
/// carried does not get one.
///
/// ⚠️ **One interaction, stated rather than left to be discovered.** A row
/// offered, then revoked, then acked now earns a true `acknowledged_at`. Its
/// `delivery_state` still reads `revoked`, because `migrations/0076` ranks the
/// ACT above the receipt deliberately, while the retention prune now ages it as
/// a DELIVERED row (`acknowledged_at`) instead of by the revocation instant.
/// Both are right for the question each answers — the operator asking *why was
/// this never delivered* gets the act, and the window measuring *how long has
/// the node held this* gets the receipt — and a control pins the pair so the
/// agreement cannot drift silently.
const ACKNOWLEDGE_SQL: &str = "UPDATE node_inbox SET acknowledged_at = $3 \
     WHERE node_id = $1 AND cursor <= $2 AND acknowledged_at IS NULL \
       AND offered_at IS NOT NULL \
     RETURNING cursor, tenant_id, command_id, authz_ref";

/// `LEASE_TTL` as the `double precision` seconds `make_interval(secs => …)`
/// takes, so the two lease writers bind the constant instead of spelling `60`
/// into their SQL — a second copy of a number nothing derives is how the
/// published TTL and the granted one come apart.
fn lease_ttl_seconds() -> f64 {
    LEASE_TTL.num_seconds() as f64
}

/// A node-channel identity is the dev node-id space: a `nod_…` node id OR the
/// `rol_…` agent-role wire id the dev wiring collapses node==role onto (one node,
/// one role — `docs/book/src/two-host-demo.md`). The `.1.2.1` surfaces accepted only
/// `NodeId`; the authenticated handshake looks up the certificate registered for
/// whatever id the node reports, so the space must accept both. (It said the
/// `node_keys` row until `PHASE-8.6.4.5.1`; the handshake has read certificates
/// since channel version 3, and nothing selects from `node_keys`.)
pub fn is_valid_node_identity(id: &str) -> bool {
    id.parse::<reasonbraid_core::NodeId>().is_ok()
        || id.parse::<reasonbraid_core::AgentRoleId>().is_ok()
}

// ── Wire contract ──────────────────────────────────────────────────────────────

/// The exact fields the handshake's certificate proof covers, in canonical (serde
/// field) order. Both sides serialize THIS shape to JSON, the node to sign it and
/// the server to verify it — the mirrored struct is the canonicalization contract.
/// `proof_signature` itself is never inside it.
#[derive(Debug, Serialize)]
struct ProofCoverage<'a> {
    channel_version: u32,
    node_id: &'a str,
    last_acked_cursor: i64,
    pending_operations: &'a [String],
    ambiguous_attempts: &'a [AmbiguousAttempt],
    /// `SIGNOFF-REPAIR.4.2.2`: the one field that makes a captured request
    /// unrepeatable. It is INSIDE the signed coverage, so a replayer cannot
    /// change it without invalidating the signature.
    nonce: &'a str,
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

/// The exact fields the rotate proof covers, in canonical (serde field) order.
#[derive(Debug, Serialize)]
pub struct RotateCoverage<'a> {
    pub channel_version: u32,
    pub node_id: &'a str,
    pub cert_der: &'a str,
    /// `SIGNOFF-REPAIR.4.2.2`. Without it this coverage is entirely STATIC for a
    /// given node and certificate, and each replay answers with a new private key.
    pub nonce: &'a str,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RotateResponse {
    pub node_id: String,
    pub cert_der: String,
    pub key_der: String,
    pub cert_fingerprint: String,
    pub cert_expires_at: DateTime<Utc>,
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
    pub decided_at: Option<DateTime<Utc>>,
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
    pub lease_expires_at: DateTime<Utc>,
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
    pub server_time: DateTime<Utc>,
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

impl ChannelVersionRange {
    /// This server's range.
    pub const SERVED: Self = Self {
        min: PREVIOUS_CHANNEL_VERSION,
        max: CHANNEL_VERSION,
    };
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
#[derive(Debug, Clone, Deserialize, JsonSchema)]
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
    pub server_time: DateTime<Utc>,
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
    pub lease_expires_at: DateTime<Utc>,
    // Leaves: PHASE-8.6.4.4.
    /// Optional data for readers that know it (ADR-036), new in channel version
    /// 6: never sent in an answer to version 5, and a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// One node's observable presence (`GET /v1/nodes/presence`): `online` is DERIVED
/// from the lease expiry clock, never a stored flag, so a crashed process cannot
/// leave a stale `online` row behind. The fencing token is never exposed here.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PresenceResponse {
    pub node_id: String,
    pub online: bool,
    /// The node.s workload certificate was revoked (`.1.3.1`): presence
    /// reads `suspended` whatever the lease says — a revoked node cannot
    /// re-handshake.
    pub suspended: bool,
    /// The derived seven-state presence (`.3.2.1`, `.11.24.1.2`,
    /// `.11.4.7.2.1.5.3.2.2.1`): `available` | `busy` | `draining` | `held` |
    /// `offline` | `suspended` | `unknown`.
    pub state: String,
    /// Why a `held` (or `draining`) role is not woken — the wake evaluator's
    /// verdict by name: `manual_only`, `off_hours`, `unreadable`, `draining`.
    /// Absent when nothing holds it.
    pub hold: Option<String>,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub lease_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct PresenceParams {
    pub node_id: String,
}

// ── API error ──────────────────────────────────────────────────────────────────

/// A channel API error: a stable machine-readable code (the §9.8 names) and a safe
/// message. No secrets, no policy internals, no cross-tenant existence leaks.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    /// A channel version outside ADR-036's window. The message names the range
    /// the server serves, as the version-6 handshake states it, so a node learns
    /// it without guessing.
    fn protocol_incompatible(got: u32) -> Self {
        let ChannelVersionRange { min, max } = ChannelVersionRange::SERVED;
        ApiError {
            status: StatusCode::BAD_REQUEST,
            code: "protocol_incompatible",
            message: format!(
                "channel protocol version {got} is not supported; this server serves \
                 {{\"min\": {min}, \"max\": {max}}}"
            ),
        }
    }

    /// A field outside the vocabulary of the version a request speaks
    /// (`PHASE-8.6.4.5.1`), refused as the strict boundary refuses an unknown or
    /// a missing field: `422 invalid_command`.
    fn outside_vocabulary(message: String) -> Self {
        ApiError {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: "invalid_command",
            message,
        }
    }

    /// A message's `extensions` slot refused (ADR-036 §3): sent in a version
    /// that has none, or outside its bounds.
    fn invalid_extensions(message: String) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_extensions",
            message,
        }
    }

    fn cursor_ahead(reported: i64, server: i64) -> Self {
        ApiError {
            status: StatusCode::CONFLICT,
            code: "version_conflict",
            message: format!(
                "reported cursor {reported} is ahead of this server's ledger ({server}): \
                 the node's journal saw commands this server cannot reproduce"
            ),
        }
    }

    fn bad_request(message: String) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_command",
            message,
        }
    }

    /// A handshake whose certificate proof did not verify, or whose certificate is
    /// foreign, expired, unregistered for the node or revoked (one refusal for all:
    /// no existence leak). `401 unauthorized`, like the `.1.2.1`
    /// enrollment refusals: the node-channel surface's bad-credential status.
    fn proof_refused() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "the handshake certificate proof was refused".to_string(),
        }
    }

    /// Channel traffic presented a fencing token that is not the latest lease's —
    /// either never issued, fenced by a newer handshake, or for another node.
    fn fencing_refused() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "the fencing token was refused — re-handshake".to_string(),
        }
    }

    /// The lease is no longer live: presence is `offline` and only a fresh
    /// handshake (a new certificate proof) restores the channel.
    fn lease_expired() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "the lease has expired — re-handshake".to_string(),
        }
    }

    /// The node holds no usable workload certificate — revoked (`.1.3`) or
    /// lapsed — so its session may not be EXTENDED (`SIGNOFF-REPAIR.4.1.3`).
    /// Distinct from `fencing_refused`: nothing is wrong with the node's token,
    /// and re-handshaking will not help until it holds a usable credential.
    fn credential_refused() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthorized",
            message: "the node's workload certificate is no longer usable — \
                      the lease may not be renewed"
                .to_string(),
        }
    }

    /// `SIGNOFF-REPAIR.4.1.6`: the host claim cannot be a certificate SAN. The
    /// claim itself is echoed by the caller who sent it, so naming it leaks
    /// nothing, and the node needs it to know which field to correct.
    fn host_claim_refused(refusal: &crate::ca::HostClaimRefused) -> Self {
        ApiError {
            status: StatusCode::BAD_REQUEST,
            code: "invalid_command",
            message: format!("{refusal}"),
        }
    }

    /// Why a leaf was not issued (`SIGNOFF-REPAIR.4.1.7`). A bad host claim is
    /// the caller's `400`; an issuer too close to its own expiry is the
    /// server's dependency failing, the same `500 dependency_unavailable` a
    /// store fault answers, with the reason stated because the node's operator
    /// cannot fix it and needs to know it is not theirs to fix.
    fn leaf_refused(refusal: &crate::ca::LeafRefused) -> Self {
        match refusal {
            crate::ca::LeafRefused::HostClaim(claim) => Self::host_claim_refused(claim),
            crate::ca::LeafRefused::IssuerExhausted { .. } => {
                eprintln!("node channel: leaf issuance refused: {refusal}");
                ApiError {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    code: "dependency_unavailable",
                    message: format!("{refusal}"),
                }
            }
        }
    }

    /// No `x-reasonbraid-principal` header, or one that is not a typed principal
    /// id. `SIGNOFF-REPAIR.3.5.5` — the presence read had no caller at all.
    fn unauthenticated() -> Self {
        ApiError {
            status: StatusCode::UNAUTHORIZED,
            code: "unauthenticated",
            message: format!(
                "missing or malformed `{}` header (dev profile: hpr_… | rol_…)",
                crate::api::PRINCIPAL_HEADER
            ),
        }
    }

    /// A well-formed principal that belongs to no tenant reads nothing. Distinct
    /// from `unauthenticated`: the caller identified itself and the answer is
    /// still no.
    fn unenrolled() -> Self {
        ApiError {
            status: StatusCode::FORBIDDEN,
            code: "unauthorized",
            message: "an unenrolled principal reads no presence".to_string(),
        }
    }

    fn unknown_node(node_id: &str) -> Self {
        ApiError {
            status: StatusCode::NOT_FOUND,
            code: "unknown_node",
            message: format!("no enrolled node `{node_id}`"),
        }
    }

    fn internal() -> Self {
        ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "dependency_unavailable",
            message: "internal server error".to_string(),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

/// A node-channel request body (`SIGNOFF-REPAIR.11.36`): axum's `Json`, its
/// rejection answered as the channel's own `ApiError` — `400 invalid_command`
/// with the parser's sentence (413 and 415 kept), through the mapping the control
/// API shares (`api::json_rejection`) — instead of axum's plain-text default.
pub(crate) struct NodeJson<T>(pub(crate) T);

impl<T, S> axum::extract::FromRequest<S> for NodeJson<T>
where
    T: serde::de::DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(
        request: axum::extract::Request,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        match <Json<T> as axum::extract::FromRequest<S>>::from_request(request, state).await {
            Ok(Json(value)) => Ok(NodeJson(value)),
            Err(rejection) => {
                let (status, message) = crate::api::json_rejection(&rejection);
                Err(ApiError {
                    status,
                    code: "invalid_command",
                    message,
                })
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({ "code": self.code, "message": self.message })),
        )
            .into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        // Input the store cannot hold is the CALLER's, and permanent
        // (`SIGNOFF-REPAIR.4.4.10.1`): answered as the store's failure, a node
        // re-sent the same bytes for ever.
        if crate::api::unrepresentable_input(&e) {
            return ApiError {
                status: StatusCode::BAD_REQUEST,
                code: crate::api::UNREPRESENTABLE_INPUT,
                message: crate::api::UNREPRESENTABLE_INPUT_MESSAGE.to_string(),
            };
        }
        // The driver error detail never crosses the wire; it belongs in the server log
        // (eprintln until `tracing` lands with the observability work).
        eprintln!("node channel: database error: {e}");
        ApiError::internal()
    }
}

// ── Durable state ──────────────────────────────────────────────────────────────

/// The durable server-side state behind the channel (`node_inbox` + `node_events`,
/// `migrations/0003_node_inbox.sql`).
#[derive(Debug, Clone)]
pub struct NodeChannelState {
    pool: PgPool,
    /// The workload-identity CA generations (ADR-007, `SIGNOFF-REPAIR.4.1.8.1`):
    /// the enrollment and rotation paths sign the node's short-lived leaf with
    /// the newest; the `.1.2.2` handshake accepts a leaf chaining to any
    /// generation inside its window.
    cas: Arc<crate::ca::CaSet>,
}

mod mailbox_caller;
pub(crate) use mailbox_caller::MailboxCaller;
pub use mailbox_caller::{MailboxCallerError, MailboxCallerRoute};

impl NodeChannelState {
    /// One CA, as every caller before `.4.1.8.1` built it.
    pub fn new(pool: PgPool, ca: Arc<crate::ca::ServerCa>) -> Self {
        Self::with_ca_set(pool, Arc::new(crate::ca::CaSet::single(ca)))
    }

    /// The deployment's CA generations (`SIGNOFF-REPAIR.4.1.8.1`).
    pub fn with_ca_set(pool: PgPool, cas: Arc<crate::ca::CaSet>) -> Self {
        Self { pool, cas }
    }

    /// Append a command to a node's inbox ledger; returns its assigned per-node cursor
    /// (monotonic, starting at 1), allocated by `next_cursor_in_tx` from the node's
    /// DURABLE high-water mark (`SIGNOFF-REPAIR.4.3.2`), so it lies above everything
    /// the node has ever been given — pruned rows included — and the allocation and
    /// the row commit together.
    ///
    /// Plain channel traffic carries NO admission decision (the decision columns are
    /// NULL — a node would refuse to dispatch it, fail-closed); dispatched WORK items
    /// ride `enqueue_in_tx` with the full `.1.5.2` metadata.
    pub async fn enqueue(
        &self,
        node_id: &str,
        command_id: &str,
        tenant_id: &str,
        thread_id: &str,
        payload: &Value,
    ) -> Result<i64, sqlx::Error> {
        let mut tx = crate::db::begin(&self.pool).await?;
        let cursor = next_cursor_in_tx(&mut *tx, node_id).await?;
        let assigned: i64 = sqlx::query_scalar(
            "INSERT INTO node_inbox (node_id, cursor, command_id, tenant_id, thread_id, payload) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING cursor",
        )
        .bind(node_id)
        .bind(cursor)
        .bind(command_id)
        .bind(tenant_id)
        .bind(thread_id)
        .bind(payload)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(assigned)
    }

    /// The inbox row for one command, if this node's ledger holds it — the `.6.2`
    /// lookup that turns a node-emitted `work_result` back into its tenant/thread
    /// scope and work kind.
    pub async fn load_command(
        &self,
        node_id: &str,
        command_id: &str,
    ) -> Result<Option<(String, String, Value)>, sqlx::Error> {
        let mut conn = self.pool.acquire().await?;
        load_command_in_tx(&mut *conn, node_id, command_id).await
    }

    /// The node's cursor high-water mark: the greater of its DURABLE mark
    /// (`node_inbox_cursors`, `SIGNOFF-REPAIR.4.3.2`) and the highest cursor in its
    /// ledger — 0 when the node has neither. The mark is what survives a prune; the
    /// ledger's own maximum is still honoured so a row written past the mark (a
    /// fixture, a ledger older than the mark) is never numbered under.
    pub async fn current_cursor(&self, node_id: &str) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(CURRENT_CURSOR_SQL)
            .bind(node_id)
            .fetch_one(&self.pool)
            .await
    }

    /// The CURRENT revocation epoch of every tenant whose work this node holds
    /// (`.1.5.2`, ADR-008; per tenant since `SIGNOFF-REPAIR.5.3.5.3.2`): the
    /// freshness references the node evaluates each cached admission decision
    /// against, by the command's own tenant. A fenced node is always enrolled,
    /// so its own tenant's row exists.
    /// The epochs AND the server's own clock, read in the SAME query
    /// (`SIGNOFF-REPAIR.3.4.3.1.2`).
    ///
    /// The clock rides this query rather than its own so a poll — which happens
    /// every few seconds — gains no extra round trip. It is the DATABASE clock
    /// deliberately: `decided_at`, the one server instant the node actually
    /// reads, is `clock_timestamp()` sampled inside the authorizing
    /// transaction, so a node correcting against this value corrects against
    /// the clock that produced the instant it is comparing.
    pub async fn epochs_and_server_time(
        &self,
        node_id: &str,
    ) -> Result<(BTreeMap<String, i64>, DateTime<Utc>), sqlx::Error> {
        // ONE statement, so every epoch and the clock are read from one
        // snapshot. The tenants are exactly the ones the node may act for NOW
        // (`SIGNOFF-REPAIR.5.3.6`): its own, and each tenant with an identity
        // whose work `role_execution` resolves to this node. The node adopts
        // the map WHOLESALE, so a tenant that leaves it — its origin binding's
        // agreement revoked or expired — leaves the node's journal too, and a
        // command of that tenant the node still holds has no epoch reference
        // and is refused at the dispatch gate. (REPAIR-0449 sent every tenant
        // with a row in the inbox, which kept a departed tenant's epoch alive.)
        let rows: Vec<(String, i64, DateTime<Utc>)> = sqlx::query_as(
            "SELECT t.tenant_id, t.revocation_epoch, clock_timestamp() \
             FROM tenants t \
             WHERE t.tenant_id IN (SELECT n.tenant_id FROM nodes n WHERE n.node_id = $1) \
                OR t.tenant_id IN (SELECT re.tenant_id FROM role_execution re \
                                   WHERE re.node_id = $1) \
             ORDER BY t.tenant_id",
        )
        .bind(node_id)
        .fetch_all(&self.pool)
        .await?;
        // A node always has its own tenant, so an empty answer is an unknown
        // node — the same `RowNotFound` the single-row read returned.
        let server_time = rows
            .first()
            .map(|(_, _, at)| *at)
            .ok_or(sqlx::Error::RowNotFound)?;
        Ok((
            rows.into_iter()
                .map(|(tenant, epoch, _)| (tenant, epoch))
                .collect(),
            server_time,
        ))
    }

    /// The open, in-window, unanswered offers for the role this node runs
    /// (`SIGNOFF-REPAIR.5.3.5.1.1`). Under the dev rule the node id IS the role
    /// id (DOC-0139); a node that is no role's node counts zero, because no
    /// offer names it.
    pub async fn offers_pending(&self, node_id: &str) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM recruitment_offers o \
             JOIN recruitment_calls c ON c.call_id = o.call_id \
             WHERE o.role_id = $1 AND c.status = 'open' \
               AND c.join_deadline > now() AND c.expires_at > now() \
               AND NOT EXISTS (SELECT 1 FROM recruitment_responses r \
                               WHERE r.call_id = c.call_id AND r.respondent = $1)",
        )
        .bind(node_id)
        .fetch_one(&self.pool)
        .await
    }

    /// The inbox rows after `after_cursor`, in cursor order — the replay for a node
    /// that reports holding up to `after_cursor`. Quarantined rows are ALWAYS
    /// filtered (`.1.2.3`): a quarantined command is never re-delivered, whatever
    /// cursor the node reports (a node that never saw it simply has a hole in its
    /// ledger — cursor acknowledgement still marks it terminal).
    ///
    /// # Delivery requires LIVE AUTHORITY (`SIGNOFF-REPAIR.11.24.1.1.2`)
    ///
    /// A row whose admitting grant has been revoked or has passed its expiry is
    /// withheld. That is not a second opinion about authority: it is what keeps
    /// §10.6's `expired` and `revoked` TERMINAL. `migrations/0076` derives both
    /// from the same two facts, and without this predicate a row could reach a
    /// terminal and then be delivered and acknowledged into
    /// `transport_received` — a terminal the row LEFT, and a view that lies.
    ///
    /// The predicate is the negation of `super::authority::grant_is_live`'s
    /// own two reasons (`SIGNOFF-REPAIR.9.3.1` collapsed five spellings of that
    /// question into one; this adds no sixth). Like the credential check below
    /// it is a FILTER, not a refusal: the rows are withheld and stay inspectable
    /// at `GET /v1/nodes/inbox`, so an operator can see that a command was never
    /// delivered and why — `PHASE-3.2.2`'s offline-KNOWN-versus-unknown
    /// distinction applied to a command rather than to a node.
    ///
    /// # Delivery requires a usable credential (`SIGNOFF-REPAIR.4.1.3.1`)
    ///
    /// `.4.1.3` bounded a revoked node's session to the remaining lease but left
    /// it receiving NEW work for that tail: the delivery read the inbox and
    /// nothing about whether the node was still trusted. A revocation the
    /// operator has just applied must not be followed by the server handing that
    /// node more work.
    ///
    /// So delivery asks the question `renew_lease` asks, asked the same way:
    /// does this node hold a certificate that is neither revoked nor expired?
    /// While it does not, the tail is EMPTY — and the rows are withheld, never
    /// dropped. That distinction is the whole reason the check sits on this rung
    /// rather than on the enqueue: the replacement ritual re-enrolls the SAME
    /// node id with a fresh certificate, and the withheld tail then replays to
    /// it (`node_replacement`'s durability leg). A filter at the dispatch would
    /// have destroyed that work instead.
    ///
    /// This is a filter, not a refusal, and that is `.1.3.1`'s decision held
    /// intact: `poll` still admits on its pure fencing check, `ack` and `events`
    /// are untouched, so the session in flight still finishes and reports the
    /// work it already holds. It simply gets no more. The same predicate rides
    /// the handshake's replay, where it is vacuous — `verify_cert_proof` has
    /// already required a usable row for this node id before the tail is read.
    ///
    /// # The wake gate rides in front of the tail (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2`)
    ///
    /// Before the tail is read, the role's current `availability` block is
    /// evaluated ONCE by `crate::wake` at the database's clock: a zero
    /// concurrency (the `.4.2.10` drain switch), a `manual_only` wake policy, an
    /// instant outside the declared operating hours, or a stored value the
    /// evaluator cannot read each HOLD the role — the tail is not read and no
    /// row is marked `offered`, which is exactly what the zero-concurrency SQL
    /// clause this replaces did. The same evaluator gates `POST /v1/threads/auto`,
    /// so a role that may not be woken may not wake itself either. A plain node
    /// with no profile declares nothing and is admitted.
    ///
    /// And a POSITIVE declared capacity bounds the tail
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2.2`): the node is handed at most
    /// `concurrency − in_flight` rows, where `in_flight` is the ladder's
    /// `transport_received` count (`node_presence`, migration 0079) — the same
    /// number that makes presence read `busy`. So `busy` and *handed nothing*
    /// are one fact. The limit rides the tail CTE, so only the rows actually
    /// handed over are marked `offered`; `LIMIT NULL` is PostgreSQL's *no
    /// limit* and is what an undeclared capacity binds.
    ///
    /// # Reading the tail IS the offer (`SIGNOFF-REPAIR.11.24.1.1.1`)
    ///
    /// §10.6's `offered` had no producer, so a row the server had handed to a
    /// transport read `queued` — indistinguishable from one it had never tried
    /// to deliver, which is the difference between a QUIET node and one LOSING
    /// its responses. This function is where that fact exists: it is the one
    /// tail both the handshake and the poll read through, and the rows it
    /// returns are the rows a response carries.
    ///
    /// The mark commits with the read and with protection of every applicable
    /// budget reservation. Tenant guards precede ceiling/inbox/reservation locks;
    /// the ceiling lock serializes the offer against budget admission. Database
    /// time is sampled after those waits. The stored instant is write-once:
    /// it records when the row ENTERED the state, and a
    /// re-offer must not bump it, or every age measured from it silently resets
    /// (`.11.24.1.1.2.1.1`'s rule — a window measures time in the state being
    /// retained).
    ///
    /// ⚠️ WHAT THE MARK CAN AND CANNOT MEAN. The server knows the row went into
    /// a response; it cannot know the bytes arrived, and that is precisely what
    /// `transport_received` is for. So a response lost in flight leaves a row at
    /// `offered` — which is the state's whole purpose — and a response the
    /// caller fails to send after this returns overstates by one rung. Both are
    /// the SAFE direction: the row is re-offered on the next poll (the cursor
    /// did not move) and the node's journal deduplicates by command id.
    pub async fn replay(
        &self,
        node_id: &str,
        after_cursor: i64,
    ) -> Result<Vec<ReplayCommand>, sqlx::Error> {
        use crate::authority::transaction::{transact, GuardError, GuardMode, MAX_GUARDS};
        use reasonbraid_core::TenantId;

        // Resolve only routing metadata before acquiring guards, never foreign
        // policy, budget state or outcomes. Tenant bindings are rechecked below.
        let Some(node_tenant): Option<String> =
            sqlx::query_scalar("SELECT tenant_id FROM nodes WHERE node_id = $1")
                .bind(node_id)
                .fetch_optional(&self.pool)
                .await?
        else {
            return Ok(Vec::new());
        };
        let parse_tenant = |value: &str| {
            value
                .parse::<TenantId>()
                .map_err(|_| sqlx::Error::Protocol("invalid node delivery tenant binding".into()))
        };
        let node_tenant = parse_tenant(&node_tenant)?;
        let routes: Vec<(i64, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT i.cursor, i.tenant_id, ci.tenant_id, ci.origin_tenant_id \
             FROM node_inbox i LEFT JOIN card_imports ci ON ci.role_id = i.payload->>'agent_role' \
             WHERE i.node_id = $1 AND i.cursor > $2 ORDER BY i.cursor",
        )
        .bind(node_id)
        .bind(after_cursor)
        .fetch_all(&self.pool)
        .await?;

        // A node can execute roles for several tenants. Respect the runner's
        // guard cap by returning a cursor prefix, never jumping over an unguarded
        // row. An empty, fully evaluated prefix (e.g. quarantined rows) may be
        // passed internally; a held wake gate stops the entire delivery.
        let mut position = 0;
        let mut lower = after_cursor;
        while position < routes.len() {
            let mut scopes = BTreeSet::from([node_tenant]);
            let first = position;
            while let Some((_, tenant, importing, origin)) = routes.get(position) {
                let mut required = BTreeSet::from([parse_tenant(tenant)?]);
                for tenant in [importing.as_deref(), origin.as_deref()]
                    .into_iter()
                    .flatten()
                {
                    required.insert(parse_tenant(tenant)?);
                }
                if scopes.union(&required).count() > MAX_GUARDS {
                    break;
                }
                scopes.extend(required);
                position += 1;
            }
            debug_assert!(position > first);
            let upper = routes[position - 1].0;
            let guards: Vec<_> = scopes
                .iter()
                .map(|tenant| (*tenant, GuardMode::Exclusive))
                .collect();
            let commands = transact(&self.pool, &guards, |tx| {
                Box::pin(Self::replay_prefix_in_tx(
                    tx,
                    node_id.to_owned(),
                    node_tenant,
                    scopes,
                    (lower, upper),
                ))
            })
            .await
            .map_err(|error| match error {
                GuardError::Storage(error) => error,
                // Preserve commit uncertainty in the error chain. No replay is
                // returned and no automatic retry infers that protection rolled back.
                error => sqlx::Error::Io(std::io::Error::other(error)),
            })?;
            match commands {
                None => return Ok(Vec::new()),
                Some(commands) if !commands.is_empty() => return Ok(commands),
                Some(_) => lower = upper,
            }
        }
        Ok(Vec::new())
    }

    // Guards bound the whole prefix; row locks and fresh eligibility determine
    // the exact response. None is a wake hold, Some(empty) an evaluated prefix.
    async fn replay_prefix_in_tx(
        tx: &mut crate::authority::transaction::TenantTransaction<'_>,
        node_id: String,
        node_tenant: reasonbraid_core::TenantId,
        scopes: BTreeSet<reasonbraid_core::TenantId>,
        range: (i64, i64),
    ) -> Result<Option<Vec<ReplayCommand>>, crate::authority::transaction::GuardError> {
        use crate::authority::transaction::GuardMode;
        let (lower, upper) = range;
        let tenants: Vec<_> = scopes.iter().map(ToString::to_string).collect();
        for tenant in scopes {
            tx.require_scope(tenant, GuardMode::Exclusive)?;
        }
        let conn = tx.connection(node_tenant, GuardMode::Exclusive)?;
        let outside_scope: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM node_inbox i \
             LEFT JOIN card_imports ci ON ci.role_id = i.payload->>'agent_role' \
             WHERE i.node_id = $1 AND i.cursor > $2 AND i.cursor <= $3 \
             AND (NOT (i.tenant_id = ANY($4)) OR NOT (ci.tenant_id = ANY($4)) \
                  OR NOT (ci.origin_tenant_id = ANY($4))))",
        )
        .bind(&node_id)
        .bind(lower)
        .bind(upper)
        .bind(&tenants)
        .fetch_one(&mut *conn)
        .await?;
        if outside_scope {
            return Err(crate::authority::transaction::GuardError::ScopeMismatch);
        }
        // All writers that touch both inbox and budget hold a shared
        // tenant guard. Our exclusive guards serialize their opposite
        // row-lock orders. Direct budget admission shares this ceiling
        // lock; direct settlement/release shares the reservation lock.
        sqlx::query(
            r#"SELECT c.ceiling_id FROM budget_ceilings c
                WHERE c.tenant_id = ANY($4) AND EXISTS (
                    SELECT 1 FROM node_inbox i JOIN budget_reservations r
                      ON r.reservation_id = i.payload->'reservation'->>'reservation_id'
                     AND r.tenant_id = i.tenant_id AND r.thread_id = i.thread_id
                     AND r.ceiling_id = c.ceiling_id
                     AND r.tenant_id = c.tenant_id AND r.thread_id = c.thread_id
                    WHERE i.node_id = $1 AND i.cursor > $2 AND i.cursor <= $3
                      AND i.tenant_id = ANY($4)
                      AND i.payload->>'kind' IN ('contribute', 'revise'))
                ORDER BY c.ceiling_id COLLATE "C" FOR UPDATE OF c"#,
        )
        .bind(&node_id)
        .bind(lower)
        .bind(upper)
        .bind(&tenants)
        .fetch_all(&mut *conn)
        .await?;
        sqlx::query(
            "SELECT cursor FROM node_inbox WHERE node_id = $1 \
             AND cursor > $2 AND cursor <= $3 AND tenant_id = ANY($4) \
             ORDER BY cursor FOR UPDATE",
        )
        .bind(&node_id)
        .bind(lower)
        .bind(upper)
        .bind(&tenants)
        .fetch_all(&mut *conn)
        .await?;
        sqlx::query(
            r#"SELECT r.reservation_id FROM budget_reservations r
                WHERE r.tenant_id = ANY($4) AND EXISTS (
                    SELECT 1 FROM node_inbox i
                     WHERE i.node_id = $1 AND i.cursor > $2 AND i.cursor <= $3
                       AND i.tenant_id = r.tenant_id AND i.thread_id = r.thread_id
                       AND i.payload->>'kind' IN ('contribute', 'revise')
                       AND i.payload->'reservation'->>'reservation_id' = r.reservation_id)
                ORDER BY r.reservation_id COLLATE "C" FOR UPDATE OF r"#,
        )
        .bind(&node_id)
        .bind(lower)
        .bind(upper)
        .bind(&tenants)
        .fetch_all(&mut *conn)
        .await?;
        let now = tx.database_now().await?;
        let conn = tx.connection(node_tenant, GuardMode::Exclusive)?;
        let still_bound: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM nodes WHERE node_id = $1 AND tenant_id = $2) \
             AND NOT EXISTS (SELECT 1 FROM agent_roles WHERE role_id = $1 AND tenant_id <> $2)",
        )
        .bind(&node_id)
        .bind(node_tenant.to_string())
        .fetch_one(&mut *conn)
        .await?;
        if !still_bound {
            return Ok(None);
        }
        let (block, in_flight): (Option<Value>, Option<i64>) = sqlx::query_as(
            "SELECT (SELECT v.profile->'availability' FROM profile_versions v \
                       JOIN agent_profiles p ON p.role_id = v.role_id \
                      WHERE v.role_id = $1 AND v.version = p.current_version), \
                    (SELECT np.in_flight FROM node_presence np WHERE np.node_id = $1)",
        )
        .bind(&node_id)
        .fetch_one(&mut *conn)
        .await?;
        let budget = match crate::wake::stored(block.as_ref()) {
            Err(_) => return Ok(None),
            Ok(availability) => {
                if crate::wake::hold(availability.as_ref(), now).is_some() {
                    return Ok(None);
                }
                availability.and_then(|a| {
                    crate::wake::delivery_budget(a.concurrency, in_flight.unwrap_or(0))
                })
            }
        };
        if budget == Some(0) {
            return Ok(None);
        }
        let rows = sqlx::query_as::<_, ReplayCommand>(
            r#"WITH tail AS MATERIALIZED (
                SELECT i.cursor, i.command_id, i.tenant_id, i.thread_id, i.payload,
                       i.authz_ref, i.policy_digest, i.decided_at, i.revocation_epoch
                  FROM node_inbox i
                 WHERE i.node_id = $1 AND i.cursor > $2 AND i.cursor <= $3
                       AND i.tenant_id = ANY($4) AND i.quarantined_at IS NULL
                       AND NOT EXISTS (
                           SELECT 1 FROM authorization_records a
                           LEFT JOIN authority_grants g ON g.grant_id = a.grant_id
                            WHERE a.record_id = i.authz_ref
                              AND (a.tenant_id <> i.tenant_id OR g.tenant_id <> i.tenant_id))
                       AND NOT EXISTS (
                       SELECT 1 FROM authorization_records a
                       JOIN authority_grants g ON g.grant_id = a.grant_id
                        WHERE a.record_id = i.authz_ref
                          AND a.tenant_id = i.tenant_id AND g.tenant_id = i.tenant_id
                          AND (g.status <> 'active' OR g.expires_at <= $5))
                   AND EXISTS (SELECT 1 FROM node_certificates c
                                WHERE c.node_id = $1 AND c.revoked_at IS NULL
                                  AND c.expires_at > $5)
                   AND (i.tenant_id = $7 OR EXISTS (
                       SELECT 1 FROM role_execution re
                        WHERE re.role_id = i.payload->>'agent_role'
                          AND re.tenant_id = i.tenant_id AND re.node_id = $1))
                   AND (NOT (COALESCE(i.payload->>'kind' IN ('contribute', 'revise'), false)
                             AND COALESCE(i.payload->'reservation', 'null'::jsonb) <> 'null'::jsonb)
                        OR EXISTS (SELECT 1 FROM budget_reservations r
                                   JOIN budget_ceilings c ON c.ceiling_id = r.ceiling_id
                                    AND c.tenant_id = r.tenant_id AND c.thread_id = r.thread_id
                                    WHERE r.reservation_id = i.payload->'reservation'->>'reservation_id'
                                      AND r.tenant_id = i.tenant_id AND r.thread_id = i.thread_id
                                      AND r.status = 'active' AND r.expires_at > $5))
                 ORDER BY i.cursor LIMIT $6
            ), protected AS (
                UPDATE budget_reservations r
                   SET potentially_consumed_at = COALESCE(r.potentially_consumed_at, $5)
                  FROM tail t
                 WHERE t.payload->>'kind' IN ('contribute', 'revise')
                   AND r.reservation_id = t.payload->'reservation'->>'reservation_id'
                   AND r.tenant_id = t.tenant_id AND r.thread_id = t.thread_id
                   AND r.status = 'active' AND r.expires_at > $5
                 RETURNING r.reservation_id
            ), deliverable AS MATERIALIZED (
                SELECT t.* FROM tail t
                 WHERE NOT (COALESCE(t.payload->>'kind' IN ('contribute', 'revise'), false)
                            AND COALESCE(t.payload->'reservation', 'null'::jsonb) <> 'null'::jsonb)
                    OR EXISTS (SELECT 1 FROM protected p
                                WHERE p.reservation_id = t.payload->'reservation'->>'reservation_id')
            ), marked AS (
                UPDATE node_inbox i SET offered_at = $5
                  FROM deliverable d
                 WHERE i.node_id = $1 AND i.cursor = d.cursor AND i.offered_at IS NULL
            ) SELECT * FROM deliverable ORDER BY cursor"#,
        )
        .bind(&node_id).bind(lower).bind(upper).bind(&tenants).bind(now)
        .bind(budget).bind(node_tenant.to_string())
        .fetch_all(&mut *conn).await?;
        Ok(Some(rows))
    }

    /// `current_cursor`, inside the caller's transaction (`SIGNOFF-REPAIR.4.2.4`),
    /// so the bound an acknowledgement is checked against and the rows it marks
    /// come from ONE snapshot.
    pub async fn current_cursor_in_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        node_id: &str,
    ) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(CURRENT_CURSOR_SQL)
            .bind(node_id)
            .fetch_one(&mut **tx)
            .await
    }

    /// Mark every inbox row up to `ack_cursor` acknowledged, inside the caller's
    /// transaction (`SIGNOFF-REPAIR.4.2.4`), so it commits with the fencing
    /// re-verification that admitted it. Returns the number of rows this call
    /// marked; a row already acknowledged is not marked again.
    ///
    /// A row of ANOTHER tenant than the node's own is a delivery across an
    /// origin execution binding (`SIGNOFF-REPAIR.5.3.5.3.3`, ADR-026): its
    /// first acknowledgement writes a cross-domain receipt on BOTH sides in the
    /// same transaction — the importing tenant's naming the acknowledgement,
    /// the origin tenant's naming the admission the work runs under. Only a row
    /// that carries an admission is such a delivery; plain channel traffic
    /// crosses no mandate.
    pub async fn acknowledge_in_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        node_id: &str,
        ack_cursor: i64,
        now: DateTime<Utc>,
    ) -> Result<i64, sqlx::Error> {
        let marked: Vec<(i64, String, String, Option<String>)> = sqlx::query_as(ACKNOWLEDGE_SQL)
            .bind(node_id)
            .bind(ack_cursor)
            .bind(now)
            .fetch_all(&mut **tx)
            .await?;
        let node_tenant: Option<String> =
            sqlx::query_scalar("SELECT tenant_id FROM nodes WHERE node_id = $1")
                .bind(node_id)
                .fetch_optional(&mut **tx)
                .await?;
        for (cursor, tenant_id, command_id, authz_ref) in &marked {
            let (Some(node_tenant), Some(authz_ref)) = (node_tenant.as_deref(), authz_ref) else {
                continue;
            };
            if tenant_id == node_tenant {
                continue;
            }
            crate::receipts::record_in_tx(
                &mut **tx,
                tenant_id,
                node_tenant,
                crate::receipts::KIND_ORIGIN_DELIVERY,
                &format!("ack:{node_id}:{cursor}"),
                command_id,
            )
            .await?;
            crate::receipts::record_in_tx(
                &mut **tx,
                node_tenant,
                tenant_id,
                crate::receipts::KIND_ORIGIN_EXECUTION,
                authz_ref,
                &format!("{node_id}:{cursor}"),
            )
            .await?;
        }
        Ok(marked.len() as i64)
    }

    /// [`Self::acknowledge_in_tx`] on a transaction of its own — the same
    /// marking and the same receipts. Returns the number of rows this call
    /// marked.
    pub async fn acknowledge(
        &self,
        node_id: &str,
        ack_cursor: i64,
        now: DateTime<Utc>,
    ) -> Result<i64, sqlx::Error> {
        let mut tx = crate::db::begin(&self.pool).await?;
        let marked = self
            .acknowledge_in_tx(&mut tx, node_id, ack_cursor, now)
            .await?;
        tx.commit().await?;
        Ok(marked)
    }

    /// Record a node event receipt. The `(node_id, event_id)` key is the dedupe
    /// key, so a re-emitted event (original id, `§17.4` step 5) returns
    /// `accepted = false` and writes nothing — one receipt per event, per node,
    /// ever. Per NODE (`SIGNOFF-REPAIR.4.3.1`): event ids are node-chosen and
    /// never namespaced by the server, so another node's use of the same id is
    /// that node's own first receipt, not this node's duplicate.
    pub async fn record_event(
        &self,
        node_id: &str,
        event_id: &str,
        operation_id: &str,
        payload: &Value,
        now: DateTime<Utc>,
    ) -> Result<bool, sqlx::Error> {
        let mut conn = self.pool.acquire().await?;
        record_event_in_tx(&mut *conn, node_id, event_id, operation_id, payload, now).await
    }

    /// The event id the server holds for THIS node's operation, if any — the
    /// reconciliation lookup the handshake performs for its directives and its
    /// `known_events`. Bound to the node (`SIGNOFF-REPAIR.4.3.1`): operation ids
    /// are node-chosen, so a receipt another node holds under the same id says
    /// nothing about this node's attempt — it must neither adjudicate it nor be
    /// disclosed to it.
    pub async fn event_id_for_operation(
        &self,
        node_id: &str,
        operation_id: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT event_id FROM node_events \
             WHERE node_id = $1 AND operation_id = $2 \
             ORDER BY received_at LIMIT 1",
        )
        .bind(node_id)
        .bind(operation_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// The event id of THIS node's `work_result` for THIS attempt, if the server
    /// holds one — the only receipt that adjudicates an ambiguous attempt
    /// (`SIGNOFF-REPAIR.4.4.1`). The lookup used to accept any event under the
    /// operation: the node's own `work_dead_lettered` report, emitted after it
    /// refused an unauthorized retry of that very attempt, or a later attempt's
    /// result, closed the ambiguity with no evidence for it at all.
    pub async fn result_receipt_for_attempt(
        &self,
        node_id: &str,
        operation_id: &str,
        attempt_id: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT event_id FROM node_events \
             WHERE node_id = $1 AND operation_id = $2 \
               AND payload->>'kind' = 'work_result' \
               AND payload->>'attempt_id' = $3 \
             ORDER BY received_at LIMIT 1",
        )
        .bind(node_id)
        .bind(operation_id)
        .bind(attempt_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// The operator's verdict on an OPEN ambiguous attempt, if one is on file
    /// (`SIGNOFF-REPAIR.11.4.7.2.1.5.5`): the verdict, the admission that
    /// recorded it, and the operator's reason.
    pub async fn operator_verdict(
        &self,
        node_id: &str,
        attempt_id: &str,
    ) -> Result<Option<(String, String, String)>, sqlx::Error> {
        sqlx::query_as(
            "SELECT operator_verdict, operator_record, operator_reason \
             FROM node_ambiguous_attempts \
             WHERE node_id = $1 AND attempt_id = $2 AND closed_at IS NULL \
               AND operator_verdict IS NOT NULL",
        )
        .bind(node_id)
        .bind(attempt_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Record what one handshake was told about the node's ambiguous attempts
    /// and what it answered (`SIGNOFF-REPAIR.4.6.1.1`, migration 0087), so the
    /// operator surface can list the ones still open.
    ///
    /// `reported` pairs each attempt the node reported with the directive this
    /// handshake issued for it. In ONE transaction:
    ///
    /// - `needs_adjudication` opens the row, or refreshes it if it is open —
    ///   and re-opens it, as a new episode, if an earlier closure was followed
    ///   by a new report;
    /// - `adjudicated` closes an open row with the receipt as its evidence. An
    ///   attempt adjudicated on its FIRST report was never open to anyone, so
    ///   it leaves no row;
    /// - an open row this handshake did NOT report is closed `resolved_by_node`:
    ///   the node's journal left `outcome_unknown` by a path the server does not
    ///   see (a proven status lookup, a local reconciliation).
    ///
    /// ⛔ The last rule relies on the handshake reporting the node's COMPLETE
    /// ambiguous set, which is what `Node::reconcile` sends: every attempt its
    /// journal holds `outcome_unknown`. Every instant is the transaction's
    /// `now()`, so the rows of one handshake share one instant.
    pub async fn record_ambiguous_reports(
        &self,
        node_id: &str,
        reported: &[(&AmbiguousAttempt, &Directive)],
    ) -> Result<(), sqlx::Error> {
        let mut tx = crate::db::begin(&self.pool).await?;
        for (attempt, directive) in reported {
            match directive {
                Directive::NeedsAdjudication { reason, .. } => {
                    sqlx::query(
                        "INSERT INTO node_ambiguous_attempts \
                           (node_id, attempt_id, operation_id, reason, \
                            first_reported_at, last_reported_at, report_count) \
                         VALUES ($1, $2, $3, $4, now(), now(), 1) \
                         ON CONFLICT (node_id, attempt_id) DO UPDATE SET \
                           operation_id = EXCLUDED.operation_id, \
                           reason = EXCLUDED.reason, \
                           last_reported_at = EXCLUDED.last_reported_at, \
                           first_reported_at = CASE \
                             WHEN node_ambiguous_attempts.closed_at IS NULL \
                             THEN node_ambiguous_attempts.first_reported_at \
                             ELSE EXCLUDED.first_reported_at END, \
                           report_count = CASE \
                             WHEN node_ambiguous_attempts.closed_at IS NULL \
                             THEN node_ambiguous_attempts.report_count + 1 \
                             ELSE 1 END, \
                           closed_at = NULL, closure = NULL, closure_evidence = NULL",
                    )
                    .bind(node_id)
                    .bind(&attempt.attempt_id)
                    .bind(&attempt.operation_id)
                    .bind(reason)
                    .execute(&mut *tx)
                    .await?;
                }
                Directive::Adjudicated { evidence, .. } => {
                    // The row closes and, when the closure is an OPERATOR's
                    // verdict, the hold that attempt's unknown outcome kept
                    // counted settles with it, in this transaction
                    // (`SIGNOFF-REPAIR.4.5.1.1`). A closure by the server's own
                    // receipt settles nothing here: that receipt is the result,
                    // and its fold already settled the reservation.
                    let verdict: Option<Option<String>> = sqlx::query_scalar(
                        "UPDATE node_ambiguous_attempts \
                         SET closed_at = now(), last_reported_at = now(), \
                             closure = 'adjudicated', closure_evidence = $3 \
                         WHERE node_id = $1 AND attempt_id = $2 AND closed_at IS NULL \
                         RETURNING operator_verdict",
                    )
                    .bind(node_id)
                    .bind(&attempt.attempt_id)
                    .bind(evidence)
                    .fetch_optional(&mut *tx)
                    .await?;
                    if let Some(Some(verdict)) = verdict {
                        crate::budget::settle_adjudicated_hold_in_tx(
                            &mut *tx,
                            node_id,
                            &attempt.attempt_id,
                            &verdict,
                            chrono::Utc::now(),
                        )
                        .await?;
                    }
                }
            }
        }
        let reported_ids: Vec<&str> = reported
            .iter()
            .map(|(attempt, _)| attempt.attempt_id.as_str())
            .collect();
        sqlx::query(
            "UPDATE node_ambiguous_attempts \
             SET closed_at = now(), closure = 'resolved_by_node' \
             WHERE node_id = $1 AND closed_at IS NULL AND attempt_id <> ALL($2)",
        )
        .bind(node_id)
        .bind(&reported_ids)
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    /// Consume a proof nonce, in ONE statement (`SIGNOFF-REPAIR.4.2.2`).
    ///
    /// `ON CONFLICT DO NOTHING RETURNING` is the whole decision: the first
    /// presentation inserts and returns a row, every later presentation of the
    /// same bytes returns none. Nothing is read and then written, so there is no
    /// window between deciding and recording — the shape `.4.1.1`'s issuance
    /// uses for the same reason, and the reason a raised unique violation is not
    /// used instead (`docs/knowledge/a-raised-constraint-cannot-be-a-recorded-refusal.md`:
    /// a constraint error aborts the transaction, and this runs inside one).
    ///
    /// Retention is pruned here rather than swept: a replay is useless once the
    /// certificate it presents has expired, and the certificate's own TTL is ten
    /// minutes, so an hour is a wide margin. The delete is scoped to this node,
    /// so it touches a handful of rows on a path that runs once per reconnect or
    /// rotation — never per poll.
    ///
    /// Takes the caller's executor rather than the pool, so the rotation can
    /// consume inside the transaction that already holds its node row — a
    /// rotation that then fails burns no nonce, and the consume cannot contend
    /// with the lock its own transaction is holding.
    async fn consume_proof_nonce<'e, E>(
        &self,
        mut executor: E,
        node_id: &str,
        nonce: &str,
    ) -> Result<(), ApiError>
    where
        E: std::ops::DerefMut,
        for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
    {
        if nonce.is_empty() || nonce.len() > 200 {
            return Err(ApiError::proof_refused());
        }
        sqlx::query(
            "DELETE FROM node_proof_nonces \
             WHERE node_id = $1 AND seen_at < now() - interval '1 hour'",
        )
        .bind(node_id)
        .execute(&mut *executor)
        .await?;
        let consumed: Option<String> = sqlx::query_scalar(
            "INSERT INTO node_proof_nonces (nonce, node_id) VALUES ($1, $2) \
             ON CONFLICT DO NOTHING RETURNING nonce",
        )
        .bind(nonce)
        .bind(node_id)
        .fetch_optional(&mut *executor)
        .await?;
        match consumed {
            Some(_) => Ok(()),
            None => {
                crate::telemetry::metrics().incr("handshake_refusals");
                Err(ApiError::proof_refused())
            }
        }
    }

    /// Verify the handshake's certificate proof: the presented leaf must chain
    /// to this deployment's CA within its validity window (webpki), its
    /// fingerprint must be registered for THIS node and neither revoked nor
    /// expired (the row check — `.1.3` writes `revoked_at`), and the signature
    /// must verify over the canonical channel fields against the leaf's key.
    /// Everything runs BEFORE any ledger fact (cursor, replay, receipts) is
    /// read; a node with no certificate and a node with a bad proof fail
    /// IDENTICALLY (no existence leak).
    pub async fn verify_cert_proof(&self, req: &HandshakeRequest) -> Result<(), ApiError> {
        let refused = || {
            crate::telemetry::metrics().incr("handshake_refusals");
            ApiError::proof_refused()
        };
        let cert_der = decode_hex(&req.cert_der).ok_or_else(refused)?;
        let signature = decode_hex(&req.proof_signature).ok_or_else(refused)?;
        self.cas.verify_leaf(&cert_der).map_err(|_| refused())?;
        let fingerprint = crate::ca::cert_fingerprint(&cert_der);
        let row: Option<(String, bool)> = sqlx::query_as(
            "SELECT node_id, (revoked_at IS NOT NULL OR expires_at <= now()) \
             FROM node_certificates WHERE cert_fingerprint = $1",
        )
        .bind(&fingerprint)
        .fetch_optional(&self.pool)
        .await?;
        let Some((node_id, unusable)) = row else {
            return Err(ApiError::proof_refused());
        };
        if node_id != req.node_id || unusable {
            return Err(ApiError::proof_refused());
        }
        let coverage = ProofCoverage {
            channel_version: req.channel_version,
            node_id: &req.node_id,
            last_acked_cursor: req.last_acked_cursor,
            pending_operations: &req.pending_operations,
            ambiguous_attempts: &req.ambiguous_attempts,
            nonce: &req.nonce,
        };
        // The canonical form is the mirrored struct's JSON: field order and
        // encoding are fixed by the struct shape on both sides.
        let canonical = serde_json::to_vec(&coverage)
            .map_err(|e| ApiError::bad_request(format!("unencodable handshake fields: {e}")))?;
        let spki = crate::ca::extract_point(&cert_der).map_err(|_| ApiError::proof_refused())?;
        crate::ca::verify_signature(&spki, &canonical, &signature)
            .map_err(|_| ApiError::proof_refused())
    }

    /// The rotate proof check (the same ladder over the rotate coverage), run
    /// INSIDE the caller's transaction.
    ///
    /// # Why this is not a pool read (`SIGNOFF-REPAIR.4.2.1`)
    ///
    /// The rotation's DECISION (this certificate is live) and its EFFECT (a new
    /// active certificate) used to be separate statements on the pool, so a
    /// revocation landing between them left the node holding a usable
    /// certificate it had just been denied. Measured: with the rotation stalled
    /// after its proof check, a complete revocation ran, and the node finished
    /// with one live certificate.
    ///
    /// The caller now locks the node row first — the same row, in the same mode,
    /// that the revocation locks before it changes anything — so the two
    /// serialize. A rotation that wins the row commits a certificate the
    /// revocation's later `UPDATE` then sees and revokes; one that loses it
    /// re-reads the certificate HERE, after the revocation committed, and is
    /// refused. This is `verify_fencing_in_tx`'s shape applied to the same
    /// check-vs-commit window (`.2.2`).
    pub async fn verify_rotate_proof_in_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, Postgres>,
        req: &RotateRequest,
    ) -> Result<(), ApiError> {
        let cert_der = decode_hex(&req.cert_der).ok_or_else(ApiError::proof_refused)?;
        let signature = decode_hex(&req.proof_signature).ok_or_else(ApiError::proof_refused)?;
        self.cas
            .verify_leaf(&cert_der)
            .map_err(|_| ApiError::proof_refused())?;
        let fingerprint = crate::ca::cert_fingerprint(&cert_der);
        let row: Option<(String, bool)> = sqlx::query_as(
            "SELECT node_id, (revoked_at IS NOT NULL OR expires_at <= now()) \
             FROM node_certificates WHERE cert_fingerprint = $1",
        )
        .bind(&fingerprint)
        .fetch_optional(&mut **tx)
        .await?;
        let Some((node_id, unusable)) = row else {
            return Err(ApiError::proof_refused());
        };
        if node_id != req.node_id || unusable {
            return Err(ApiError::proof_refused());
        }
        let coverage = RotateCoverage {
            channel_version: req.channel_version,
            node_id: &req.node_id,
            cert_der: &req.cert_der,
            nonce: &req.nonce,
        };
        let canonical = serde_json::to_vec(&coverage)
            .map_err(|e| ApiError::bad_request(format!("unencodable rotate fields: {e}")))?;
        let spki = crate::ca::extract_point(&cert_der).map_err(|_| ApiError::proof_refused())?;
        crate::ca::verify_signature(&spki, &canonical, &signature)
            .map_err(|_| ApiError::proof_refused())
    }

    /// Verify a fencing token against the node's lease: the token must be the
    /// latest handshake's AND the lease must still be live. A missing/mismatched
    /// token and an expired lease are refused differently (the node can tell a
    /// fenced credential from a lapsed one), but neither reads any ledger fact.
    ///
    /// The liveness comparison is the DATABASE's (`SIGNOFF-REPAIR.4.2.3.1`): the
    /// column is written by the database, `node_presence.online` is derived from
    /// it on that clock, and this statement is its own transaction, so `now()`
    /// IS the database clock here. Comparing a returned instant against the
    /// process's `Utc::now()` — which is what this did — would have made the
    /// admission check and the published presence fact disagree by exactly the
    /// process↔database skew.
    pub async fn verify_fencing(
        &self,
        node_id: &str,
        token: &str,
        lease_epoch: i64,
    ) -> Result<(), ApiError> {
        let live: Option<bool> = sqlx::query_scalar(
            "SELECT lease_expires_at > now() FROM node_leases \
             WHERE node_id = $1 AND fencing_token = $2 AND lease_epoch = $3",
        )
        .bind(node_id)
        .bind(token)
        .bind(lease_epoch)
        .fetch_optional(&self.pool)
        .await?;
        match live {
            None => {
                crate::telemetry::metrics().incr("lease_refusals");
                Err(ApiError::fencing_refused())
            }
            Some(false) => {
                crate::telemetry::metrics().incr("lease_refusals");
                Err(ApiError::lease_expired())
            }
            Some(true) => Ok(()),
        }
    }

    /// The check-vs-commit re-verification (`.2.2`): the same fencing facts,
    /// checked INSIDE the caller's transaction with the lease row locked — a
    /// handshake that rotates the lease between an admission check and the
    /// apply is observed here (the row no longer matches), so a fenced session
    /// can never ride a stale admission into the write.
    ///
    /// ⛔ **`clock_timestamp()`, NOT `now()`** (`SIGNOFF-REPAIR.4.2.3.1`). The
    /// sibling above may use `now()` because its statement IS its transaction.
    /// Here the caller's transaction is already open and may have waited in it:
    /// `events` takes the tenant guard's shared mode first, which blocks behind
    /// a revocation holding the exclusive mode for as long as that takes. `now()`
    /// is `transaction_timestamp()` — the instant that transaction BEGAN — so
    /// reading it here would admit a lease that lapsed during the wait, which is
    /// `.4.2.3`'s revival defect re-entering through the clock instead of
    /// through the write. `clock_timestamp()` advances inside the transaction
    /// and must be sampled after the row lock is taken. A volatile expression
    /// in SELECT's target list can run in an Index Scan below LockRows, before
    /// blocking on an unchanged row. Read the matched expiry under that lock,
    /// then read the database clock in a separate statement (R1124).
    pub async fn verify_fencing_in_tx(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        node_id: &str,
        token: &str,
        lease_epoch: i64,
    ) -> Result<(), ApiError> {
        let expiry: Option<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT lease_expires_at FROM node_leases \
             WHERE node_id = $1 AND fencing_token = $2 AND lease_epoch = $3 \
             FOR UPDATE",
        )
        .bind(node_id)
        .bind(token)
        .bind(lease_epoch)
        .fetch_optional(&mut **tx)
        .await?;
        let Some(expiry) = expiry else {
            crate::telemetry::metrics().incr("lease_refusals");
            return Err(ApiError::fencing_refused());
        };
        // Keep the lease row locked across both statements. Token/epoch cannot
        // rotate, and the advancing clock cannot precede acquisition of its row.
        let at: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&mut **tx)
            .await?;
        if expiry <= at {
            crate::telemetry::metrics().incr("lease_refusals");
            Err(ApiError::lease_expired())
        } else {
            Ok(())
        }
    }

    /// Issue (or rotate) the node's lease: a FRESH fencing token every handshake,
    /// expiry `LEASE_TTL` out, and a bumped lease EPOCH (`.2.2`). The old token
    /// is fenced by the rotation — a stale process's heartbeats/events stop being
    /// accepted the moment a newer handshake lands, and its epoch-bound renewals
    /// match no row. The token is generated IN PostgreSQL (`gen_random_uuid()`)
    /// in the same statement that writes the row — 128 bits of server entropy,
    /// never client-chosen.
    ///
    /// # The expiry is the DATABASE's (`SIGNOFF-REPAIR.4.2.3.1`)
    ///
    /// `lease_expires_at` is computed `now() + LEASE_TTL` in the statement, not
    /// `Utc::now() + LEASE_TTL` in this process, and the statement RETURNS what
    /// it wrote. Every reader compares the column against a database clock —
    /// `node_presence.online`, the renewal's own `WHERE`, both
    /// admission checks — so producing it here in process terms made the lease's
    /// real duration `LEASE_TTL` plus the process↔database skew, and the
    /// published 60 s a nominal figure no reader actually got.
    ///
    /// ⚠️ `now` is still this server's OWN observation instant and is still
    /// written to `last_seen_at`/`issued_at`, which are records rather than
    /// predicates — nothing in `crates` or `migrations` compares them. Keeping
    /// them here is also what leaves a fixture able to drive a process clock
    /// that disagrees with the database's on a single host, which is the only
    /// way the property above can be falsified at all.
    pub async fn issue_lease(
        &self,
        node_id: &str,
        now: DateTime<Utc>,
    ) -> Result<(String, i64, DateTime<Utc>), sqlx::Error> {
        let (token, epoch, expires): (String, i64, DateTime<Utc>) = sqlx::query_as(
            "INSERT INTO node_leases (node_id, fencing_token, lease_expires_at, last_seen_at, \
                                      issued_at, lease_epoch) \
             VALUES ($1, 'fnc_' || gen_random_uuid()::text, \
                     now() + make_interval(secs => $3), $2, $2, 1) \
             ON CONFLICT (node_id) DO UPDATE SET \
               fencing_token = EXCLUDED.fencing_token, \
               lease_expires_at = EXCLUDED.lease_expires_at, \
               last_seen_at = EXCLUDED.last_seen_at, \
               issued_at = EXCLUDED.issued_at, \
               lease_epoch = node_leases.lease_epoch + 1 \
             RETURNING fencing_token, lease_epoch, lease_expires_at",
        )
        .bind(node_id)
        .bind(now)
        .bind(lease_ttl_seconds())
        .fetch_one(&self.pool)
        .await?;
        Ok((token, epoch, expires))
    }

    /// Renew a LIVE lease (the caller already verified the fencing token): push
    /// `lease_expires_at` and `last_seen_at` forward. The epoch the caller saw
    /// rides the WHERE (`.2.2`): a renewal whose handshake was superseded
    /// between the check and this write matches no row and is refused — a
    /// stale heartbeat can never extend the session that fenced it.
    ///
    /// # A renewal also requires a usable credential (`SIGNOFF-REPAIR.4.1.3`)
    ///
    /// `.1.3.1` decided that revoking a node gates its RE-ENTRY and does not cut
    /// the running session. Measured, re-entry was never required of a node that
    /// simply never stopped: `heartbeat` read no ledger fact, so a revoked node
    /// renewed its lease every `LEASE_TTL` for ever, never needed the handshake
    /// that would have refused it, and kept polling, acking and emitting events.
    /// Revocation of a running node was permanently ineffective.
    ///
    /// So the credential check goes HERE and deliberately not in `verify_fencing`.
    /// Poll, ack and events keep their pure fencing check, which is exactly the
    /// bounded tail `.1.3.1` chose: the session in flight is not cut, it simply
    /// stops being extended, and it lapses within `LEASE_TTL`. Folding the
    /// condition into the UPDATE rather than checking first leaves no window
    /// between the decision and the write.
    ///
    /// The certificate's liveness is read on the DATABASE clock — the column is
    /// written by the database, and `verify_cert_proof` asks the same question
    /// the same way (`.3.4.3`'s lesson about comparing instants across clocks).
    ///
    /// # A renewal also requires a lease that is still LIVE (`SIGNOFF-REPAIR.4.2.3`)
    ///
    /// The same rule, applied to the last condition the pre-check still owned
    /// alone. `verify_fencing` refuses an expired lease, but it is a separate
    /// statement: a renewal whose check passed and whose write then waited —
    /// behind a row lock, a saturated pool or the scheduler — used to write a
    /// fresh expiry onto a lease that had already lapsed, reviving a node whose
    /// session was over. Reproduced by driving the real route with the write
    /// stalled at the lease row, which is `.4.2.1`'s shape applied to the gap
    /// between these two statements.
    ///
    /// The expiry is compared on the DATABASE clock, like the certificate
    /// predicate beside it. That is deliberate on two counts: one statement must
    /// not mix two clocks, and `node_presence` — the product's published answer
    /// to "is this node online?" — is `lease_expires_at > now()` on the same
    /// clock. The write and the fact the operator reads agree by construction,
    /// so a renewal can never succeed for a node the API simultaneously reports
    /// `offline`. ⚠️ When this was written `verify_fencing` still compared
    /// against the process's `Utc::now()`; `.4.2.3.1` moved it, so the column
    /// now has ONE clock rather than agreeing readers and a disagreeing one.
    ///
    /// # The granted expiry is the DATABASE's too (`SIGNOFF-REPAIR.4.2.3.1`)
    ///
    /// The last cross-clock step this statement had. `lease_expires_at` used to
    /// be written `Utc::now() + LEASE_TTL` while every condition beside it —
    /// the lease's own liveness, the certificate's — was compared against
    /// `now()`, so a heartbeat from a process whose clock ran ahead extended the
    /// session by `LEASE_TTL` plus the skew. It is now `now() + LEASE_TTL`, and
    /// the `now()` that grants the new expiry is the SAME instant as the `now()`
    /// that checked the old one: `now()` is `transaction_timestamp()` and this
    /// statement is its own transaction, so the check and the grant share one
    /// reading of one clock rather than merely agreeing about which clock.
    pub async fn renew_lease(
        &self,
        node_id: &str,
        lease_epoch: i64,
        now: DateTime<Utc>,
    ) -> Result<DateTime<Utc>, sqlx::Error> {
        let renewed: Option<DateTime<Utc>> = sqlx::query_scalar(
            "UPDATE node_leases \
             SET lease_expires_at = now() + make_interval(secs => $3), last_seen_at = $2 \
             WHERE node_id = $1 AND lease_epoch = $4 \
               AND node_leases.lease_expires_at > now() \
               AND EXISTS (SELECT 1 FROM node_certificates c \
                           WHERE c.node_id = node_leases.node_id \
                             AND c.revoked_at IS NULL AND c.expires_at > now()) \
             RETURNING lease_expires_at",
        )
        .bind(node_id)
        .bind(now)
        .bind(lease_ttl_seconds())
        .bind(lease_epoch)
        .fetch_optional(&self.pool)
        .await?;
        match renewed {
            Some(expiry) => Ok(expiry),
            None => Err(sqlx::Error::RowNotFound),
        }
    }

    /// Why a renewal matched no row. The DECISION was already made by the
    /// UPDATE — this only chooses the wording, so a node can tell a fenced
    /// session (re-handshake and continue) from a withdrawn credential
    /// (re-handshaking will not help). A read that itself fails falls back to
    /// the fencing wording: the refusal is right either way, only the
    /// explanation would be a guess.
    ///
    /// `.4.2.3` added a THIRD way to match no row — a lease that lapsed before
    /// the write landed — and it is named here so the wire answer does not
    /// depend on the timing: a heartbeat arriving just after the expiry is
    /// refused by `verify_fencing` as `lease_expired`, and one whose write is
    /// overtaken by the expiry must say the same thing rather than blame a
    /// token that is perfectly good. Both facts are read in ONE statement, so
    /// the two halves of the answer come from one snapshot.
    ///
    /// Precedence follows the node's remedy, most severe first: a withdrawn
    /// credential cannot be fixed by re-handshaking, while a lapsed lease and a
    /// fenced epoch both can.
    async fn classify_renewal_refusal(&self, node_id: &str, lease_epoch: i64) -> ApiError {
        let facts: Result<(bool, bool), sqlx::Error> = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM node_certificates \
                            WHERE node_id = $1 AND revoked_at IS NULL \
                              AND expires_at > now()) AS usable, \
                    EXISTS (SELECT 1 FROM node_leases \
                            WHERE node_id = $1 AND lease_epoch = $2 \
                              AND lease_expires_at <= now()) AS lapsed",
        )
        .bind(node_id)
        .bind(lease_epoch)
        .fetch_one(&self.pool)
        .await;
        match facts {
            Ok((false, _)) => {
                crate::telemetry::metrics().incr("lease_refusals");
                ApiError::credential_refused()
            }
            Ok((true, true)) => {
                crate::telemetry::metrics().incr("lease_refusals");
                ApiError::lease_expired()
            }
            _ => ApiError::fencing_refused(),
        }
    }

    /// One node's observable presence (`node_presence`, migration 0009). `None`
    /// when the node is not enrolled.
    /// `SIGNOFF-REPAIR.3.5.5`: the tenant is a REQUIRED argument, not an option.
    /// Making it a parameter rather than a filter applied by the caller means a
    /// future caller cannot forget it — the type system asks the question.
    pub async fn presence(
        &self,
        node_id: &str,
        tenant_id: &str,
    ) -> Result<Option<PresenceResponse>, sqlx::Error> {
        #[derive(sqlx::FromRow)]
        struct PresenceRow {
            online: bool,
            suspended: bool,
            retired: bool,
            last_seen_at: Option<DateTime<Utc>>,
            lease_expires_at: Option<DateTime<Utc>>,
            concurrency: Option<i64>,
            in_flight: i64,
            availability: Option<Value>,
            now: DateTime<Utc>,
        }
        let row: Option<PresenceRow> = sqlx::query_as(
            "SELECT online, suspended, retired, last_seen_at, lease_expires_at, \
                    (SELECT v.profile->'availability' \
                     FROM profile_versions v JOIN agent_profiles p ON p.role_id = v.role_id \
                     WHERE v.role_id = node_presence.node_id AND v.version = p.current_version) AS availability, \
                    now() AS now, \
                    (SELECT (v.profile->'availability'->>'concurrency')::bigint \
                     FROM profile_versions v JOIN agent_profiles p ON p.role_id = v.role_id \
                     WHERE v.role_id = $1 AND v.version = p.current_version) AS concurrency, \
                    in_flight \
             FROM node_presence WHERE node_id = $1 AND tenant_id = $2",
        )
        .bind(node_id)
        .bind(tenant_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| {
            let hold = crate::presence::hold_from_stored(r.availability.as_ref(), r.now);
            PresenceResponse {
                node_id: node_id.to_string(),
                online: r.online,
                suspended: r.suspended,
                last_seen_at: r.last_seen_at,
                lease_expires_at: r.lease_expires_at,
                state: crate::presence::presence_state(
                    true,
                    r.retired,
                    r.suspended,
                    r.online,
                    r.concurrency,
                    r.in_flight,
                    hold.as_ref(),
                )
                .as_str()
                .to_string(),
                hold: hold.as_ref().map(|h| h.wire_name().to_string()),
            }
        }))
    }
}

/// Decode a lowercase hex string to bytes (`None` on odd length or a non-hex
/// digit). Used for the handshake proof; NOT a general-purpose codec.
fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    hex.as_bytes()
        .chunks(2)
        .map(|pair| {
            let hi = (pair[0] as char).to_digit(16)?;
            let lo = (pair[1] as char).to_digit(16)?;
            Some(((hi << 4) | lo) as u8)
        })
        .collect()
}

// ── Transactional bodies (`PHASE-0.6.2`) ────────────────────────────────────────

/// The transactional body of [`NodeChannelState::enqueue`]: the `.6.1` command
/// transaction enqueues an invite/challenge work item in the SAME transaction as
/// the thread event that produced it — an invitation exists iff its inbox row does.
/// The decision metadata (`.1.5.2`, ADR-008) rides the row: the admitting
/// authorization record, the policy digest, the decision time (the node-side
/// freshness TTL runs from it), and the tenant's epoch AT DECISION TIME.
/// §10.7's *maximum offline backlog* (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.3`): the
/// most rows a node may hold UNDELIVERED — the ladder's `queued` and `offered`
/// rungs, work the server has not confirmed the node holds — before a dispatch
/// to it is refused. A dev-profile constant in the shape of the open-call
/// fan-out caps (`recruitment::MAX_OPEN_CALLS_PER_*`): ⛔ not a measured figure
/// (`SIGNOFF-REPAIR.11.6`), a bound where there was none. §10.2 wants a
/// reconnecting node to receive *unexpired advertisements after its cursor,
/// not an unlimited historical flood*; this is what keeps the flood bounded at
/// the source, and the refusal is recorded like every storm control.
pub const MAX_OFFLINE_BACKLOG: i64 = 64;

/// The rows a node holds undelivered: `queued` (never handed to a transport)
/// and `offered` (on the wire, not confirmed). Read from the ladder view so
/// the exclusions come from its precedence — a consumed, dead-lettered, revoked
/// or expired row is not backlog, and neither is one the node holds.
pub(crate) async fn undelivered_in_tx<'e, E>(mut tx: E, node_id: &str) -> Result<i64, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_scalar(
        "SELECT count(*) FROM node_inbox_state \
         WHERE node_id = $1 AND delivery_state IN ('queued', 'offered')",
    )
    .bind(node_id)
    .fetch_one(&mut *tx)
    .await
}

/// The node's cursor high-water mark, as [`NodeChannelState::current_cursor`]
/// reads it: the greater of the durable mark and the ledger's own maximum.
const CURRENT_CURSOR_SQL: &str = "SELECT GREATEST( \
     COALESCE((SELECT high_water FROM node_inbox_cursors WHERE node_id = $1), 0), \
     COALESCE((SELECT MAX(cursor) FROM node_inbox WHERE node_id = $1), 0))";

/// Allocate the next cursor of a node's inbox ledger (`SIGNOFF-REPAIR.4.3.2`).
///
/// One row per node (`node_inbox_cursors`, migration `0103`) holds the node's
/// DURABLE high-water mark, and this statement bumps it as it reads it: the
/// next cursor is one above the greater of the mark and the ledger's current
/// maximum, so the mark never goes down and a row written past it is never
/// numbered under. Every writer allocates here — the two enqueues and the
/// quarantine replay.
///
/// Until this leaf every writer computed `COALESCE(MAX(cursor), 0) + 1` over
/// the rows that HAPPENED to remain, and the three refusals compared the node's
/// reported cursor with that same maximum. The retention prune deletes
/// delivered rows, the top of the ledger included, so a node that had
/// acknowledged up to N and then had those rows pruned was refused
/// `cursor_ahead` at every handshake, poll and ack, and every row written
/// afterwards took a cursor ≤ N that its `cursor > N` replay never offered.
///
/// The row is also the natural per-node lock: a second concurrent allocation
/// waits on it and reads the bumped value, so two writers never compute one
/// cursor twice — observed by `concurrent_enqueues_to_one_node_serialize_on_its_mark`
/// (`SIGNOFF-REPAIR.4.3.4`), which holds the row, sees a second enqueue blocked
/// on it with nothing written, and releases it to the next cursor.
pub(crate) async fn next_cursor_in_tx<'e, E>(mut tx: E, node_id: &str) -> Result<i64, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_scalar(
        "INSERT INTO node_inbox_cursors (node_id, high_water) \
         VALUES ($1, (SELECT COALESCE(MAX(cursor), 0) FROM node_inbox WHERE node_id = $1) + 1) \
         ON CONFLICT (node_id) DO UPDATE \
            SET high_water = GREATEST(node_inbox_cursors.high_water, \
                                      (SELECT COALESCE(MAX(cursor), 0) FROM node_inbox \
                                        WHERE node_id = $1)) + 1 \
         RETURNING high_water",
    )
    .bind(node_id)
    .fetch_one(&mut *tx)
    .await
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn enqueue_in_tx<'e, E>(
    mut tx: E,
    node_id: &str,
    command_id: &str,
    tenant_id: &str,
    thread_id: &str,
    payload: &Value,
    authz_ref: &str,
    policy_digest: &str,
    decided_at: DateTime<Utc>,
    revocation_epoch: i64,
) -> Result<i64, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    let cursor = next_cursor_in_tx(&mut *tx, node_id).await?;
    sqlx::query_scalar(
        "INSERT INTO node_inbox (node_id, cursor, command_id, tenant_id, thread_id, payload, \
                                 authz_ref, policy_digest, decided_at, revocation_epoch) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
         RETURNING cursor",
    )
    .bind(node_id)
    .bind(cursor)
    .bind(command_id)
    .bind(tenant_id)
    .bind(thread_id)
    .bind(payload)
    .bind(authz_ref)
    .bind(policy_digest)
    .bind(decided_at)
    .bind(revocation_epoch)
    .fetch_one(&mut *tx)
    .await
}

/// The transactional body of [`NodeChannelState::record_event`].
pub(crate) async fn record_event_in_tx<'e, E>(
    mut tx: E,
    node_id: &str,
    event_id: &str,
    operation_id: &str,
    payload: &Value,
    now: DateTime<Utc>,
) -> Result<bool, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    Ok(sqlx::query(
        "INSERT INTO node_events (event_id, node_id, operation_id, payload, received_at) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (node_id, event_id) DO NOTHING",
    )
    .bind(event_id)
    .bind(node_id)
    .bind(operation_id)
    .bind(payload)
    .bind(now)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1)
}

/// The transactional body of [`NodeChannelState::load_command`].
pub(crate) async fn load_command_in_tx<'e, E>(
    mut tx: E,
    node_id: &str,
    command_id: &str,
) -> Result<Option<(String, String, Value)>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_as::<_, (String, String, Value)>(
        "SELECT tenant_id, thread_id, payload FROM node_inbox \
         WHERE node_id = $1 AND command_id = $2",
    )
    .bind(node_id)
    .bind(command_id)
    .fetch_optional(&mut *tx)
    .await
}

#[derive(sqlx::FromRow)]
pub(crate) struct TenantWorkCommand {
    pub tenant_id: String,
    pub thread_id: String,
    pub payload: Value,
    pub work_root_command_id: Option<String>,
    pub work_binding_immutable: bool,
}

/// The same lookup, bound to the tenant whose authority guard the caller holds
/// (`SIGNOFF-REPAIR.3.3.4.5`). The fold's effect SQL names the guarded tenant, so
/// a row that changed between the pre-lock resolution and this guarded read
/// matches nothing instead of being folded under a guard that does not cover it.
/// Lock the physical command before result claims, serializing with retry
/// administration while keeping its reservation and logical root together.
pub(crate) async fn load_command_for_tenant_in_tx<'e, E>(
    mut tx: E,
    node_id: &str,
    command_id: &str,
    tenant_id: &str,
) -> Result<Option<TenantWorkCommand>, sqlx::Error>
where
    E: std::ops::DerefMut,
    for<'c> &'c mut <E as std::ops::Deref>::Target: sqlx::Executor<'c, Database = Postgres>,
{
    sqlx::query_as::<_, TenantWorkCommand>(
        "SELECT tenant_id, thread_id, payload, work_root_command_id, work_binding_immutable \
         FROM node_inbox \
         WHERE node_id = $1 AND command_id = $2 AND tenant_id = $3 FOR UPDATE",
    )
    .bind(node_id)
    .bind(command_id)
    .bind(tenant_id)
    .fetch_optional(&mut *tx)
    .await
}

/// The tenant whose authority guard must be held before a node event's effect is
/// applied — resolved BEFORE any lock is taken, so the guard can be acquired
/// first and the node's lease row second (`SIGNOFF-REPAIR.3.3.4.5`).
///
/// `None` means the event has no tenant-bound effect: an ordinary channel
/// receipt, or a command this node's ledger does not hold. Those record their
/// receipt and change nothing else, so there is nothing to order.
///
/// A stored tenant that is not a tenant id is refused rather than folded: an
/// effect no guard can cover must not be applied unordered.
async fn result_tenant_in_tx(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    node_id: &str,
    payload: &Value,
    channel_version: u32,
) -> Result<Option<reasonbraid_core::TenantId>, ApiError> {
    let Some((_, command_id)) = crate::api::node_result_command(payload, channel_version) else {
        return Ok(None);
    };
    let stored: Option<String> = sqlx::query_scalar(
        "SELECT tenant_id FROM node_inbox WHERE node_id = $1 AND command_id = $2",
    )
    .bind(node_id)
    .bind(command_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    stored.parse().map(Some).map_err(|_| {
        eprintln!(
            "node channel: node {node_id} command {command_id} stores a tenant id that does not parse"
        );
        ApiError::internal()
    })
}

// ── HTTP surface ───────────────────────────────────────────────────────────────

/// The node channel router: `/v1/nodes/handshake` (the authenticated reconnect
/// exchange), `/v1/nodes/events` (node results), `/v1/nodes/ack` (cursor
/// acknowledgement), `/v1/nodes/poll` (live tail), `/v1/nodes/heartbeat` (lease
/// renewal), `/v1/nodes/presence` (observable online/offline state), and
/// `/v1/nodes/enroll` (the `.1.2.1` one-time-token enrollment — the token IS the
/// credential there, so that surface carries no principal header).
pub fn node_router(pool: PgPool, ca: Arc<crate::ca::ServerCa>) -> Router {
    node_router_with_ca_set(pool, Arc::new(crate::ca::CaSet::single(ca)))
}

/// [`node_router`] over the deployment's CA generations (`SIGNOFF-REPAIR.4.1.8.1`),
/// as `rb-server` serves it.
pub fn node_router_with_ca_set(pool: PgPool, cas: Arc<crate::ca::CaSet>) -> Router {
    let state = Arc::new(NodeChannelState::with_ca_set(pool, cas));
    Router::new()
        .route("/v1/nodes/handshake", post(handshake))
        .route("/v1/nodes/events", post(events))
        .route("/v1/nodes/ack", post(ack))
        .route("/v1/nodes/poll", post(poll))
        .route("/v1/nodes/heartbeat", post(heartbeat))
        .route("/v1/nodes/presence", get(presence))
        .route("/v1/nodes/enroll", post(enroll))
        .route("/v1/nodes/rotate", post(rotate))
        .with_state(state)
}

/// ADR-036's window on the node channel (`PHASE-8.6.4.4`): the current version
/// and the one before it, each request answered in its own. The `extensions`
/// slot has existed since version 6, and is validated in both served versions;
/// the server decides nothing on it.
fn check_version(version: u32, extensions: Option<&Extensions>) -> Result<(), ApiError> {
    if version != CHANNEL_VERSION && version != PREVIOUS_CHANNEL_VERSION {
        return Err(ApiError::protocol_incompatible(version));
    }
    if let Some(extensions) = extensions {
        extensions
            .validate()
            .map_err(|refusal| ApiError::invalid_extensions(refusal.to_string()))?;
    }
    Ok(())
}

async fn handshake(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<HandshakeRequest>,
) -> Result<Json<HandshakeResponse>, ApiError> {
    check_version(req.channel_version, req.extensions.as_ref())?;
    // Authentication FIRST: a handshake without a valid certificate proof is
    // refused before any ledger fact (cursor, replay, receipts) is read.
    state.verify_cert_proof(&req).await?;
    // Then the nonce, and the ORDER matters (`SIGNOFF-REPAIR.4.2.2`): consuming
    // it only after the signature verifies means an unauthenticated caller
    // cannot burn nonces, so forged traffic can never deny a legitimate node a
    // value it was about to use.
    let mut conn = state.pool.acquire().await?;
    state
        .consume_proof_nonce(&mut *conn, &req.node_id, &req.nonce)
        .await?;
    drop(conn);

    let current = state.current_cursor(&req.node_id).await?;
    if req.last_acked_cursor > current {
        return Err(ApiError::cursor_ahead(req.last_acked_cursor, current));
    }
    let replay = state.replay(&req.node_id, req.last_acked_cursor).await?;

    let mut directives = Vec::with_capacity(req.ambiguous_attempts.len());
    for attempt in &req.ambiguous_attempts {
        // An operator's verdict on file decides first
        // (`SIGNOFF-REPAIR.11.4.7.2.1.5.5`, §11.3's fourth option): the node
        // applies it as an adjudication whose evidence is the admission that
        // recorded it, and `record_ambiguous_reports` then closes the row.
        if let Some((verdict, record, reason)) = state
            .operator_verdict(&req.node_id, &attempt.attempt_id)
            .await?
        {
            directives.push(Directive::Adjudicated {
                attempt_id: attempt.attempt_id.clone(),
                terminal: verdict,
                evidence: format!("operator adjudication {record}: {reason}"),
            });
            continue;
        }
        // The receipt that adjudicates is THIS attempt's own result, never any
        // event under its operation (`SIGNOFF-REPAIR.4.4.1`).
        match state
            .result_receipt_for_attempt(&req.node_id, &attempt.operation_id, &attempt.attempt_id)
            .await?
        {
            Some(event_id) => directives.push(Directive::Adjudicated {
                attempt_id: attempt.attempt_id.clone(),
                terminal: "reconciled".to_string(),
                evidence: format!(
                    "server holds result {event_id} for attempt {} of operation {}",
                    attempt.attempt_id, attempt.operation_id
                ),
            }),
            None => directives.push(Directive::NeedsAdjudication {
                attempt_id: attempt.attempt_id.clone(),
                reason: format!(
                    "no server receipt for attempt {} of operation {} — provider proof or \
                     operator adjudication required",
                    attempt.attempt_id, attempt.operation_id
                ),
            }),
        }
    }
    // The operator's copy of what this handshake decided (`SIGNOFF-REPAIR.4.6.1.1`).
    // Without it the directive reached only the node, and §18.5's *ambiguous
    // attempts* had nothing a route could list.
    let reported: Vec<(&AmbiguousAttempt, &Directive)> =
        req.ambiguous_attempts.iter().zip(&directives).collect();
    state
        .record_ambiguous_reports(&req.node_id, &reported)
        .await?;

    let mut known_events = Vec::new();
    for operation_id in &req.pending_operations {
        if let Some(event_id) = state
            .event_id_for_operation(&req.node_id, operation_id)
            .await?
        {
            known_events.push(KnownEvent {
                operation_id: operation_id.clone(),
                event_id,
            });
        }
    }

    // The authenticated reconnect issued a fresh lease: a NEW fencing token and
    // a bumped epoch, so a stale process fenced by this rotation is refused from
    // here on — its token, its epoch-bound renewals, and its writes all fail.
    let (fencing_token, lease_epoch, lease_expires_at) =
        state.issue_lease(&req.node_id, Utc::now()).await?;
    let (revocation_epochs, server_time) = state.epochs_and_server_time(&req.node_id).await?;
    // The prompt half of the advertisement (`SIGNOFF-REPAIR.5.3.5.1.1`): the
    // node is told how many offers await its role, and reads them as its role.
    let offers_pending = state.offers_pending(&req.node_id).await?;

    // Answered in the request's own version (ADR-036 §4): a version-5 node, whose
    // reader refuses unknown fields, is not sent the range it has no field for.
    Ok(Json(HandshakeResponse {
        channel_version: req.channel_version,
        current_cursor: current,
        replay,
        directives,
        known_events,
        fencing_token,
        lease_expires_at,
        revocation_epochs,
        lease_epoch,
        server_time,
        offers_pending,
        serves: Some(ChannelVersionRange::SERVED),
        extensions: None,
    }))
}

/// The certificate rotation (`.1.2.2`): the node presents its CURRENT
/// certificate (proof over the rotate coverage) and receives a FRESH key +
/// certificate for the same node id. Rotation is ADDITIVE — the old
/// fingerprint stays valid until expiry or revocation (`.1.3`), so a running
/// session is never cut; the fresh identity rides the NEXT handshake.
async fn rotate(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<RotateRequest>,
) -> Result<Json<RotateResponse>, ApiError> {
    check_version(req.channel_version, req.extensions.as_ref())?;

    // ONE transaction, and the node row is locked FIRST
    // (`SIGNOFF-REPAIR.4.2.1`). The proof check, the host lookup and the insert
    // used to be three statements on the pool, so the rotation's decision and
    // its effect were not atomic with respect to a revocation: a revocation that
    // committed between them left the node holding a certificate it had just
    // been denied — and since `.4.1.3` and `.4.1.3.1` both gate on exactly that
    // certificate, the node's lease renewal and its work delivery came back.
    //
    // The lock is the one the revocation already takes before it changes
    // anything ("tenant-bound selection inside the guard, locked before the
    // change"), so no new lock, no new guard and no new ordering are invented —
    // the two paths simply take the same row in the same mode. A rotation that
    // wins it commits a certificate the revocation's later UPDATE sees and
    // revokes; one that loses it re-reads the certificate after the revocation
    // committed and is refused. Both orders are correct, which is the property
    // the unrepaired shape did not have.
    let mut tx = crate::db::begin(&state.pool).await?;
    let host_claim: Option<String> = sqlx::query_scalar(
        "SELECT h.name FROM nodes n JOIN hosts h ON n.host_id = h.host_id \
         WHERE n.node_id = $1 FOR UPDATE OF n",
    )
    .bind(&req.node_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(host_claim) = host_claim else {
        return Err(ApiError::unknown_node(&req.node_id));
    };
    // AFTER the lock: a rotation that queued behind a revocation reads the
    // certificate as that revocation left it.
    state.verify_rotate_proof_in_tx(&mut tx, &req).await?;
    // And after the signature, so forged traffic cannot burn nonces
    // (`SIGNOFF-REPAIR.4.2.2`). Inside THIS transaction, which already holds the
    // node row: a rotation that fails burns no nonce.
    state
        .consume_proof_nonce(&mut *tx, &req.node_id, &req.nonce)
        .await?;

    // `SIGNOFF-REPAIR.4.1.6`: a typed refusal, not an unwind. Issuance now
    // checks the claim before the token is written, so a stored host name that
    // the library refuses means a row predating that check — the rotation says
    // so instead of dropping the connection.
    let leaf = crate::ca::issue_node_leaf(&state.cas.issuer(), &req.node_id, &host_claim)
        .map_err(|refusal| ApiError::leaf_refused(&refusal))?;
    let (cert_der, key_der) = (leaf.cert_der, leaf.key_der);
    let cert_fingerprint = crate::ca::cert_fingerprint(&cert_der);
    let now = Utc::now();
    // `SIGNOFF-REPAIR.3.4.3.1.1`: the certificate's OWN expiry, not a second
    // derivation from a second clock read. A verifier enforces `not_after`, so
    // a stored value computed alongside it is a claim about the certificate
    // that nothing bound to the certificate.
    let cert_expires_at = leaf.not_after;
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&cert_fingerprint)
    .bind(&req.node_id)
    .bind(&cert_der)
    .bind(&key_der)
    .bind(now)
    .bind(cert_expires_at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(RotateResponse {
        node_id: req.node_id,
        cert_der: crate::ca::to_hex(&cert_der),
        key_der: crate::ca::to_hex(&key_der),
        cert_fingerprint,
        cert_expires_at,
        extensions: None,
    }))
}

async fn events(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<EventSubmission>,
) -> Result<Json<EventReceipt>, ApiError> {
    check_version(req.channel_version, req.extensions.as_ref())?;
    state
        .verify_fencing(&req.node_id, &req.fencing_token, req.lease_epoch)
        .await?;
    // ONE transaction (`PHASE-0.6.2`): the receipt and — when the payload is a
    // thread work result — the domain application (claim → authorize → validate →
    // apply + reservation settlement) commit together. A duplicate event inserts
    // no receipt and applies no domain effect (one effect, ever); a rejected
    // application still commits the receipt (the node DID emit this event) with
    // the rejection stored as the command's idempotent result.
    let mut tx = crate::db::begin(&state.pool).await?;
    // The tenant authority guard, FIRST — before the lease row, the receipt, the
    // idempotency claim and every domain lock (`SIGNOFF-REPAIR.3.3.4.5`). The
    // tenant is resolved from the inbox row by a plain read that takes no lock,
    // so the guard is genuinely the first lock this transaction holds and no
    // inversion against the lease is possible. Shared, because node results read
    // authority and must run concurrently with one another; a revocation takes
    // the exclusive mode and therefore fences every result that has not already
    // reached this point.
    //
    // Before this, the path took no guard at all, so a node-emitted result and a
    // revocation had no ordering between them to narrow.
    let guarded_tenant =
        result_tenant_in_tx(&mut tx, &req.node_id, &req.payload, req.channel_version).await?;
    if let Some(tenant) = guarded_tenant {
        crate::authority::transaction::acquire_in_tx(
            &mut tx,
            tenant,
            crate::authority::transaction::GuardMode::Shared,
        )
        .await?;
    }
    // The check-vs-commit window (`.2.2`): the admission check above ran
    // OUTSIDE the transaction — a handshake that lands between then and the
    // apply would have rotated the lease under this write. Re-verify INSIDE,
    // locking the lease row, so the rotation is observed, not lost.
    state
        .verify_fencing_in_tx(&mut tx, &req.node_id, &req.fencing_token, req.lease_epoch)
        .await?;
    let accepted = record_event_in_tx(
        &mut *tx,
        &req.node_id,
        &req.event_id,
        &req.operation_id,
        &req.payload,
        Utc::now(),
    )
    .await?;
    let mut refused = None;
    if accepted {
        let applied = match guarded_tenant {
            Some(tenant) => {
                crate::api::apply_node_result_in_tx(
                    &mut tx,
                    &req.node_id,
                    &req.payload,
                    tenant,
                    req.channel_version,
                )
                .await
            }
            None => crate::api::validate_unbound_node_report(&req.payload, req.channel_version),
        };
        if let Err(e) = applied {
            crate::telemetry::metrics().incr("results_rejected");
            crate::log_event!("thread_result_rejected", "node_id" => &req.node_id, "reason" => e.to_string());
            refused = Some(ResultRefusal {
                code: e.code.to_string(),
                message: e.message.clone(),
            });
        }
    }
    // An application refusal is a committed receipt fact. Once a physical
    // command was claimed, its semantic outcome is stored there too; a shape
    // refusal before that claim permits a corrected report. A SQL
    // FAILURE is not — it aborts the transaction, so the COMMIT below would be
    // executed as a ROLLBACK and this handler would answer `accepted: true` for
    // a receipt that does not exist, which the node would never re-emit. Probe
    // the transaction's health first, exactly as the tenant guard's own runner
    // does, so a discarded error cannot become a reported success.
    sqlx::query("SELECT 1").execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(EventReceipt {
        channel_version: req.channel_version,
        accepted,
        refused,
        extensions: None,
    }))
}

/// Mark the node's inbox terminal up to a cursor.
///
/// # One transaction, re-verified inside it (`SIGNOFF-REPAIR.4.2.4`)
///
/// This ran as three separate pool statements: the admission check, the cursor
/// read, and the `UPDATE`. A handshake landing between the first and the third
/// rotated the lease under a write that committed anyway, so a session that had
/// just been fenced could mark the NEW session's delivery acknowledged.
///
/// 🔴 `acknowledged_at` is not merely a record: it is the retention prune's
/// DELETE predicate (`authority/node_admin.rs`). A stale ack makes work the
/// live session is still holding eligible for deletion, and the node's ledger
/// and the server's then disagree permanently — which is exactly what the
/// channel's duplicate-safety contract exists to prevent.
///
/// The fix is `events`' shape, not a second one: re-verify with
/// `verify_fencing_in_tx`, which locks the lease row, and commit the
/// acknowledgement with it. The cursor bound is read in the same transaction so
/// the value checked and the rows marked come from one snapshot.
///
/// ⛔ NO tenant guard, deliberately, and not by omission. `events` takes one
/// because it applies domain effects; an acknowledgement touches only this
/// node's inbox. `.4.1.3.1` decided that `ack` and `events` keep their pure
/// fencing check so a revoked node's session finishes the work it already
/// holds — adding a guard here would order acknowledgements against revocation
/// and cut that tail, reversing a decision this leaf does not own.
async fn ack(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<AckRequest>,
) -> Result<Json<AckResponse>, ApiError> {
    check_version(req.channel_version, req.extensions.as_ref())?;
    state
        .verify_fencing(&req.node_id, &req.fencing_token, req.lease_epoch)
        .await?;
    let mut tx = crate::db::begin(&state.pool).await?;
    // The check-vs-commit window (`.2.2`): the admission check above ran OUTSIDE
    // the transaction. Re-verify INSIDE it, with the lease row locked, so a
    // handshake that rotates the lease is observed rather than written under.
    state
        .verify_fencing_in_tx(&mut tx, &req.node_id, &req.fencing_token, req.lease_epoch)
        .await?;
    let current = state.current_cursor_in_tx(&mut tx, &req.node_id).await?;
    if req.ack_cursor > current {
        return Err(ApiError::cursor_ahead(req.ack_cursor, current));
    }
    let acknowledged = state
        .acknowledge_in_tx(&mut tx, &req.node_id, req.ack_cursor, Utc::now())
        .await?;
    tx.commit().await?;
    Ok(Json(AckResponse {
        channel_version: req.channel_version,
        acknowledged,
        extensions: None,
    }))
}

async fn poll(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<PollRequest>,
) -> Result<Json<PollResponse>, ApiError> {
    check_version(req.channel_version, req.extensions.as_ref())?;
    if req.node_id.is_empty() {
        return Err(ApiError::bad_request("node_id is required".to_string()));
    }
    state
        .verify_fencing(&req.node_id, &req.fencing_token, req.lease_epoch)
        .await?;
    let current = state.current_cursor(&req.node_id).await?;
    if req.after_cursor > current {
        return Err(ApiError::cursor_ahead(req.after_cursor, current));
    }
    let commands = state.replay(&req.node_id, req.after_cursor).await?;
    let (revocation_epochs, server_time) = state.epochs_and_server_time(&req.node_id).await?;
    Ok(Json(PollResponse {
        channel_version: req.channel_version,
        current_cursor: current,
        commands,
        revocation_epochs,
        server_time,
        extensions: None,
    }))
}

/// Renew a LIVE lease: the fencing token must be the latest handshake's, the
/// epoch must still be current, and the lease must not have expired. Renewal
/// returns the new expiry; the token itself rotates only at the handshake. A
/// renewal whose epoch was superseded between the check and the write matches
/// no row — the stale heartbeat loses the race (`.2.2`), it never extends the
/// session that fenced it.
///
/// Every one of those three conditions rides the WRITE, not this pre-check
/// (`.2.2` for the epoch, `.4.1.3` for the credential, `.4.2.3` for the
/// expiry). `verify_fencing` still runs first, because it is what tells a node
/// a fenced token from a lapsed lease before any write is attempted — but it is
/// an admission check, and nothing downstream depends on it having been true a
/// statement later.
async fn heartbeat(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<HeartbeatRequest>,
) -> Result<Json<HeartbeatResponse>, ApiError> {
    check_version(req.channel_version, req.extensions.as_ref())?;
    state
        .verify_fencing(&req.node_id, &req.fencing_token, req.lease_epoch)
        .await?;
    let lease_expires_at = match state
        .renew_lease(&req.node_id, req.lease_epoch, Utc::now())
        .await
    {
        Ok(expiry) => expiry,
        Err(_) => {
            return Err(state
                .classify_renewal_refusal(&req.node_id, req.lease_epoch)
                .await)
        }
    };
    Ok(Json(HeartbeatResponse {
        channel_version: req.channel_version,
        fencing_token: req.fencing_token,
        lease_expires_at,
        extensions: None,
    }))
}

/// One node's observable presence. Presence is a read-only observability fact
/// (no token, no key, no fingerprint — never a credential), derived from the
/// lease clock; an unenrolled node is a 404, not a fabricated `offline`.
/// One node's observable state — **bound to the caller's own tenant**
/// (`SIGNOFF-REPAIR.3.5.5`).
///
/// 🔴 This handler used to take no `HeaderMap`, so it never learned who was
/// calling and never asked whether they may. It then selected from
/// `node_presence` — a view that carries `tenant_id` (migration 0017, from
/// `nodes.tenant_id NOT NULL`) — by `node_id` alone. Anyone who could reach the
/// port read any node's presence, and `200` versus `unknown_node` told them
/// which node ids exist. Meanwhile `GET /v1/admin/nodes/presence` gated the SAME
/// view behind a `tenant_admin` grant, and `rb-server.rs` serves both from one
/// process on one port.
///
/// The tenant is DERIVED from the authenticated caller rather than accepted from
/// the query, which is `SIGNOFF-REPAIR.3.5.2.1`'s shape: a principal belongs to
/// exactly one tenant structurally, so there is no second identifier to bind and
/// no wire change. The only caller in this repository — the web console's
/// `api()` helper — already sends the header on every GET, and no node client
/// calls this route.
///
/// ⛔ A node in ANOTHER tenant answers `unknown_node`, exactly as a node that
/// does not exist does. Distinguishing them would keep the existence oracle that
/// §9.8's `scope_hidden` exists to prevent, and this file already takes that
/// stance for the handshake ("or whose node has no key — the same refusal: no
/// existence leak").
async fn presence(
    State(state): State<Arc<NodeChannelState>>,
    headers: HeaderMap,
    Query(params): Query<PresenceParams>,
) -> Result<Json<PresenceResponse>, ApiError> {
    if params.node_id.is_empty() {
        return Err(ApiError::bad_request("node_id is required".to_string()));
    }
    let principal =
        crate::api::resolve_principal(&headers).map_err(|_| ApiError::unauthenticated())?;
    let Some(tenant) = crate::api::reader_tenant(&state.pool, &principal).await? else {
        // An unenrolled principal reads no presence — the same wording the
        // reference, snapshot and assessment reads use for this case.
        return Err(ApiError::unenrolled());
    };
    match state.presence(&params.node_id, &tenant).await? {
        Some(p) => Ok(Json(p)),
        None => Err(ApiError::unknown_node(&params.node_id)),
    }
}

// ── Node enrollment (PHASE-1.2.1; backlog 11) ───────────────────────────────────

// Leaves: SIGNOFF-REPAIR.4.1.4, .6.1, PHASE-8.6.3, .1.6.1.
/// The `POST /v1/nodes/enroll` body: the channel version, the one-time token an
/// administrator of the tenant issued (`POST /v1/nodes/enroll-tokens`), the
/// node's id, the host claim the token was bound to and the token's nonce. The
/// node proves itself afterwards with the workload certificate this enrolment
/// returns. The provider, model, harness and configuration the node starts with
/// ride the same body and are recorded as its incarnation when the node id is the
/// role id it serves (a plain `nod_…` node serves no role and records none).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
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
    pub cert_expires_at: DateTime<Utc>,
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

/// A token refusal (unknown / used / expired / bound elsewhere / nonce mismatch) —
/// `unauthorized` on the wire; the refusal is ALWAYS audited (a committed row).
fn enrollment_refused(reason: impl Into<String>) -> ApiError {
    ApiError {
        status: StatusCode::UNAUTHORIZED,
        code: "unauthorized",
        message: format!("the enrollment token was refused: {}", reason.into()),
    }
}

/// Write a refusal audit row (the denial-row pattern from the budget engine) and
/// return its record id; the caller commits and turns it into the typed refusal.
async fn insert_refusal_audit(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    token_tenant: Option<&str>,
    node_id: &str,
    token_id: &str,
    reason: &str,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO node_enroll_audit (record_id, tenant_id, node_id, token_id, decision, reason) \
         VALUES ('naux_' || gen_random_uuid()::text, COALESCE($1, ''), $2, $3, 'refused', $4) \
         RETURNING record_id",
    )
    .bind(token_tenant)
    .bind(node_id)
    .bind(token_id)
    .bind(reason)
    .fetch_one(&mut **tx)
    .await
}

/// One stored enrollment token row (the 0008 table, as amended by 0059/0060).
#[derive(sqlx::FromRow)]
struct EnrollmentTokenRow {
    tenant_id: String,
    node_id: String,
    host_claim: String,
    nonce: String,
    expires_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
    /// Set when the grant or boundary that issued this token was revoked
    /// (`SIGNOFF-REPAIR.4.1.2`). The decision was made there, under the tenant's
    /// exclusive guard; redemption only reads the column it wrote.
    voided_at: Option<DateTime<Utc>>,
}

/// The last channel version whose enrolment carried no `channel_version`
/// (`PHASE-8.6.4.5.1`): an enrolment without one is this version, the only one
/// whose vocabulary holds `key_secret`.
const UNVERSIONED_ENROLMENT: u32 = 5;

/// ADR-036's window on enrolment (`PHASE-8.6.4.5.1`): `check_version` on the
/// version an enrolment speaks and its vocabulary. Both served versions require
/// an explicit version and refuse `key_secret`. Unversioned legacy enrolment
/// refers to retired version 5 and gets the ordinary supported-range refusal.
fn check_enrolment_version(req: &NodeEnrollRequest) -> Result<(), ApiError> {
    let version = req.channel_version.unwrap_or(UNVERSIONED_ENROLMENT);
    check_version(version, req.extensions.as_ref())?;
    if req.key_secret.is_some() {
        return Err(ApiError::outside_vocabulary(format!(
            "unknown field `key_secret`: channel version {version} has none, and the node \
             proves itself with the workload certificate its enrolment returns"
        )));
    }
    Ok(())
}

/// Consume a one-time enrollment token: validate it, get-or-create the host, land
/// the node in the 0007/0008 identity tables, removing any legacy dev key,
/// and mark the token used — ONE transaction. A refused attempt commits only its
/// audit row.
async fn enroll(
    State(state): State<Arc<NodeChannelState>>,
    NodeJson(req): NodeJson<NodeEnrollRequest>,
) -> Result<Json<NodeEnrollResponse>, ApiError> {
    check_enrolment_version(&req)?;
    if !is_valid_node_identity(&req.node_id) {
        return Err(ApiError::bad_request(format!(
            "node_id `{}` is not a valid node identity (a `nod_…` node id or the `rol_…` \
             role wire id the dev profile serves)",
            req.node_id
        )));
    }

    let mut tx = crate::db::begin(&state.pool).await?;
    let now = Utc::now();

    // The token row is the serialization point: one token, one use, ever.
    let token: Option<EnrollmentTokenRow> = sqlx::query_as(
        "SELECT tenant_id, node_id, host_claim, nonce, expires_at, used_at, voided_at \
         FROM node_enrollment_tokens WHERE token_id = $1 FOR UPDATE",
    )
    .bind(&req.token_id)
    .fetch_optional(&mut *tx)
    .await?;

    let token_tenant: Option<String> = token.as_ref().map(|t| t.tenant_id.clone());

    // The token validation is one pure decision; the refusal audit row commits
    // with the error (the denial-row pattern — a refusal is an audited event).
    let refusal: Option<&'static str> = match &token {
        None => Some("the token is unknown"),
        Some(t) => {
            if t.used_at.is_some() {
                Some("the token was already used")
            } else if t.voided_at.is_some() {
                // A DISTINCT reason, and the distinction is the operator's:
                // waiting does not help and neither does re-issuing under the
                // same authority. `FOR UPDATE` above is what orders this read
                // against the revocation that wrote the column
                // (`SIGNOFF-REPAIR.4.1.2`).
                Some("the authority that issued this token has been revoked")
            } else if t.expires_at <= now {
                Some("the token has expired")
            } else if t.node_id != req.node_id {
                Some("the token is bound to a different node id")
            } else if t.host_claim != req.host_claim {
                Some("the token is bound to a different host claim")
            } else if t.nonce != req.nonce {
                Some("the nonce does not match the issued token")
            } else {
                None
            }
        }
    };
    if let Some(reason) = refusal {
        let record = insert_refusal_audit(
            &mut tx,
            token_tenant.as_deref(),
            &req.node_id,
            &req.token_id,
            reason,
        )
        .await?;
        tx.commit().await?;
        return Err(enrollment_refused(format!("{reason} (audit {record})")));
    }
    // Safe: `refusal` is `None` only when the token row exists and passed.
    let token = token.expect("refusal none implies the token exists");
    let tenant_id = token.tenant_id;

    // `PARTICIPATION.3.2.1` (DOC-0257): a token issued before its role was
    // RETIRED is redeemed by nothing — a retired role does not come back on a
    // new machine. Audited like every other refusal.
    let serves_retired: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM role_retirements r WHERE r.tenant_id = $2 \
         AND (r.role_id = $1 OR r.role_id IN \
              (SELECT e.role_id FROM role_execution e WHERE e.node_id = $1)))",
    )
    .bind(&req.node_id)
    .bind(&tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    if serves_retired {
        let reason = "the role this node serves is retired";
        let record = insert_refusal_audit(
            &mut tx,
            Some(tenant_id.as_str()),
            &req.node_id,
            &req.token_id,
            reason,
        )
        .await?;
        tx.commit().await?;
        return Err(enrollment_refused(format!("{reason} (audit {record})")));
    }

    // Get-or-create the host row (the 0008 partial unique index keys it).
    sqlx::query(
        "INSERT INTO hosts (host_id, tenant_id, name) \
         VALUES ('hst_' || gen_random_uuid()::text, $1, $2) \
         ON CONFLICT (tenant_id, name) WHERE name IS NOT NULL DO NOTHING",
    )
    .bind(&tenant_id)
    .bind(&req.host_claim)
    .execute(&mut *tx)
    .await?;
    let host_id: String =
        sqlx::query_scalar("SELECT host_id FROM hosts WHERE tenant_id = $1 AND name = $2")
            .bind(&tenant_id)
            .bind(&req.host_claim)
            .fetch_one(&mut *tx)
            .await?;

    // The node + its dev key + the token consumption + the audit row: all or none.
    // A REPLACEMENT enroll (`.7.2` — the node-lost ritual) rides the same path:
    // the node row exists but every certificate is revoked (the operator declared
    // the loss), so the enrollment proceeds as the replacement — a fresh cert +
    // key + incarnation land below, the old certs stay revoked (fenced). The
    // state check runs BEFORE any insert (a unique-violation probe would abort
    // the transaction).
    // `SIGNOFF-REPAIR.3.5.1`: read the node's OWNER, not "does it exist in MY
    // tenant". `nodes.node_id` is a GLOBAL primary key, so a node identity
    // belongs to at most one tenant ever — and the tenant-scoped `EXISTS` this
    // replaces reported false for a node owned by someone else, sending the
    // insert below into that primary key. The comment above is right that a
    // unique violation aborts the transaction; the check simply asked the wrong
    // question, and the answer was `500 dependency_unavailable`.
    let (active_certs, total_certs, owner): (i64, i64, Option<String>) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL), \
                (SELECT count(*) FROM node_certificates WHERE node_id = $1), \
                (SELECT tenant_id FROM nodes WHERE node_id = $1)",
    )
    .bind(&req.node_id)
    .fetch_one(&mut *tx)
    .await?;

    // ⛔ A node owned by ANOTHER tenant is refused before anything else, and in
    // particular before the replacement branch. That branch swaps `node_keys`
    // and issues a fresh workload certificate for the node id WITHOUT a tenant
    // check, so widening the existence test without this arm would have handed
    // a foreign tenant the node's key the moment its owner revoked its
    // certificates — a takeover, strictly worse than the 500 being repaired.
    //
    // The refusal reuses the same-tenant duplicate's wording deliberately: the
    // caller supplied the node id, and learns exactly what they would have
    // learned about a node of their own. Nothing names the owner.
    if let Some(other) = owner.as_deref() {
        if other != tenant_id {
            let record = insert_refusal_audit(
                &mut tx,
                token_tenant.as_deref(),
                &req.node_id,
                &req.token_id,
                "the node is already enrolled",
            )
            .await?;
            tx.commit().await?;
            return Err(enrollment_refused(format!(
                "the node is already enrolled (audit {record})"
            )));
        }
    }

    let replacement = if owner.is_some() {
        // The node row already exists: a replacement enroll requires the
        // operator's revocation first (every certificate revoked) — otherwise it
        // is a duplicate enrollment and refuses (the audit row commits with the
        // error).
        if active_certs == 0 && total_certs > 0 {
            true
        } else {
            let record = insert_refusal_audit(
                &mut tx,
                token_tenant.as_deref(),
                &req.node_id,
                &req.token_id,
                "the node is already enrolled",
            )
            .await?;
            tx.commit().await?;
            return Err(enrollment_refused(format!(
                "the node is already enrolled (audit {record})"
            )));
        }
    } else {
        sqlx::query("INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ($1, $2, $3)")
            .bind(&req.node_id)
            .bind(&host_id)
            .bind(&tenant_id)
            .execute(&mut *tx)
            .await?;
        false
    };

    // `SIGNOFF-REPAIR.4.1.5`: a replacement MOVES the node to its new host.
    //
    // 🔴 The row kept the old `host_id` while the response echoed the new one,
    // and `rotate` reads the certificate's host from THIS row
    // (`SELECT h.name FROM nodes n JOIN hosts h ON n.host_id = h.host_id`). So
    // the enrollment certificate named the machine the node actually runs on and
    // the FIRST automatic rotation — which happens within half a leaf lifetime —
    // silently reverted the SAN to the machine it was replaced from. Measured:
    // `nodes.host_id after the replacement names: host-a`.
    //
    // The `hosts` row for the new claim already exists at this point: the
    // get-or-create above ran for `req.host_claim` and `host_id` holds its id.
    if replacement {
        sqlx::query("UPDATE nodes SET host_id = $2 WHERE node_id = $1")
            .bind(&req.node_id)
            .bind(&host_id)
            .execute(&mut *tx)
            .await?;
    }

    // `SIGNOFF-REPAIR.4.1.5`: a replacement ENDS the replaced machine's session.
    //
    // 🔴 Leaving the lease alone was not merely untidy, it partially undid
    // `.4.1.3`. That leaf stopped a revoked node renewing by requiring a usable
    // certificate in `renew_lease`'s WHERE — and a replacement issues a fresh
    // certificate for the SAME node id, so the predicate becomes true again and
    // the REPLACED process, still holding its old token and epoch, resumes
    // renewing a lease it should never have had back. Measured: its heartbeat
    // answered `200` after the replacement.
    //
    // The epoch is BUMPED rather than the row deleted. `.2.2`'s fencing
    // vocabulary is the epoch, so moving it is how this codebase says "that
    // session is over"; and deleting would let `issue_lease`'s INSERT path reset
    // the epoch to 1, breaking the per-node monotonicity `.4.2.3` relies on when
    // it argues that `(node_id, lease_epoch)` determines the fencing token. The
    // expiry is set too, so presence reads `offline` immediately rather than
    // waiting out the remaining TTL.
    //
    // The instant is the DATABASE's, and `clock_timestamp()` rather than `now()`
    // (`SIGNOFF-REPAIR.4.2.3.1`): this runs inside the enrolment transaction, so
    // `now()` would be that transaction's START and would record the session as
    // having ended before the work that ended it. ⛔ The third writer of this
    // column, and `.4.2.3`'s census — which found two — predates it: `.4.1.5`
    // (REPAIR-0167) added this statement afterwards.
    //
    // ⚠️ Unlike the other two writers this site takes no clock ARGUMENT — it
    // sampled `Utc::now()` inside the handler — so there is no seam through
    // which a fixture on one host could separate the two clocks, and this change
    // is correct by the rule rather than by measurement. What it used to cost is
    // stated rather than covered: with the process clock ahead by `S`, presence
    // reported a replaced node `online` for `S` after its replacement. The epoch
    // bump is what FENCES the old session either way.
    if replacement {
        sqlx::query(
            "UPDATE node_leases \
             SET lease_epoch = lease_epoch + 1, lease_expires_at = clock_timestamp() \
             WHERE node_id = $1",
        )
        .bind(&req.node_id)
        .execute(&mut *tx)
        .await?;
    }

    // Both served versions use workload certificates. A replacement removes
    // any dev secret left by a version-5 machine; no new secret is stored.
    sqlx::query("DELETE FROM node_keys WHERE node_id = $1")
        .bind(&req.node_id)
        .execute(&mut *tx)
        .await?;

    // The workload certificate (`.1.2.1`, ADR-007): issue the short-lived leaf,
    // persist it, and return it (with the dev-escrowed key) to the node.
    // `SIGNOFF-REPAIR.4.1.6`: a typed refusal, not an unwind. The transaction
    // rolls back with the `?`, exactly as the panic's unwind did — what changes
    // is that the caller receives an answer, and the token is not left
    // outstanding-and-unredeemable for the rest of its lifetime.
    let leaf = crate::ca::issue_node_leaf(&state.cas.issuer(), &req.node_id, &req.host_claim)
        .map_err(|refusal| ApiError::leaf_refused(&refusal))?;
    let (cert_der, key_der) = (leaf.cert_der, leaf.key_der);
    let cert_fingerprint = crate::ca::cert_fingerprint(&cert_der);
    // `SIGNOFF-REPAIR.3.4.3.1.1`: the certificate's own expiry. This site's `now`
    // is sampled before the enrollment transaction's database work, so the old
    // `now + LEAF_TTL_SECS` under-reported the certificate's real validity by
    // however long that work took.
    let cert_expires_at = leaf.not_after;
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(&cert_fingerprint)
    .bind(&req.node_id)
    .bind(&cert_der)
    .bind(&key_der)
    .bind(now)
    .bind(cert_expires_at)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE node_enrollment_tokens SET used_at = $2 WHERE token_id = $1")
        .bind(&req.token_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;

    let decision = if replacement { "replaced" } else { "enrolled" };
    sqlx::query(
        "INSERT INTO node_enroll_audit (record_id, tenant_id, node_id, token_id, decision, reason) \
         VALUES ('naux_' || gen_random_uuid()::text, $1, $2, $3, $4, NULL)",
    )
    .bind(&tenant_id)
    .bind(&req.node_id)
    .bind(&req.token_id)
    .bind(decision)
    .execute(&mut *tx)
    .await?;

    // The incarnation writer (`.1.6.1`; deferral #4's first half): when the node
    // id is the agent ROLE wire id it serves (the dev wiring — the work path),
    // record the §8.1 facts the node declared. A plain `nod_…` node serves no
    // role, so it records no incarnation (the hierarchy's role_id is NOT NULL).
    // ⛔ CORRECTION (`SIGNOFF-REPAIR.4.1.5`): "re-enrollment cannot duplicate —
    // the `nodes` primary key refuses a second enroll for the id" is FALSE, and
    // it is the sentence that hid this. A REPLACEMENT is precisely a second
    // enroll for an existing id; the primary key never sees it, because the
    // replacement branch updates rather than inserts. Measured: a replaced role
    // held `2 open of 2` incarnations, each reading as current.
    //
    // So a replacement CLOSES the previous incarnation first. §8.1 history is
    // kept, never overwritten — two rows remain, and exactly one is open.
    //
    // ⚠️ The consequence was narrower than "the wrong incarnation is selected",
    // and that was measured too: both selectors (`api.rs:4300`, `api.rs:6266`)
    // order by `valid_from DESC LIMIT 1`, so each already picked the newest. The
    // defect is in the LEDGER — an incarnation that never ends cannot be
    // attributed against, which is what §8.1 exists for, and the operator
    // listing at `api.rs:5479` showed a node with two live identities.
    let incarnation_id: Option<String> = if req
        .node_id
        .parse::<reasonbraid_core::AgentRoleId>()
        .is_ok()
    {
        let id = reasonbraid_core::AgentIncarnationId::new().to_string();
        if replacement {
            sqlx::query(
                "UPDATE incarnations SET valid_to = $2 WHERE role_id = $1 AND valid_to IS NULL",
            )
            .bind(&req.node_id)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        // `role_id` is the node id by the dev rule; `node_id` records WHICH
        // node instance this incarnation ran on as a fact of its own
        // (`SIGNOFF-REPAIR.11.4.7.2.1.5.1`, §8.1) — the same value today, and
        // the column that lets a directory later say otherwise.
        sqlx::query(
                "INSERT INTO incarnations \
                 (incarnation_id, role_id, tenant_id, provider, model, harness, config, valid_from, \
                  node_id) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $2)",
            )
            .bind(&id)
            .bind(&req.node_id)
            .bind(&tenant_id)
            .bind(&req.provider)
            .bind(&req.model)
            .bind(&req.harness)
            .bind(&req.config)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        Some(id)
    } else {
        None
    };

    tx.commit().await?;
    Ok(Json(NodeEnrollResponse {
        node_id: req.node_id,
        host_id,
        cert_der: crate::ca::to_hex(&cert_der),
        key_der: crate::ca::to_hex(&key_der),
        cert_fingerprint,
        cert_expires_at,
        incarnation_id,
        extensions: None,
    }))
}

/// `SIGNOFF-REPAIR.11.4.7.2.1.1` — the fuzz baseline: a node's proof carries its
/// certificate and signature as hex, decoded before anything checks them.
/// `SIGNOFF-REPAIR.11.78`: the node-channel page's examples are messages the
/// channel accepts. Its handshake example said version 4 and had no `nonce`, and
/// its result receipt said version 1; the server takes exactly
/// [`CHANNEL_VERSION`], so a node written from the page was refused, and G8 asks
/// for exactly that reader. Every JSON example on the page that carries a
/// `channel_version` must name the current one and parse as one of the channel's
/// versioned messages, whose types refuse unknown fields and require every field
/// they declare.
#[cfg(test)]
mod book_examples {
    use super::*;

    /// Whether `example` parses as a versioned channel message. `PollResponse` and
    /// `HeartbeatResponse` are only ever written, so they derive no `Deserialize`
    /// and are not tried: an example of either fails here by name, and adding one
    /// to the page means adding the derive.
    fn is_a_channel_message(example: &str) -> bool {
        fn parses<T: serde::de::DeserializeOwned>(example: &str) -> bool {
            serde_json::from_str::<T>(example).is_ok()
        }
        parses::<HandshakeRequest>(example)
            || parses::<NodeEnrollRequest>(example)
            || parses::<RotateRequest>(example)
            || parses::<HandshakeResponse>(example)
            || parses::<EventSubmission>(example)
            || parses::<EventReceipt>(example)
            || parses::<AckRequest>(example)
            || parses::<AckResponse>(example)
            || parses::<PollRequest>(example)
            || parses::<HeartbeatRequest>(example)
    }

    #[test]
    fn every_versioned_example_on_the_page_is_a_current_message() {
        let page = include_str!("../../../docs/book/src/node-channel.md");
        let examples: Vec<&str> = page
            .split("```json")
            .skip(1)
            .filter_map(|rest| rest.split_once("```").map(|(block, _)| block))
            .filter(|block| block.contains("\"channel_version\""))
            .collect();
        assert!(
            examples.len() >= 2,
            "the page's handshake and receipt examples are found, got {}",
            examples.len()
        );
        for example in examples {
            let value: Value = serde_json::from_str(example)
                .unwrap_or_else(|error| panic!("an example is not JSON ({error}): {example}"));
            assert_eq!(
                value["channel_version"],
                json!(CHANNEL_VERSION),
                "an example names a version the server refuses: {example}"
            );
            assert!(
                is_a_channel_message(example),
                "an example is no message the channel accepts: {example}"
            );
        }
    }
}

/// `PHASE-8.6.3.1` (ADR-036): the node channel's published schemas. Every
/// top-level channel message has a JSON Schema beside this crate, in
/// `crates/reasonbraid-server/schema/node-channel/`, generated from its wire type
/// and held to it here, so an implementation written without this repository's
/// Rust types builds against the messages the server actually reads and writes.
/// After changing a message, regenerate them with `cargo test -p
/// reasonbraid-server --lib write_node_channel_schemas -- --ignored`; under
/// ADR-036 a changed core field is also a new `CHANNEL_VERSION`.
#[cfg(test)]
mod published_schemas {
    use super::*;
    use schemars::{schema_for, Schema};

    /// Each published message: its file name, the published text, and the schema
    /// its wire type generates now.
    fn messages() -> Vec<(&'static str, &'static str, Schema)> {
        vec![
            (
                "enroll-request",
                include_str!("../schema/node-channel/enroll-request.schema.json"),
                schema_for!(NodeEnrollRequest),
            ),
            (
                "enroll-response",
                include_str!("../schema/node-channel/enroll-response.schema.json"),
                schema_for!(NodeEnrollResponse),
            ),
            (
                "handshake-request",
                include_str!("../schema/node-channel/handshake-request.schema.json"),
                schema_for!(HandshakeRequest),
            ),
            (
                "handshake-response",
                include_str!("../schema/node-channel/handshake-response.schema.json"),
                schema_for!(HandshakeResponse),
            ),
            (
                "rotate-request",
                include_str!("../schema/node-channel/rotate-request.schema.json"),
                schema_for!(RotateRequest),
            ),
            (
                "rotate-response",
                include_str!("../schema/node-channel/rotate-response.schema.json"),
                schema_for!(RotateResponse),
            ),
            (
                "events-request",
                include_str!("../schema/node-channel/events-request.schema.json"),
                schema_for!(EventSubmission),
            ),
            (
                "events-receipt",
                include_str!("../schema/node-channel/events-receipt.schema.json"),
                schema_for!(EventReceipt),
            ),
            (
                "ack-request",
                include_str!("../schema/node-channel/ack-request.schema.json"),
                schema_for!(AckRequest),
            ),
            (
                "ack-response",
                include_str!("../schema/node-channel/ack-response.schema.json"),
                schema_for!(AckResponse),
            ),
            (
                "poll-request",
                include_str!("../schema/node-channel/poll-request.schema.json"),
                schema_for!(PollRequest),
            ),
            (
                "poll-response",
                include_str!("../schema/node-channel/poll-response.schema.json"),
                schema_for!(PollResponse),
            ),
            (
                "heartbeat-request",
                include_str!("../schema/node-channel/heartbeat-request.schema.json"),
                schema_for!(HeartbeatRequest),
            ),
            (
                "heartbeat-response",
                include_str!("../schema/node-channel/heartbeat-response.schema.json"),
                schema_for!(HeartbeatResponse),
            ),
        ]
    }

    /// The two payloads that ride inside the channel's messages (`PHASE-8.6.5.2`):
    /// the work item a polled command carries, and the report a node submits as
    /// an event's payload. The envelopes still type `payload` as any JSON, since
    /// a command or an event may carry something else; these say what the work
    /// payloads are. They were published without a channel version change, so
    /// version 5 has no frozen copy. Previous publications stay frozen;
    /// current8 adds independently measured calls to the strict7 vocabulary.
    fn payloads() -> Vec<(&'static str, &'static str, Schema)> {
        vec![
            (
                "work-item",
                include_str!("../schema/node-channel/work-item.schema.json"),
                schema_for!(reasonbraid_core::WorkItem),
            ),
            (
                "work-report",
                include_str!("../schema/node-channel/work-report.schema.json"),
                schema_for!(reasonbraid_core::WorkReportV8),
            ),
        ]
    }

    /// Version 5's published schemas, frozen as they were published
    /// (`PHASE-8.6.4.4`): nothing generates a previous version any more, so these
    /// files are exactly what a version-5 implementation was built against.
    fn frozen_version_5() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "enroll-request",
                include_str!("../schema/node-channel/5/enroll-request.schema.json"),
            ),
            (
                "enroll-response",
                include_str!("../schema/node-channel/5/enroll-response.schema.json"),
            ),
            (
                "handshake-request",
                include_str!("../schema/node-channel/5/handshake-request.schema.json"),
            ),
            (
                "handshake-response",
                include_str!("../schema/node-channel/5/handshake-response.schema.json"),
            ),
            (
                "rotate-request",
                include_str!("../schema/node-channel/5/rotate-request.schema.json"),
            ),
            (
                "rotate-response",
                include_str!("../schema/node-channel/5/rotate-response.schema.json"),
            ),
            (
                "events-request",
                include_str!("../schema/node-channel/5/events-request.schema.json"),
            ),
            (
                "events-receipt",
                include_str!("../schema/node-channel/5/events-receipt.schema.json"),
            ),
            (
                "ack-request",
                include_str!("../schema/node-channel/5/ack-request.schema.json"),
            ),
            (
                "ack-response",
                include_str!("../schema/node-channel/5/ack-response.schema.json"),
            ),
            (
                "poll-request",
                include_str!("../schema/node-channel/5/poll-request.schema.json"),
            ),
            (
                "poll-response",
                include_str!("../schema/node-channel/5/poll-response.schema.json"),
            ),
            (
                "heartbeat-request",
                include_str!("../schema/node-channel/5/heartbeat-request.schema.json"),
            ),
            (
                "heartbeat-response",
                include_str!("../schema/node-channel/5/heartbeat-response.schema.json"),
            ),
        ]
    }

    fn frozen_version_6() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "enroll-request",
                include_str!("../schema/node-channel/6/enroll-request.schema.json"),
            ),
            (
                "enroll-response",
                include_str!("../schema/node-channel/6/enroll-response.schema.json"),
            ),
            (
                "handshake-request",
                include_str!("../schema/node-channel/6/handshake-request.schema.json"),
            ),
            (
                "handshake-response",
                include_str!("../schema/node-channel/6/handshake-response.schema.json"),
            ),
            (
                "rotate-request",
                include_str!("../schema/node-channel/6/rotate-request.schema.json"),
            ),
            (
                "rotate-response",
                include_str!("../schema/node-channel/6/rotate-response.schema.json"),
            ),
            (
                "events-request",
                include_str!("../schema/node-channel/6/events-request.schema.json"),
            ),
            (
                "events-receipt",
                include_str!("../schema/node-channel/6/events-receipt.schema.json"),
            ),
            (
                "ack-request",
                include_str!("../schema/node-channel/6/ack-request.schema.json"),
            ),
            (
                "ack-response",
                include_str!("../schema/node-channel/6/ack-response.schema.json"),
            ),
            (
                "poll-request",
                include_str!("../schema/node-channel/6/poll-request.schema.json"),
            ),
            (
                "poll-response",
                include_str!("../schema/node-channel/6/poll-response.schema.json"),
            ),
            (
                "heartbeat-request",
                include_str!("../schema/node-channel/6/heartbeat-request.schema.json"),
            ),
            (
                "heartbeat-response",
                include_str!("../schema/node-channel/6/heartbeat-response.schema.json"),
            ),
        ]
    }

    /// Version7's exact published envelope shapes, retained for the window.
    fn frozen_version_7() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "enroll-request",
                include_str!("../schema/node-channel/7/enroll-request.schema.json"),
            ),
            (
                "enroll-response",
                include_str!("../schema/node-channel/7/enroll-response.schema.json"),
            ),
            (
                "handshake-request",
                include_str!("../schema/node-channel/7/handshake-request.schema.json"),
            ),
            (
                "handshake-response",
                include_str!("../schema/node-channel/7/handshake-response.schema.json"),
            ),
            (
                "rotate-request",
                include_str!("../schema/node-channel/7/rotate-request.schema.json"),
            ),
            (
                "rotate-response",
                include_str!("../schema/node-channel/7/rotate-response.schema.json"),
            ),
            (
                "events-request",
                include_str!("../schema/node-channel/7/events-request.schema.json"),
            ),
            (
                "events-receipt",
                include_str!("../schema/node-channel/7/events-receipt.schema.json"),
            ),
            (
                "ack-request",
                include_str!("../schema/node-channel/7/ack-request.schema.json"),
            ),
            (
                "ack-response",
                include_str!("../schema/node-channel/7/ack-response.schema.json"),
            ),
            (
                "poll-request",
                include_str!("../schema/node-channel/7/poll-request.schema.json"),
            ),
            (
                "poll-response",
                include_str!("../schema/node-channel/7/poll-response.schema.json"),
            ),
            (
                "heartbeat-request",
                include_str!("../schema/node-channel/7/heartbeat-request.schema.json"),
            ),
            (
                "heartbeat-response",
                include_str!("../schema/node-channel/7/heartbeat-response.schema.json"),
            ),
        ]
    }

    /// What version 6 changed in one message (ADR-036): the fields it added, the
    /// fields version 5 had that it dropped, and whether the message's own
    /// description was rewritten to match.
    struct Changes {
        added: &'static [&'static str],
        dropped: &'static [&'static str],
        description_rewritten: bool,
    }

    fn version_6_changes(name: &str) -> Changes {
        match name {
            // The secret is gone, so the body's description no longer offers one.
            "enroll-request" => Changes {
                added: &["channel_version", "extensions"],
                dropped: &["key_secret"],
                description_rewritten: true,
            },
            "handshake-response" => Changes {
                added: &["extensions", "serves"],
                dropped: &[],
                description_rewritten: false,
            },
            _ => Changes {
                added: &["extensions"],
                dropped: &[],
                description_rewritten: false,
            },
        }
    }

    /// Remove `fields` from a schema's properties and its required list.
    fn without(schema: &mut Value, fields: &[&str]) {
        let object = schema.as_object_mut().unwrap();
        let properties = object["properties"].as_object_mut().unwrap();
        for field in fields {
            properties.remove(*field);
        }
        if let Some(required) = object.get_mut("required").and_then(Value::as_array_mut) {
            required.retain(|name| !fields.contains(&name.as_str().unwrap()));
        }
    }

    /// `PHASE-8.6.4.4`, `.6.4.5.1` (ADR-036): each message's version-6 schema is
    /// its frozen version-5 schema changed by exactly what version 6 changed —
    /// the `extensions` slot everywhere, `serves` on the handshake's answer, and
    /// on the enrolment request `channel_version` gained and `key_secret`
    /// dropped. So the bump changed nothing else, and a version-5 node is served
    /// the vocabulary it was built against.
    #[test]
    fn version_6_is_version_5_with_exactly_adr_036s_changes() {
        let frozen = frozen_version_5();
        let current = frozen_version_6();
        assert_eq!(
            frozen.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            current.iter().map(|(name, ..)| *name).collect::<Vec<_>>(),
            "every published message has its frozen version-5 copy"
        );
        for ((name, frozen), (_, generated)) in frozen.into_iter().zip(current) {
            let Changes {
                added,
                dropped,
                description_rewritten,
            } = version_6_changes(name);
            let mut version_6: Value = serde_json::from_str(generated).unwrap();
            let mut version_5: Value = serde_json::from_str(frozen)
                .unwrap_or_else(|error| panic!("`5/{name}.schema.json` is not JSON: {error}"));
            for field in added {
                assert!(
                    version_6["properties"].get(field).is_some()
                        && version_5["properties"].get(field).is_none(),
                    "`{name}`: version 6 is said to add `{field}`"
                );
            }
            for field in dropped {
                assert!(
                    version_5["properties"].get(field).is_some()
                        && version_6["properties"].get(field).is_none(),
                    "`{name}`: version 6 is said to drop `{field}`"
                );
            }
            without(&mut version_6, added);
            without(&mut version_5, dropped);
            if description_rewritten {
                assert_ne!(
                    version_6["description"], version_5["description"],
                    "`{name}`: its description is said to be rewritten"
                );
                version_6.as_object_mut().unwrap().remove("description");
                version_5.as_object_mut().unwrap().remove("description");
            }
            let schema = version_6.as_object_mut().unwrap();
            if let Some(definitions) = schema.get_mut("$defs").and_then(Value::as_object_mut) {
                definitions.remove("Extensions");
                definitions.remove("ChannelVersionRange");
                if definitions.is_empty() {
                    schema.remove("$defs");
                }
            }
            assert_eq!(
                version_6, version_5,
                "`{name}`: version 6 changed more than ADR-036's changes"
            );
        }
    }

    #[test]
    fn version_7_preserves_version_6_envelopes_and_frozen_payloads() {
        for ((name, generated), (_, frozen)) in
            frozen_version_7().into_iter().zip(frozen_version_6())
        {
            let mut current: Value = serde_json::from_str(generated).unwrap();
            let mut previous: Value = serde_json::from_str(frozen).unwrap();
            if name == "enroll-request" {
                current["properties"]["channel_version"]
                    .as_object_mut()
                    .unwrap()
                    .remove("description");
                previous["properties"]["channel_version"]
                    .as_object_mut()
                    .unwrap()
                    .remove("description");
            }
            assert_eq!(current, previous, "{name}: envelope fields stay compatible");
        }
        let frozen_work: Value = serde_json::from_str(include_str!(
            "../schema/node-channel/6/work-report.schema.json"
        ))
        .unwrap();
        assert_eq!(
            frozen_work,
            serde_json::to_value(schema_for!(reasonbraid_core::WorkReport)).unwrap()
        );
        let mut frozen_item: Value = serde_json::from_str(include_str!(
            "../schema/node-channel/6/work-item.schema.json"
        ))
        .unwrap();
        let current_item = serde_json::to_value(schema_for!(reasonbraid_core::WorkItem)).unwrap();
        // Correct the old false "always false" explanation, not the vocabulary.
        assert_ne!(
            frozen_item["properties"]["allow_possible_duplicate"]["description"],
            current_item["properties"]["allow_possible_duplicate"]["description"]
        );
        frozen_item["properties"]["allow_possible_duplicate"]["description"] =
            current_item["properties"]["allow_possible_duplicate"]["description"].clone();
        assert_eq!(frozen_item, current_item);
    }

    #[test]
    fn version_8_preserves_version_7_envelopes_and_frozen_payloads() {
        for ((name, _, generated), (_, frozen)) in messages().into_iter().zip(frozen_version_7()) {
            assert_eq!(
                serde_json::to_value(generated).unwrap(),
                serde_json::from_str::<Value>(frozen).unwrap(),
                "{name}: envelope vocabulary unchanged"
            );
        }
        assert_eq!(
            serde_json::from_str::<Value>(include_str!(
                "../schema/node-channel/7/work-report.schema.json"
            ))
            .unwrap(),
            serde_json::to_value(schema_for!(reasonbraid_core::WorkReportV7)).unwrap()
        );
        assert_eq!(
            serde_json::from_str::<Value>(include_str!(
                "../schema/node-channel/7/work-item.schema.json"
            ))
            .unwrap(),
            serde_json::to_value(schema_for!(reasonbraid_core::WorkItem)).unwrap()
        );
    }

    #[test]
    fn the_published_schemas_are_the_wire_types() {
        for (name, published, generated) in messages().into_iter().chain(payloads()) {
            let published: Value = serde_json::from_str(published)
                .unwrap_or_else(|error| panic!("`{name}.schema.json` is not JSON: {error}"));
            assert_eq!(
                serde_json::to_value(&generated).unwrap(),
                published,
                "the published schema `{name}` is not its wire type's; regenerate it, \
                 and bump CHANNEL_VERSION if a core field changed (ADR-036)"
            );
        }
    }

    /// `PHASE-8.6.3.6`: the descriptions speak to someone without this
    /// repository: no task leaf, backlog number or Rust item (`crate::published`).
    #[test]
    fn the_published_descriptions_speak_to_an_outside_reader() {
        let mut internal = Vec::new();
        for (name, published, _) in messages().into_iter().chain(payloads()) {
            let published: Value =
                serde_json::from_str(published).expect("a published schema is JSON");
            internal.extend(
                crate::published::internal_references(&published)
                    .into_iter()
                    .map(|description| format!("{name}: {description}")),
            );
        }
        assert!(
            internal.is_empty(),
            "{} description(s) cite the codebase:\n{}",
            internal.len(),
            internal.join("\n---\n")
        );
    }

    #[test]
    #[ignore = "writes the published schemas; run after changing a channel message"]
    fn write_node_channel_schemas() {
        let directory = reasonbraid_core::repository_root()
            .expect("run the schema writer within the repository")
            .join("crates/reasonbraid-server/schema/node-channel");
        std::fs::create_dir_all(&directory).unwrap();
        for (name, _, generated) in messages().into_iter().chain(payloads()) {
            let text = serde_json::to_string_pretty(&generated).unwrap() + "\n";
            std::fs::write(directory.join(format!("{name}.schema.json")), text).unwrap();
        }
    }
}

/// `PHASE-8.6.5.2`: the node-channel page shows a work item, a result and a dead
/// letter, and each is what the published types read. A planted unknown field is
/// refused, so the examples are checked by a type that can say no.
#[cfg(test)]
mod book_work_examples {
    use reasonbraid_core::{WorkItem, WorkKind, WorkReportV8};

    const PAGE: &str = include_str!("../../../docs/book/src/node-channel.md");

    /// The first JSON block after `<!-- {marker} -->` on the page.
    fn block(marker: &str) -> &'static str {
        let after = PAGE
            .split_once(&format!("<!-- {marker} -->"))
            .unwrap_or_else(|| panic!("the page has no `{marker}` example"))
            .1;
        let after = after.split_once("```json\n").expect("a JSON block").1;
        after.split_once("```").expect("the block ends").0
    }

    #[test]
    fn the_work_payload_examples_are_what_the_types_read() {
        let item: WorkItem =
            serde_json::from_str(block("work-item-example")).expect("the work item example");
        assert_eq!(item.kind, WorkKind::Contribute);
        assert!(
            item.reservation.is_some(),
            "the example carries a reservation"
        );
        let result: WorkReportV8 =
            serde_json::from_str(block("work-result-example")).expect("the result example");
        assert!(matches!(result, WorkReportV8::WorkResult(ref r) if r.usage.is_some()));
        let dead: WorkReportV8 = serde_json::from_str(block("work-dead-lettered-example"))
            .expect("the dead-letter example");
        assert!(matches!(
            dead,
            WorkReportV8::WorkDeadLettered(ref d) if d.reason == reasonbraid_core::RETRY_REQUIRES_AUTHORIZATION
        ));
        let planted =
            block("work-item-example").replacen("\"subject\"", "\"colour\": 1, \"subject\"", 1);
        assert!(
            serde_json::from_str::<WorkItem>(&planted).is_err(),
            "the control: an unknown field is refused"
        );
    }
}

/// `PHASE-8.6.3.4`: the published protocol page specifies the certificate proof
/// to the byte, so a node written without this repository's code can sign what
/// the server verifies. The page shows a handshake and a rotation with the exact
/// bytes signed for each; this reads both requests from the page, builds the
/// coverage the way [`NodeChannelState::verify_cert_proof`] and the rotate check
/// do, and requires the bytes the page shows.
#[cfg(test)]
mod published_proof {
    use super::*;

    const PAGE: &str = include_str!("../../../docs/book/src/protocol.md");

    /// The first fenced block after `<!-- {marker} -->` on the page.
    fn block(marker: &str) -> &'static str {
        let after = PAGE
            .split_once(&format!("<!-- {marker} -->"))
            .unwrap_or_else(|| panic!("the page has no `{marker}` example"))
            .1;
        let fenced = after.split_once("```").expect("a fenced block follows").1;
        let body = fenced
            .split_once('\n')
            .expect("the fence names its language")
            .1;
        body.split_once("```").expect("the block closes").0
    }

    #[test]
    fn the_page_states_the_bytes_a_handshake_proof_signs() {
        let request: HandshakeRequest = serde_json::from_str(block("proof-example-handshake"))
            .expect("the page's handshake is a handshake request");
        let coverage = ProofCoverage {
            channel_version: request.channel_version,
            node_id: &request.node_id,
            last_acked_cursor: request.last_acked_cursor,
            pending_operations: &request.pending_operations,
            ambiguous_attempts: &request.ambiguous_attempts,
            nonce: &request.nonce,
        };
        assert_eq!(
            serde_json::to_string(&coverage).unwrap(),
            block("proof-example-handshake-coverage").trim_end(),
            "the page's handshake signed bytes are not what the server verifies"
        );
        assert_eq!(request.channel_version, CHANNEL_VERSION);
    }

    #[test]
    fn the_page_states_the_bytes_a_rotation_proof_signs() {
        let request: RotateRequest = serde_json::from_str(block("proof-example-rotate"))
            .expect("the page's rotation is a rotate request");
        let coverage = RotateCoverage {
            channel_version: request.channel_version,
            node_id: &request.node_id,
            cert_der: &request.cert_der,
            nonce: &request.nonce,
        };
        assert_eq!(
            serde_json::to_string(&coverage).unwrap(),
            block("proof-example-rotate-coverage").trim_end(),
            "the page's rotation signed bytes are not what the server verifies"
        );
        assert_eq!(request.channel_version, CHANNEL_VERSION);
    }
}

/// `PHASE-8.6.4.4` (ADR-036 §4): the window every channel handler applies first.
#[cfg(test)]
mod version_window {
    use super::*;

    fn slot(value: Value) -> Extensions {
        serde_json::from_value(value).expect("a JSON object is a slot")
    }

    #[test]
    fn both_versions_are_served_and_the_slot_is_the_current_ones() {
        assert!(check_version(CHANNEL_VERSION, None).is_ok());
        assert!(check_version(PREVIOUS_CHANNEL_VERSION, None).is_ok());
        assert!(check_version(CHANNEL_VERSION, Some(&slot(json!({ "acme.trace": "t" })))).is_ok());
        assert_eq!(
            PREVIOUS_CHANNEL_VERSION + 1,
            CHANNEL_VERSION,
            "one version back"
        );
    }

    #[test]
    fn both_served_versions_keep_their_extension_slot_and_validate_it() {
        for version in [PREVIOUS_CHANNEL_VERSION, CHANNEL_VERSION] {
            assert!(check_version(version, Some(&slot(json!({"acme.trace":"t"})))).is_ok());
            let refused =
                check_version(version, Some(&slot(json!({"Trace":1})))).expect_err("malformed key");
            assert_eq!(
                (refused.status, refused.code),
                (StatusCode::BAD_REQUEST, "invalid_extensions")
            );
            assert!(refused.message.contains("`Trace`"));
        }
    }

    /// An enrolment body with `fields` over the four every version carries.
    fn enrolment(fields: Value) -> Result<NodeEnrollRequest, serde_json::Error> {
        let mut body = json!({
            "token_id": "tok_1", "node_id": "nod_1", "host_claim": "h", "nonce": "n",
        });
        body.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        serde_json::from_value(body)
    }

    fn enrolment_refusal(fields: Value) -> (StatusCode, &'static str, String) {
        let refused = check_enrolment_version(&enrolment(fields).expect("the body parses"))
            .expect_err("refused");
        (refused.status, refused.code, refused.message)
    }

    #[test]
    fn enrolment_serves_explicit_7_and_8_without_a_dev_secret() {
        for version in [7, 8] {
            assert!(check_enrolment_version(
                &enrolment(json!({"channel_version":version})).unwrap()
            )
            .is_ok());
            assert!(check_enrolment_version(
                &enrolment(json!({"channel_version":version,"extensions":{"acme.trace":"t"}}))
                    .unwrap()
            )
            .is_ok());
            let (status, code, message) =
                enrolment_refusal(json!({"channel_version":version,"key_secret":"s"}));
            assert_eq!(
                (status, code),
                (StatusCode::UNPROCESSABLE_ENTITY, "invalid_command")
            );
            assert!(message.contains("unknown field `key_secret`"));
        }
        assert!(enrolment(json!({"channel_version":null})).is_err());
        for fields in [
            json!({}),
            json!({"key_secret":"s"}),
            json!({"channel_version":5}),
            json!({"channel_version":6}),
            json!({"channel_version":9}),
        ] {
            let (status, code, message) = enrolment_refusal(fields);
            assert_eq!(
                (status, code),
                (StatusCode::BAD_REQUEST, "protocol_incompatible")
            );
            assert!(message.ends_with("serves {\"min\": 7, \"max\": 8}"));
        }
    }

    #[test]
    fn a_version_outside_the_window_is_refused_with_the_range_named() {
        for outside in [0, PREVIOUS_CHANNEL_VERSION - 1, CHANNEL_VERSION + 1] {
            let refused = check_version(outside, None).expect_err("outside the window");
            assert_eq!(
                (refused.status, refused.code),
                (StatusCode::BAD_REQUEST, "protocol_incompatible")
            );
            assert_eq!(
                refused.message,
                format!(
                    "channel protocol version {outside} is not supported; this server \
                     serves {{\"min\": 7, \"max\": 8}}"
                )
            );
        }
    }
}

#[cfg(test)]
mod fuzz_decode_hex {
    use super::decode_hex;

    #[test]
    fn the_hex_decoder_answers_every_mutation() {
        let seed = b"3082012a300d06092a864886f70d01010105000382011700".to_vec();
        assert!(decode_hex(std::str::from_utf8(&seed).unwrap()).is_some());
        crate::fuzz_support::survive("decode_hex", &[seed], |bytes| {
            decode_hex(&String::from_utf8_lossy(bytes))
        });
    }
}
