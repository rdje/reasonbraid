//! The node channel, client side (`PHASE-0.3.2`; authenticated by `PHASE-1.2.2`,
//! certificate-proofed by `PHASE-2.1.2.2`):
//! the node's OUTBOUND connection to the control plane (`ROADMAP.md` §4/§9.3 —
//! nodes initiate connections; ordinary deployments expose no inbound ports).
//!
//! The node speaks HTTP/1 JSON over the loopback development profile with the
//! certificate-proof authentication layer (`.1.2.2`, ADR-007): the handshake
//! proves possession of the workload certificate's private key (an ECDSA
//! signature over the canonical channel fields), the server chains the leaf to
//! its CA, checks the node-id → fingerprint binding, and answers with a lease +
//! fencing token; every later message (events, ack, poll, heartbeat) carries
//! that token. The mTLS streaming transport (§9.3: HTTP/2 or gRPC) is a later
//! hardening; the protocol semantics here — cursor-based replay, original-id
//! re-emission, reconciliation directives, lease/fencing — are transport-neutral.
//!
//! The wire types mirror `reasonbraid-server`'s channel DTOs (`src/node_channel.rs`)
//! one-for-one. The duplication is deliberate: a shared wire crate
//! (`reasonbraid-protocol`) is a later roadmap step, and until then each side keeps its
//! own `deny_unknown_fields` contract so a forged or stale field is rejected at the
//! boundary, on both sides.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reasonbraid_core::{Extensions, UtcTimestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::identity::decode_identity_hex as from_hex;

mod mailbox;
mod startup_declaration;
mod thread_context;
pub(crate) use mailbox::MailboxLeasePin;
pub use mailbox::{
    MailboxExchangeError, MailboxOriginalReceive, PreparedMailboxExchange, PreparedMailboxRequest,
};
pub use startup_declaration::{
    StartupDeclaration, StartupDeclarationCheck, StartupDeclarationError,
};
pub(crate) use thread_context::ThreadContextSessionPin;
pub use thread_context::{ThreadContext, ThreadContextError, ThreadContextEvent};

/// The node channel's wire protocol version this node speaks. A server serves its
/// own version and the one before it (ADR-036), so this node is served by a server
/// at this version or the next; the history is on `CHANNEL_VERSION` in
/// `crates/reasonbraid-server/src/node_channel.rs` and in
/// `docs/book/src/node-channel.md`.
pub const CHANNEL_VERSION: u32 = 9;

/// The exact fields the handshake proof covers, in canonical (serde field)
/// order — the mirrored [`ProofCoverage`] shape the server verifies. Both sides
/// serialize THIS struct to JSON; the node signs it with its workload
/// certificate's private key.
#[derive(Debug, Serialize)]
pub struct ProofCoverage<'a> {
    pub channel_version: u32,
    pub node_id: &'a str,
    pub last_acked_cursor: i64,
    pub pending_operations: &'a [String],
    pub ambiguous_attempts: &'a [AmbiguousAttempt],
    /// `SIGNOFF-REPAIR.4.2.2`: fresh per request, and inside the signature, so a
    /// captured handshake cannot be replayed to take this node's lease.
    pub nonce: &'a str,
}

/// A fresh nonce for one proof (`SIGNOFF-REPAIR.4.2.2`). Generated per REQUEST,
/// not per session: a node whose handshake response was lost retries with a new
/// value, so the retry is admitted and only a byte-identical replay is refused.
pub fn fresh_proof_nonce() -> String {
    // v7 like the rest of this project's ids. Uniqueness is what the defence
    // needs, not unpredictability: a nonce is consumed only AFTER the signature
    // verifies, so no unauthenticated caller can burn one a node was about to use.
    uuid::Uuid::now_v7().to_string()
}

/// Compute the handshake proof: a hex-encoded ECDSA P-256 signature over the
/// canonical coverage JSON, made with the workload certificate's private key.
/// PUBLIC so server-side integration tests can compute proofs with the same
/// canonicalization the real node uses — a cross-side mismatch surfaces as a
/// test failure, not a silent drift.
pub fn compute_cert_proof(
    key: &rcgen::KeyPair,
    channel_version: u32,
    node_id: &str,
    last_acked_cursor: i64,
    pending_operations: &[String],
    ambiguous_attempts: &[AmbiguousAttempt],
    nonce: &str,
) -> String {
    use rcgen::SigningKey;
    let coverage = ProofCoverage {
        channel_version,
        node_id,
        last_acked_cursor,
        pending_operations,
        ambiguous_attempts,
        nonce,
    };
    let canonical = serde_json::to_vec(&coverage).expect("the coverage shape is encodable");
    to_hex(&key.sign(&canonical).expect("the workload key signs"))
}

/// The rotate exchange: the node presents its CURRENT certificate (the proof
/// covers the rotate coverage) and receives a fresh key + certificate.
#[derive(Debug, Serialize)]
pub struct RotateCoverage<'a> {
    pub channel_version: u32,
    pub node_id: &'a str,
    pub cert_der: &'a str,
    /// `SIGNOFF-REPAIR.4.2.2`: fresh per request, so a captured rotate cannot be
    /// replayed for another private key.
    pub nonce: &'a str,
}

/// Compute the ROTATE proof: a hex-encoded ECDSA P-256 signature over the
/// canonical rotate coverage, made with the current certificate's private key.
///
/// PUBLIC for the same reason `compute_cert_proof` is — so server-side
/// integration tests compute proofs with the same canonicalization the real node
/// uses, and a cross-side mismatch surfaces as a test failure rather than silent
/// drift. `SIGNOFF-REPAIR.4.2.2` needs it to replay a captured rotate BYTE FOR
/// BYTE, which is the only way to measure what replaying one actually does.
pub fn compute_rotate_proof(
    key: &rcgen::KeyPair,
    channel_version: u32,
    node_id: &str,
    cert_hex: &str,
    nonce: &str,
) -> String {
    use rcgen::SigningKey;
    let coverage = RotateCoverage {
        channel_version,
        node_id,
        cert_der: cert_hex,
        nonce,
    };
    let canonical = serde_json::to_vec(&coverage).expect("the rotate coverage is encodable");
    to_hex(&key.sign(&canonical).expect("the workload key signs"))
}

/// The reconnect exchange (`ROADMAP.md` §17.4 step 2): the node reports its durable
/// resume facts — last acknowledged server cursor, pending local operation ids, the
/// attempts its recovery classified `outcome_unknown` — and proves possession of
/// its workload certificate's private key; the server answers with the replay, the
/// reconciliation guidance, and a fresh lease.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HandshakeRequest {
    pub channel_version: u32,
    pub node_id: String,
    pub last_acked_cursor: i64,
    pub pending_operations: Vec<String>,
    pub ambiguous_attempts: Vec<AmbiguousAttempt>,
    /// The node's workload certificate (hex DER) — the leaf the `.1.2.1`
    /// enrollment issued (or `.1.2.2` rotation refreshed).
    pub cert_der: String,
    /// ECDSA P-256 signature over the canonical coverage (see
    /// [`ProofCoverage`]), hex-encoded, made with the certificate's private key.
    pub proof_signature: String,
    /// `SIGNOFF-REPAIR.4.2.2`: filled in by the channel, like `cert_der` and
    /// `proof_signature` — a caller building this request leaves it empty.
    #[serde(default)]
    pub nonce: String,
    /// ADR-036's slot (`PHASE-8.6.4.4`): optional data outside the signed bytes,
    /// on which the server decides nothing. This node sends none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// The rotate exchange (`.1.2.2`): the node presents its CURRENT certificate
/// and receives a FRESH key + certificate for the same node id.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RotateRequest {
    pub channel_version: u32,
    pub node_id: String,
    pub cert_der: String,
    pub proof_signature: String,
    /// `SIGNOFF-REPAIR.4.2.2`: fresh per request and inside the rotate coverage.
    pub nonce: String,
    /// ADR-036's slot (`PHASE-8.6.4.4`), outside the signed bytes. This node
    /// sends none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RotateResponse {
    pub node_id: String,
    pub cert_der: String,
    pub key_der: String,
    pub cert_fingerprint: String,
    pub cert_expires_at: UtcTimestamp,
    /// ADR-036's slot (`PHASE-8.6.4.4`): a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// The current enrollment answer's strict core. Enrollment methods keep their
/// JSON return API, validating these fields before returning the original value.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NodeEnrollResponse {
    pub node_id: String,
    pub host_id: String,
    pub cert_der: String,
    pub key_der: String,
    pub cert_fingerprint: String,
    pub cert_expires_at: UtcTimestamp,
    pub incarnation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// One ambiguous attempt the node reports for reconciliation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AmbiguousAttempt {
    pub attempt_id: String,
    pub operation_id: String,
}

/// One inbox row replayed to the node, in cursor order.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReplayCommand {
    pub cursor: i64,
    pub command_id: String,
    pub tenant_id: String,
    pub thread_id: String,
    pub payload: Value,
    /// The admitting authorization record id (`.1.5.2`, ADR-008) — `None` for
    /// rows enqueued before migration 0013 or plain channel traffic.
    pub authz_ref: Option<String>,
    /// The policy digest the record bound.
    pub policy_digest: Option<String>,
    /// The decision time — the freshness TTL runs from it.
    pub decided_at: Option<UtcTimestamp>,
    /// The tenant's revocation epoch AT DECISION TIME.
    pub revocation_epoch: Option<i64>,
}

/// Reconciliation guidance for one of the node's ambiguous attempts (`§11.4`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Directive {
    /// The server holds a receipt for this operation's event: mark the attempt
    /// `reconciled` with the receipt as the evidence.
    Adjudicated {
        attempt_id: String,
        terminal: String,
        evidence: String,
    },
    /// The server holds no receipt and cannot decide: the attempt stays
    /// `outcome_unknown` until a provider proof or an operator adjudicates it.
    NeedsAdjudication { attempt_id: String, reason: String },
}

/// A server-held receipt for one of the node's pending operations.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct KnownEvent {
    pub operation_id: String,
    pub event_id: String,
}

/// The server's answer to the handshake: the replay tail plus reconciliation
/// guidance plus the fresh lease (fencing token + expiry).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HandshakeResponse {
    pub channel_version: u32,
    pub current_cursor: i64,
    pub replay: Vec<ReplayCommand>,
    pub directives: Vec<Directive>,
    pub known_events: Vec<KnownEvent>,
    pub fencing_token: String,
    pub lease_expires_at: UtcTimestamp,
    /// The lease EPOCH this handshake's token was issued under (`.2.2`).
    pub lease_epoch: i64,
    /// The CURRENT revocation epoch of every tenant whose work the node holds
    /// (`.1.5.2`, ADR-008; per tenant since `SIGNOFF-REPAIR.5.3.5.3.2`).
    pub revocation_epochs: BTreeMap<String, i64>,
    /// The server's own clock when it answered (`SIGNOFF-REPAIR.3.4.3.1.2`).
    pub server_time: UtcTimestamp,
    /// Open recruitment offers awaiting this node's role, unanswered
    /// (`SIGNOFF-REPAIR.5.3.5.1.1`): a notification, never work. `default`, so
    /// a newer node reads an older server's answer as zero; the reverse — an
    /// older node against a newer server — is refused by `deny_unknown_fields`,
    /// which is this contract's stance under one channel version, and the two
    /// ship together.
    #[serde(default)]
    pub offers_pending: i64,
    /// The channel versions the server serves (`PHASE-8.6.4.4`, ADR-036 §4):
    /// stated in every answer to a version-6 handshake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serves: Option<ChannelVersionRange>,
    /// ADR-036's slot (`PHASE-8.6.4.4`): a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// The channel versions a server serves (ADR-036 §4): its own, `max`, and the one
/// before it, `min`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ChannelVersionRange {
    pub min: u32,
    pub max: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EventReceipt {
    pub channel_version: u32,
    /// `false` when the server already holds this event id (a redelivery).
    pub accepted: bool,
    /// The server refused to fold this work result (`SIGNOFF-REPAIR.4.4.2`):
    /// the event was received, the work did not land. The node journals it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<ResultRefusal>,
    /// ADR-036's slot (`PHASE-8.6.4.4`): a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// Why the server refused a work result: its stable code and safe message.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ResultRefusal {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AckResponse {
    pub channel_version: u32,
    pub acknowledged: i64,
    /// ADR-036's slot (`PHASE-8.6.4.4`): a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// The live delivery tail (`POST /v1/nodes/poll`) for a schedulable node. A POST:
/// the fencing token is a credential and never rides a query string.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PollResponse {
    pub channel_version: u32,
    pub current_cursor: i64,
    pub commands: Vec<ReplayCommand>,
    /// Every held tenant's CURRENT revocation epoch (`.1.5.2`, ADR-008;
    /// `SIGNOFF-REPAIR.5.3.5.3.2`) — the node stores them per tenant and
    /// evaluates each cached admission decision against its command's tenant's
    /// at the dispatch boundary.
    pub revocation_epochs: BTreeMap<String, i64>,
    /// The server's own clock when it answered (`SIGNOFF-REPAIR.3.4.3.1.2`).
    pub server_time: UtcTimestamp,
    /// ADR-036's slot (`PHASE-8.6.4.4`): a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// The lease renewal (`POST /v1/nodes/heartbeat`): a heartbeat extends a LIVE
/// lease. A refused heartbeat (fenced or expired) means re-handshake.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HeartbeatResponse {
    pub channel_version: u32,
    pub fencing_token: String,
    pub lease_expires_at: UtcTimestamp,
    /// ADR-036's slot (`PHASE-8.6.4.4`): a reader may ignore any key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extensions: Option<Extensions>,
}

/// A typed channel error.
#[derive(Debug)]
pub enum ChannelError {
    /// The transport failed (connection refused, timeout, body truncated, …).
    Http(reqwest::Error),
    /// The server answered with a non-success status and a machine-readable error body.
    Server {
        status: u16,
        code: String,
        message: String,
    },
    /// The server answered 2xx but the body was not the expected shape.
    Malformed(String),
    /// The channel is not authenticated yet: the caller must handshake (and the
    /// node lifecycle makes that impossible outside `reconcile`).
    NotAuthenticated,
    /// The channel has no workload identity: enroll first (the one-time token
    /// is the credential) and install the issued certificate.
    NotEnrolled,
    /// A saved emission cannot be sent within both the local and peer windows.
    /// Retain it pending; this is not a permanent refusal of its payload.
    EventVersionUnavailable { version: u32 },
}

impl fmt::Display for ChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChannelError::Http(e) => write!(f, "node channel transport error: {e}"),
            ChannelError::Server {
                status,
                code,
                message,
            } => write!(f, "node channel server error ({status} {code}): {message}"),
            ChannelError::Malformed(detail) => {
                write!(f, "node channel returned a malformed response: {detail}")
            }
            ChannelError::NotAuthenticated => {
                write!(f, "the node channel is not authenticated — handshake first")
            }
            ChannelError::NotEnrolled => {
                write!(f, "the node has no workload certificate — enroll first")
            }
            ChannelError::EventVersionUnavailable { version } => write!(
                f,
                "saved event channel version {version} is outside the current node/peer window"
            ),
        }
    }
}

impl std::error::Error for ChannelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ChannelError::Http(e) => Some(e),
            _ => None,
        }
    }
}

impl ChannelError {
    /// The control plane's code and message when it refused ONE event for good
    /// (`SIGNOFF-REPAIR.4.4.10.2`), `None` otherwise.
    ///
    /// A refusal is permanent when it is about the bytes, so the same event is
    /// refused again however often it is sent: `400 unrepresentable_input` for
    /// input the store cannot hold, or the body extractor refusing them (`400`,
    /// `413`, `422`). Everything else is cured by a reconcile, and must stay a
    /// channel loss: authentication and fencing (`401`, `403`), an unknown node
    /// (`404`), a cursor disagreement (`409`), a store fault (`5xx`), and
    /// `protocol_incompatible` (a `400`, but about the node's whole protocol,
    /// which its handshake reports first). Reading a transient answer as
    /// permanent would drop a result; reading a permanent one as transient
    /// wedged the node, re-sending the same bytes for ever.
    pub fn permanent_refusal(&self) -> Option<(&str, &str)> {
        match self {
            ChannelError::Server {
                status: 400 | 413 | 422,
                code,
                message,
            } if code != "protocol_incompatible" => Some((code.as_str(), message.as_str())),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for ChannelError {
    fn from(e: reqwest::Error) -> Self {
        ChannelError::Http(e)
    }
}

/// How long the channel waits on the control plane (`SIGNOFF-REPAIR.4.4.5.1`).
///
/// Without bounds, a server that accepted the connection and then went silent
/// held the node's request, and with it the whole work loop, for ever: no
/// error, so no reconcile, and no progress. With them the request fails as a
/// transport error ([`ChannelError::Http`], `is_timeout()`), which the node
/// already answers by reconciling. Every channel call is a plain request (the
/// server holds no `poll` open), so one request bound covers them all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelTimeouts {
    /// Establishing the TCP connection.
    pub connect: Duration,
    /// The whole request, from sending it to reading the last byte of the answer.
    pub request: Duration,
}

impl Default for ChannelTimeouts {
    /// Generous for a healthy control plane, whose answers take milliseconds,
    /// and short enough that a silent one is noticed within half a minute.
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            request: Duration::from_secs(30),
        }
    }
}

/// The HTTP client every channel call uses, bounded by `timeouts`.
fn bounded_client(timeouts: ChannelTimeouts) -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(timeouts.connect)
        .timeout(timeouts.request)
        // Credentials live in JSON bodies. A 307/308 can preserve that body
        // across origins; changing the method is not a permitted route either.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        // The same condition `reqwest::Client::new()` panics on: the TLS
        // backend could not initialize, which no caller could recover from.
        .expect("the HTTP client builds")
}

/// The node's outbound connection to one control-plane channel endpoint.
///
/// The client keeps the fencing token from the latest successful handshake in
/// shared state: every clone of a [`NodeChannel`] sees the same lease (the worker
/// polls with it, the heartbeat task renews it, `reconcile` rotates it). The
/// workload identity (certificate + key) is also shared: a rotation installs
/// the fresh pair and the next handshake signs with it.
#[derive(Clone)]
pub struct NodeChannel {
    base_url: String,
    node_id: String,
    identity: WorkloadIdentity,
    /// The lease the latest handshake issued: its fencing token AND the epoch it
    /// was issued under (`.2.2`), as ONE value under ONE lock.
    ///
    /// ⛔ These were two `Arc<Mutex<_>>` fields (`SIGNOFF-REPAIR.4.2.8`). The
    /// WRITE held both together, so two writers could not interleave — but
    /// every fenced request READ them through separate acquisitions, so a
    /// handshake completing between the two reads produced a request carrying a
    /// token from one generation and an epoch from the next. The server refuses
    /// that pair, so the cost was a spurious `401` and a reconnect rather than a
    /// fencing bypass; the point of one field is that the mixed state is now
    /// UNREPRESENTABLE rather than merely unlikely.
    lease: Arc<Mutex<Option<Lease>>>,
    /// How far the SERVER's clock is ahead of this node's, in milliseconds,
    /// from the latest handshake (`SIGNOFF-REPAIR.3.4.3.1.3`). The channel keeps
    /// its own copy because the rotation decision runs INSIDE `handshake`,
    /// before the journal is reached. `0` until the first handshake answers,
    /// which is what this node did before the offset existed.
    clock_offset_ms: Arc<Mutex<i64>>,
    /// Where a freshly installed workload identity is PERSISTED, if anywhere
    /// (`SIGNOFF-REPAIR.4.2.9`).
    ///
    /// ⛔ `install_identity` wrote only the in-memory value, and `handshake`
    /// rotates automatically when the leaf is within `ROTATE_REMAINING_SECS` of
    /// expiry — so a node that rotated and then restarted loaded the SUPERSEDED
    /// certificate from disk. Usually it recovered by rotating again on the next
    /// handshake; if it stayed down until the old leaf actually expired, `rotate`
    /// itself refuses (it requires a usable certificate) and the node is
    /// permanently locked out, needing an operator-issued enrollment token.
    ///
    /// The channel does no file I/O of its own: the sink is supplied by whoever
    /// knows where the node's state lives — `Node::open` writes beside the
    /// journal, which is exactly where the loader reads from.
    identity_sink: Option<IdentitySink>,
    /// The bounds `client` was built with (`SIGNOFF-REPAIR.4.4.5.1`).
    timeouts: ChannelTimeouts,
    client: reqwest::Client,
    /// Explicit prepared exchange uses a direct, separately pooled client.
    mailbox_client: reqwest::Client,
}

impl fmt::Debug for NodeChannel {
    /// Hand-written because the identity sink is a closure. ⚠️ It reports
    /// whether a sink is PRESENT rather than omitting the field: "this channel
    /// persists rotations" is exactly the fact `SIGNOFF-REPAIR.4.2.9` is about,
    /// and a derived `Debug` that silently dropped it would hide it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeChannel")
            .field("base_url", &self.base_url)
            .field("node_id", &self.node_id)
            .field("persists_identity", &self.identity_sink.is_some())
            .field("timeouts", &self.timeouts)
            .finish_non_exhaustive()
    }
}

/// The fencing credential a handshake issues: the token and the epoch it was
/// issued under. They are one fact and travel together (`SIGNOFF-REPAIR.4.2.8`).
#[derive(Debug, Clone)]
struct Lease {
    token: String,
    epoch: i64,
    /// Exact signed request version of this successful exchange, never the
    /// advertised peer range or this binary's current version.
    handshake_version: Option<u32>,
    /// Compatibility information from this same handshake. It is not authority.
    serves: Option<ChannelVersionRange>,
}

/// A workload leaf stays valid 10 minutes (ADR-007); rotate when less than
/// half of that remains. The value is core's, because the server refuses to
/// issue a leaf that would be inside this window at birth (`SIGNOFF-REPAIR.4.1.7`).
const ROTATE_REMAINING_SECS: i64 = reasonbraid_core::LEAF_ROTATE_REMAINING_SECS;

/// Is the leaf inside its rotation window? A pure decision over two instants,
/// extracted so a control can DRIVE the clock (`SIGNOFF-REPAIR.3.4.3.1.3`).
///
/// ⚠️ `server_now` must be in the SERVER's terms. `not_after` is signed into the
/// certificate from the server's clock, so comparing it to this node's own
/// makes the difference between two clocks read as remaining validity — in the
/// direction that matters: a node BEHIND by more than `ROTATE_REMAINING_SECS`
/// computes a remaining life that never falls to the threshold until after the
/// certificate has actually expired, so it never rotates in time.
///
/// ⚠️ The OPPOSITE direction to the dispatch gate (`.3.4.3.1.2`), where the
/// danger is a node AHEAD. A reader carrying that intuition here gets it
/// backwards, which is why the two live in different leaves.
fn rotation_due(not_after: i64, server_now: i64) -> bool {
    not_after - server_now <= ROTATE_REMAINING_SECS
}

/// The installed workload identity: the certificate (DER) + its key. Shared so
/// a rotation installs the fresh pair and the next handshake signs with it.
type WorkloadIdentity = Arc<Mutex<Option<(Vec<u8>, rcgen::KeyPair)>>>;

/// Where a freshly rotated workload identity is persisted
/// (`SIGNOFF-REPAIR.4.2.9`). Named rather than written inline at three sites:
/// clippy asks for it, and a sink that receives the certificate AND its key is
/// a contract worth stating once — a certificate without its key restores
/// nothing.
type IdentitySink = Arc<dyn Fn(&[u8], &rcgen::KeyPair) + Send + Sync>;

impl NodeChannel {
    /// Build the client for `base_url` (e.g. `http://127.0.0.1:8080`) acting as
    /// `node_id`, proving possession of the workload certificate's key (the
    /// `.1.2.1` enrollment's leaf, or a `.1.2.2` rotation's refresh).
    pub fn new(
        base_url: impl Into<String>,
        node_id: String,
        cert_der: Vec<u8>,
        key: rcgen::KeyPair,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            node_id,
            identity: Arc::new(Mutex::new(Some((cert_der, key)))),
            lease: Arc::new(Mutex::new(None)),
            identity_sink: None,
            clock_offset_ms: Arc::new(Mutex::new(0)),
            timeouts: ChannelTimeouts::default(),
            client: bounded_client(ChannelTimeouts::default()),
            mailbox_client: mailbox::client(ChannelTimeouts::default()),
        }
    }

    /// Build a client WITHOUT a workload identity: only the enrollment call is
    /// possible (the one-time token is its credential). The caller installs the
    /// identity from the enroll response before any handshake.
    pub fn for_enrollment(base_url: impl Into<String>, node_id: String) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            node_id,
            identity: Arc::new(Mutex::new(None)),
            lease: Arc::new(Mutex::new(None)),
            identity_sink: None,
            clock_offset_ms: Arc::new(Mutex::new(0)),
            timeouts: ChannelTimeouts::default(),
            client: bounded_client(ChannelTimeouts::default()),
            mailbox_client: mailbox::client(ChannelTimeouts::default()),
        }
    }

    /// Install a fresh workload identity (the enrollment response's or a
    /// rotation's certificate + key).
    pub fn install_identity(&self, cert_der: Vec<u8>, key: rcgen::KeyPair) {
        // ATTEMPT PERSISTENCE FIRST, then install (`SIGNOFF-REPAIR.4.2.9`).
        // The node's sink warns on failure: only a completed publication or
        // valid pending record lets startup recover the new identity. The
        // reverse order would leave a node that has rotated in
        // memory, lost the record of it, and cannot reproduce the certificate
        // the server now knows.
        if let Some(sink) = self.identity_sink.as_ref() {
            sink(&cert_der, &key);
        }
        *self
            .identity
            .lock()
            .expect("the identity lock is not poisoned") = Some((cert_der, key));
    }

    /// Replace the channel's bounds (`SIGNOFF-REPAIR.4.4.5.1`). Production keeps
    /// [`ChannelTimeouts::default`]; a control shortens them to observe a
    /// timeout without waiting half a minute for it.
    pub fn with_timeouts(mut self, timeouts: ChannelTimeouts) -> Self {
        self.timeouts = timeouts;
        self.client = bounded_client(timeouts);
        self.mailbox_client = mailbox::client(timeouts);
        self
    }

    /// The bounds this channel's requests run under.
    pub fn timeouts(&self) -> ChannelTimeouts {
        self.timeouts
    }

    /// Install the sink that PERSISTS every freshly rotated identity
    /// (`SIGNOFF-REPAIR.4.2.9`). Set once, at construction, by the owner that
    /// knows where node-local state belongs.
    pub fn persisting_identity_with(mut self, sink: IdentitySink) -> Self {
        self.identity_sink = Some(sink);
        self
    }

    /// Does the current leaf have ≤ half its lifetime left? (The rotate
    /// trigger — a leaf with no identity reports `false`: enrollment installs
    /// one before any handshake.)
    pub fn cert_expires_soon(&self) -> bool {
        let identity = self
            .identity
            .lock()
            .expect("the identity lock is not poisoned");
        let Some((cert_der, _)) = identity.as_ref() else {
            return false;
        };
        let Ok((_, x509)) = x509_parser::parse_x509_certificate(cert_der) else {
            return false;
        };
        let offset_ms = *self
            .clock_offset_ms
            .lock()
            .expect("the clock-offset lock is not poisoned");
        // In the SERVER's terms — `not_after` is the server's instant, not ours.
        let local_now = UtcTimestamp::now().unix_millis().div_euclid(1_000);
        let server_now = local_now + offset_ms / 1_000;
        rotation_due(x509.validity().not_after.timestamp(), server_now)
    }

    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// The fencing token from the latest successful handshake, or a typed error
    /// when the channel has not been authenticated (or was reset).
    /// Install a lease directly. ⛔ TEST ONLY, and deliberately not a public
    /// API: the defect `SIGNOFF-REPAIR.4.2.8` repairs lives in this state, not
    /// in the HTTP path, so its control drives the state rather than a server.
    #[cfg(test)]
    pub(crate) fn install_lease_for_test(&self, token: String, epoch: i64) {
        *self.lease.lock().expect("the lease lock is not poisoned") = Some(Lease {
            token,
            epoch,
            handshake_version: None,
            serves: None,
        });
    }

    /// Controlled mailbox fixture only, never proof of a signed server exchange.
    /// The generic installer deliberately retains unknown protocol context.
    #[cfg(test)]
    pub(crate) fn install_mailbox_lease_for_test(&self, token: String, epoch: i64) {
        *self.lease.lock().expect("the lease lock is not poisoned") = Some(Lease {
            token,
            epoch,
            handshake_version: Some(crate::PREPARED_MAILBOX_WIRE_VERSION),
            serves: Some(ChannelVersionRange { min: 8, max: 9 }),
        });
    }

    /// The token and epoch of the latest successful handshake, read in ONE
    /// acquisition (`SIGNOFF-REPAIR.4.2.8`). Two acquisitions could straddle a
    /// handshake and return a pair that never existed.
    fn current_lease(&self) -> Result<(String, i64), ChannelError> {
        let lease = self
            .lease
            .lock()
            .expect("the lease lock is not poisoned")
            .clone()
            .ok_or(ChannelError::NotAuthenticated)?;
        Ok((lease.token, lease.epoch))
    }

    /// Latest successful handshake's exact signed request protocol, captured
    /// with its token and epoch. A peer range is compatibility DATA. This
    /// snapshot can stale immediately and grants no current lease, mailbox
    /// admission or execution permission; unknown context stays None.
    pub fn handshake_channel_version(&self) -> Result<Option<u32>, ChannelError> {
        let lease = self.lease.lock().expect("the lease lock is not poisoned");
        Ok(lease
            .as_ref()
            .ok_or(ChannelError::NotAuthenticated)?
            .handshake_version)
    }

    fn event_lease(&self, version: u32) -> Result<(String, i64), ChannelError> {
        let lease = self
            .lease
            .lock()
            .expect("the lease lock is not poisoned")
            .clone()
            .ok_or(ChannelError::NotAuthenticated)?;
        let local = version == CHANNEL_VERSION || CHANNEL_VERSION.checked_sub(1) == Some(version);
        let peer = lease.serves.map_or(version == CHANNEL_VERSION, |range| {
            range.min <= version && version <= range.max
        });
        if !local || !peer {
            return Err(ChannelError::EventVersionUnavailable { version });
        }
        Ok((lease.token, lease.epoch))
    }

    fn parse_error(status: u16, body: &[u8]) -> ChannelError {
        #[derive(Deserialize)]
        struct ErrorBody {
            code: String,
            message: String,
        }
        match serde_json::from_slice::<ErrorBody>(body) {
            Ok(e) => ChannelError::Server {
                status,
                code: e.code,
                message: e.message,
            },
            Err(_) => ChannelError::Server {
                status,
                code: "unknown".to_string(),
                message: String::from_utf8_lossy(body).into_owned(),
            },
        }
    }

    async fn parse<T: for<'de> Deserialize<'de>>(
        &self,
        response: reqwest::Response,
    ) -> Result<T, ChannelError> {
        let status = response.status().as_u16();
        if response.status().is_redirection() {
            // Do not buffer/echo an arbitrary redirect body or Location. The
            // operator's configured control-plane endpoint remains unchanged.
            return Err(ChannelError::Server {
                status,
                code: "redirect_refused".into(),
                message: "node channel redirects are refused".into(),
            });
        }
        let body = response.bytes().await?;
        if !(200..300).contains(&status) {
            return Err(Self::parse_error(status, &body));
        }
        serde_json::from_slice(&body).map_err(|e| ChannelError::Malformed(e.to_string()))
    }

    /// The authenticated reconnect exchange: report the node's durable resume
    /// facts WITH a certificate proof over them, and receive the replay tail,
    /// the reconciliation guidance, and a fresh lease. On success the returned
    /// fencing token becomes the channel's credential for events/ack/poll/
    /// heartbeat — until the next handshake rotates it. If the workload leaf
    /// is within its rotation window, the client rotates FIRST (the fresh
    /// identity signs this handshake).
    pub async fn handshake(
        &self,
        req: &HandshakeRequest,
    ) -> Result<HandshakeResponse, ChannelError> {
        if self.cert_expires_soon() {
            let (cert_der, key) = self.rotate().await?;
            self.install_identity(cert_der, key);
        }
        let nonce = fresh_proof_nonce();
        let (cert_hex, proof) = {
            let identity = self
                .identity
                .lock()
                .expect("the identity lock is not poisoned");
            let Some((cert_der, key)) = identity.as_ref() else {
                return Err(ChannelError::NotEnrolled);
            };
            (
                to_hex(cert_der),
                compute_cert_proof(
                    key,
                    req.channel_version,
                    &req.node_id,
                    req.last_acked_cursor,
                    &req.pending_operations,
                    &req.ambiguous_attempts,
                    &nonce,
                ),
            )
        };
        let mut with_proof = req.clone();
        with_proof.cert_der = cert_hex;
        with_proof.proof_signature = proof;
        with_proof.nonce = nonce;
        let sent = UtcTimestamp::now();
        let response = self
            .client
            .post(format!("{}/v1/nodes/handshake", self.base_url))
            .json(&with_proof)
            .send()
            .await?;
        let parsed: HandshakeResponse = self.parse(response).await?;
        if parsed.channel_version != with_proof.channel_version {
            return Err(ChannelError::Malformed(
                "handshake response version differs from signed request".into(),
            ));
        }
        {
            let mut lease = self.lease.lock().expect("the lease lock is not poisoned");
            *lease = Some(Lease {
                token: parsed.fencing_token.clone(),
                epoch: parsed.lease_epoch,
                handshake_version: Some(with_proof.channel_version),
                serves: parsed.serves,
            });
        }
        // The server stated its clock (`SIGNOFF-REPAIR.3.4.3.1.2`); the channel
        // keeps its own copy so the NEXT handshake's rotation check — which runs
        // before the journal is reached — is evaluated in the server's terms.
        {
            let mut offset = self
                .clock_offset_ms
                .lock()
                .expect("the clock-offset lock is not poisoned");
            let midpoint = sent
                .checked_midpoint(UtcTimestamp::now())
                .expect("the midpoint of sampled system times is representable");
            *offset = parsed.server_time.signed_millis_since(midpoint);
        }
        Ok(parsed)
    }

    /// Rotate the workload certificate: prove possession of the CURRENT leaf
    /// over the rotate coverage and receive a FRESH key + certificate for the
    /// same node id. The caller installs the returned pair (the running
    /// session's fencing token stays valid — rotation is additive).
    pub async fn rotate(&self) -> Result<(Vec<u8>, rcgen::KeyPair), ChannelError> {
        use rcgen::SigningKey;
        let nonce = fresh_proof_nonce();
        let (cert_hex, proof) = {
            let identity = self
                .identity
                .lock()
                .expect("the identity lock is not poisoned");
            let Some((cert_der, key)) = identity.as_ref() else {
                return Err(ChannelError::NotEnrolled);
            };
            let cert_hex = to_hex(cert_der);
            let coverage = RotateCoverage {
                channel_version: CHANNEL_VERSION,
                node_id: &self.node_id,
                cert_der: &cert_hex,
                nonce: &nonce,
            };
            let canonical =
                serde_json::to_vec(&coverage).expect("the rotate coverage is encodable");
            (
                cert_hex,
                to_hex(&key.sign(&canonical).expect("the workload key signs")),
            )
        };
        let response = self
            .client
            .post(format!("{}/v1/nodes/rotate", self.base_url))
            .json(&RotateRequest {
                channel_version: CHANNEL_VERSION,
                node_id: self.node_id.clone(),
                cert_der: cert_hex,
                proof_signature: proof,
                nonce,
                extensions: None,
            })
            .send()
            .await?;
        let parsed: RotateResponse = self.parse(response).await?;
        let cert_der = from_hex(&parsed.cert_der).map_err(ChannelError::Malformed)?;
        let key = from_hex(&parsed.key_der).map_err(ChannelError::Malformed)?;
        let key = rustls_pki_types::PrivateKeyDer::try_from(key)
            .map_err(|e| ChannelError::Malformed(e.to_string()))?;
        let key = rcgen::KeyPair::from_der_and_sign_algo(&key, &rcgen::PKCS_ECDSA_P256_SHA256)
            .map_err(|e| ChannelError::Malformed(e.to_string()))?;
        Ok((cert_der, key))
    }

    /// Submit one node-emitted event with its ORIGINAL id (redelivery-safe),
    /// carrying the current fencing token.
    pub async fn send_event(
        &self,
        event_id: &str,
        operation_id: &str,
        payload: &Value,
    ) -> Result<EventReceipt, ChannelError> {
        self.send_event_at_version(CHANNEL_VERSION, event_id, operation_id, payload)
            .await
    }

    /// Send an original emission at its saved version, unchanged. Both the
    /// node's current/previous window and the latest peer window must permit
    /// it; an older peer with no advertised range permits only the current
    /// version accepted at handshake. Missing history must not be guessed here.
    pub async fn send_event_at_version(
        &self,
        channel_version: u32,
        event_id: &str,
        operation_id: &str,
        payload: &Value,
    ) -> Result<EventReceipt, ChannelError> {
        let (lease_token, lease_epoch) = self.event_lease(channel_version)?;
        let response = self
            .client
            .post(format!("{}/v1/nodes/events", self.base_url))
            .json(&serde_json::json!({
                "channel_version": channel_version,
                "node_id": self.node_id,
                "event_id": event_id,
                "operation_id": operation_id,
                "payload": payload,
                "fencing_token": lease_token,
                "lease_epoch": lease_epoch,
            }))
            .send()
            .await?;
        let receipt: EventReceipt = self.parse(response).await?;
        if receipt.channel_version != channel_version {
            return Err(ChannelError::Malformed(format!(
                "event receipt version {} differs from submitted version {channel_version}",
                receipt.channel_version
            )));
        }
        Ok(receipt)
    }

    /// Acknowledge that the node durably holds commands up to `ack_cursor`,
    /// carrying the current fencing token.
    pub async fn acknowledge(&self, ack_cursor: i64) -> Result<AckResponse, ChannelError> {
        let (lease_token, lease_epoch) = self.current_lease()?;
        let response = self
            .client
            .post(format!("{}/v1/nodes/ack", self.base_url))
            .json(&serde_json::json!({
                "channel_version": CHANNEL_VERSION,
                "node_id": self.node_id,
                "ack_cursor": ack_cursor,
                "fencing_token": lease_token,
                "lease_epoch": lease_epoch,
            }))
            .send()
            .await?;
        self.parse(response).await
    }

    /// The live delivery tail after `after_cursor` (the schedulable node's poll
    /// path), carrying the current fencing token.
    pub async fn poll(&self, after_cursor: i64) -> Result<PollResponse, ChannelError> {
        let (lease_token, lease_epoch) = self.current_lease()?;
        let response = self
            .client
            .post(format!("{}/v1/nodes/poll", self.base_url))
            .json(&serde_json::json!({
                "channel_version": CHANNEL_VERSION,
                "node_id": self.node_id,
                "after_cursor": after_cursor,
                "fencing_token": lease_token,
                "lease_epoch": lease_epoch,
            }))
            .send()
            .await?;
        self.parse(response).await
    }

    /// Renew the server-side lease: the current fencing token must still be the
    /// live lease's. A refusal (fenced by a newer handshake, or expired) means
    /// the caller should re-handshake — the node lifecycle does exactly that.
    pub async fn heartbeat(&self) -> Result<HeartbeatResponse, ChannelError> {
        let (lease_token, lease_epoch) = self.current_lease()?;
        let response = self
            .client
            .post(format!("{}/v1/nodes/heartbeat", self.base_url))
            .json(&serde_json::json!({
                "channel_version": CHANNEL_VERSION,
                "node_id": self.node_id,
                "fencing_token": lease_token,
                "lease_epoch": lease_epoch,
            }))
            .send()
            .await?;
        self.parse(response).await
    }

    /// Consume a one-time enrollment token (`PHASE-1.2.1`): register this node
    /// with the control plane, which answers with its workload certificate. The
    /// token IS the credential — this call carries no principal header, and at
    /// channel version 6 no secret (`PHASE-8.6.4.5.2`). Returns the enrollment
    /// response JSON after validating its strict core.
    pub async fn enroll(
        &self,
        token_id: &str,
        node_id: &str,
        host_claim: &str,
        nonce: &str,
    ) -> Result<serde_json::Value, ChannelError> {
        self.enroll_with_facts(token_id, node_id, host_claim, nonce, None, None, None, None)
            .await
    }

    /// Enrollment with the §8.1 incarnation facts (`.1.6.1`): the node declares
    /// the provider/model/harness/config it KNOWS at start; the server writes
    /// them to the `incarnations` row when the node id is the role wire id it
    /// serves (a plain `nod_…` node records no incarnation).
    #[allow(clippy::too_many_arguments)]
    pub async fn enroll_with_facts(
        &self,
        token_id: &str,
        node_id: &str,
        host_claim: &str,
        nonce: &str,
        provider: Option<&str>,
        model: Option<&str>,
        harness: Option<&str>,
        config: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, ChannelError> {
        let mut body = serde_json::json!({
            "channel_version": CHANNEL_VERSION,
            "token_id": token_id,
            "node_id": node_id,
            "host_claim": host_claim,
            "nonce": nonce,
        });
        if let Some(v) = provider {
            body["provider"] = serde_json::json!(v);
        }
        if let Some(v) = model {
            body["model"] = serde_json::json!(v);
        }
        if let Some(v) = harness {
            body["harness"] = serde_json::json!(v);
        }
        if let Some(v) = config {
            body["config"] = v.clone();
        }
        let response = self
            .client
            .post(format!("{}/v1/nodes/enroll", self.base_url))
            .json(&body)
            .send()
            .await?;
        // Validate the original text: parsing Value first would hide duplicate
        // core fields. Return that original JSON without adding absent options
        // or normalizing its timestamp representation through a DTO round trip.
        let raw: Box<serde_json::value::RawValue> = self.parse(response).await?;
        serde_json::from_str::<NodeEnrollResponse>(raw.get())
            .map_err(|error| ChannelError::Malformed(error.to_string()))?;
        serde_json::from_str(raw.get()).map_err(|error| ChannelError::Malformed(error.to_string()))
    }
}

/// Lowercase hex (the wire ships DER as hex — the codebase hand-rolls hex).
fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod permanent_refusals {
    use super::ChannelError;

    fn server(status: u16, code: &str) -> ChannelError {
        ChannelError::Server {
            status,
            code: code.to_string(),
            message: "m".to_string(),
        }
    }

    /// The table `permanent_refusal` decides (`SIGNOFF-REPAIR.4.4.10.2`): only a
    /// refusal of the event's BYTES is permanent; every answer a reconcile cures
    /// stays a channel loss.
    #[test]
    fn only_a_refusal_of_the_bytes_is_permanent() {
        for (status, code) in [
            (400, "unrepresentable_input"),
            (400, "unknown"),
            (413, "unknown"),
            (422, "unknown"),
        ] {
            assert!(
                server(status, code).permanent_refusal().is_some(),
                "{status} {code} is permanent"
            );
        }
        for (status, code) in [
            (400, "protocol_incompatible"),
            (401, "unauthorized"),
            (403, "unauthorized"),
            (404, "unknown_node"),
            (409, "version_conflict"),
            (500, "dependency_unavailable"),
            (503, "unknown"),
        ] {
            assert!(
                server(status, code).permanent_refusal().is_none(),
                "{status} {code} is cured by a reconcile"
            );
        }
        assert!(ChannelError::NotAuthenticated.permanent_refusal().is_none());
        assert_eq!(
            server(400, "unrepresentable_input").permanent_refusal(),
            Some(("unrepresentable_input", "m")),
            "the code and message travel with it"
        );
    }
}

#[cfg(test)]
mod rotation_clock {
    use super::{rotation_due, UtcTimestamp, ROTATE_REMAINING_SECS};

    /// The workload leaf's life (ADR-007), so the arithmetic below reads
    /// against a real certificate rather than invented numbers.
    const LEAF_TTL_SECS: i64 = 600;

    /// `SIGNOFF-REPAIR.3.4.3.1.3` — REPRODUCED, with the clock driven.
    ///
    /// `.3.4.3.1` opened this as arithmetic on a source reading and forbade
    /// writing it up as a field failure until a control drove a skewed clock at
    /// it. This is that control. A certificate is issued at server-time 0 and
    /// expires at 600; rotation should fire from server-time 300 onward.
    #[test]
    fn a_node_clock_behind_the_server_rotates_only_after_the_certificate_expired() {
        let issued = 1_000_000i64;
        let not_after = issued + LEAF_TTL_SECS;
        let skew = 600i64; // this node is 600 s BEHIND the server

        // THE DEFECT, uncorrected: the node compares against its own clock,
        // which reads `skew` seconds earlier than the server's.
        let uncorrected = |real_server_time: i64| rotation_due(not_after, real_server_time - skew);
        // At the moment rotation is due, the node does not rotate.
        assert!(
            !uncorrected(not_after - ROTATE_REMAINING_SECS),
            "uncorrected: the node does not rotate when it should"
        );
        // It still does not rotate one second before the certificate expires.
        assert!(
            !uncorrected(not_after - 1),
            "uncorrected: the node still does not rotate with 1 s of validity left"
        );
        // It only decides to rotate once the certificate has ALREADY expired —
        // by `skew - ROTATE_REMAINING_SECS` seconds, here a full 300 s of dead
        // channel before it even tries.
        assert!(
            !uncorrected(not_after + (skew - ROTATE_REMAINING_SECS) - 1),
            "uncorrected: still not rotating, and the certificate expired \
             {} s ago",
            skew - ROTATE_REMAINING_SECS - 1
        );
        assert!(
            uncorrected(not_after + (skew - ROTATE_REMAINING_SECS)),
            "uncorrected: rotation finally fires — after expiry"
        );

        // THE REPAIR: the same node, evaluating in the server's terms.
        let corrected = |real_server_time: i64| rotation_due(not_after, real_server_time);
        assert!(
            !corrected(not_after - ROTATE_REMAINING_SECS - 1),
            "corrected: not yet due one second before the window opens"
        );
        assert!(
            corrected(not_after - ROTATE_REMAINING_SECS),
            "corrected: rotation fires exactly when the window opens, with \
             {ROTATE_REMAINING_SECS} s of validity still in hand"
        );
    }

    /// The other direction, asserted so the correction is a SHIFT rather than a
    /// blanket "always rotate": a node whose clock runs AHEAD rotates early
    /// without the correction, and on time with it. Early is harmless, which is
    /// why this direction was never the defect — but it must not stay wrong.
    #[test]
    fn a_node_clock_ahead_of_the_server_stops_rotating_early() {
        let not_after = 1_000_600i64;
        let skew = 600i64; // AHEAD: the node's clock reads later than the server's
        let long_before_due = not_after - ROTATE_REMAINING_SECS - 400;

        assert!(
            rotation_due(not_after, long_before_due + skew),
            "uncorrected: an early rotation, 400 s before the window opens"
        );
        assert!(
            !rotation_due(not_after, long_before_due),
            "corrected: not due yet, because it genuinely is not"
        );
    }

    /// The WIRING, not just the decision: `cert_expires_soon()` must actually
    /// apply the stored offset. Without this the pure-function controls above
    /// would still pass while the real check compared against the local clock.
    #[test]
    fn cert_expires_soon_applies_the_stored_offset() {
        use rcgen::{CertificateParams, KeyPair};

        // A real leaf whose validity ends 400 s from now — OUTSIDE the 300 s
        // rotation window, so an uncorrected node says "not yet".
        let key = KeyPair::generate().expect("key");
        let mut params = CertificateParams::new(vec!["host-a".to_string()]).expect("params");
        let seconds = UtcTimestamp::now().unix_millis().div_euclid(1_000);
        let now = time::OffsetDateTime::from_unix_timestamp(seconds).expect("representable");
        params.not_before = now - time::Duration::seconds(200);
        params.not_after = now + time::Duration::seconds(400);
        let cert = params.self_signed(&key).expect("self-sign");

        let channel = super::NodeChannel::new(
            "http://127.0.0.1:1",
            "nod_00000000-0000-7000-8000-000000000001".to_string(),
            cert.der().to_vec(),
            key,
        );
        assert!(
            !channel.cert_expires_soon(),
            "400 s of validity left and no skew: not due"
        );

        // Now say the SERVER's clock reads 200 s later than ours — this node is
        // behind. In the server's terms only 200 s of validity remain, which is
        // inside the window, so rotation IS due.
        *channel
            .clock_offset_ms
            .lock()
            .expect("the clock-offset lock is not poisoned") = 200_000;
        assert!(
            channel.cert_expires_soon(),
            "the stored offset must reach the rotation decision"
        );
    }

    /// With no skew the decision is unchanged, so the correction cannot be
    /// satisfied by moving the boundary.
    #[test]
    fn the_window_boundary_is_unchanged_without_skew() {
        let not_after = 1_000_600i64;
        assert!(!rotation_due(
            not_after,
            not_after - ROTATE_REMAINING_SECS - 1
        ));
        assert!(rotation_due(not_after, not_after - ROTATE_REMAINING_SECS));
        assert!(rotation_due(not_after, not_after));
        assert!(rotation_due(not_after, not_after + 1));
    }
}

/// `SIGNOFF-REPAIR.4.2.7` — the hex decoder's contract is its SIGNATURE: it
/// returns `Result`, so every input it is given must produce a value or an
/// error, and never a panic.
///
/// The superseded body indexed `&s[i..i + 2]` on a `&str`. `str` indexes by
/// BYTE, and Rust panics on a slice that does not land on a UTF-8 character
/// boundary — so `"a\u{e9}b"`, four bytes and therefore an EVEN length that
/// clears the odd-length guard, aborted the node instead of returning `Err`.
///
/// ⚠️ The trust boundary is what decides the severity, and it is stated rather
/// than inflated: this string arrives in the SERVER's rotate response body
/// (`channel.rs`'s `rotate`), so reaching it needs a malicious or faulty
/// control plane, not a network attacker. It is the same question `.4.1.2.1`
/// answered in the other direction — how much the server trusts a caller's
/// `i64` — asked of how much the node trusts the control plane. A node that
/// aborts on a malformed response cannot report, retry, or journal anything.
#[cfg(test)]
mod hex_decoding {
    use super::from_hex;

    /// The exact byte layout that panics, spelled out because "non-ASCII" is
    /// not the condition — an EVEN byte length whose midpoint splits a
    /// multi-byte character is.
    #[test]
    fn a_multi_byte_character_across_the_split_returns_an_error() {
        let input = "a\u{e9}b"; // 'a' | 0xC3 0xA9 | 'b' — 4 bytes, so the odd-length guard passes
        assert_eq!(
            input.len(),
            4,
            "an even BYTE length reaches the decode loop"
        );
        assert!(
            !input.is_char_boundary(2),
            "and the first chunk's end splits the two-byte character"
        );
        assert!(
            from_hex(input).is_err(),
            "the decoder must return its typed error, not abort the process"
        );
    }

    /// The boundary happens to fall correctly here, so this one already
    /// returned `Err` — kept so the control covers the case the repair must
    /// NOT change, not only the one it fixes.
    #[test]
    fn a_multi_byte_character_on_the_split_still_returns_an_error() {
        assert!(from_hex("\u{e9}\u{e9}").is_err());
    }

    /// Every other refusal the signature promises, and the success case, so
    /// the repair is not a decoder that simply refuses everything.
    #[test]
    fn the_ordinary_contract_is_unchanged() {
        assert_eq!(from_hex("00ff10"), Ok(vec![0x00, 0xff, 0x10]));
        assert_eq!(from_hex(""), Ok(vec![]));
        assert!(from_hex("abc").is_err(), "odd length");
        assert!(from_hex("zz").is_err(), "non-hex digit");
        assert!(from_hex("0g").is_err(), "one non-hex digit");
        // The whole 0x80..=0xFF range arrives as a continuation or lead byte
        // and must refuse rather than index into the middle of a character.
        for c in ['\u{80}', '\u{ff}', '\u{100}', '\u{10000}'] {
            let s = format!("a{c}b");
            assert!(
                from_hex(&s).is_err() || s.len() % 2 == 1,
                "refused or odd-length, never a panic: {s:?}"
            );
        }
    }
}

/// `SIGNOFF-REPAIR.4.2.8` — the fencing token and the lease epoch are ONE fact,
/// and a reader can never observe half of one generation beside half of another.
///
/// These were two `Arc<Mutex<_>>` fields. The WRITE held both locks together, so
/// two handshakes could not interleave with each other — which is exactly why
/// this looked safe. But every fenced request READ them through two separate
/// acquisitions (`current_fencing_token()?` then `current_lease_epoch()?`), and
/// a handshake completing in the gap yielded a request carrying generation N's
/// token with generation N+1's epoch.
///
/// ⚠️ The bound, stated rather than inflated: the server refuses that pair,
/// because no lease row matches both. So the cost was a spurious `401` and a
/// reconnect — an availability defect, not a fencing bypass. It is repaired
/// because a request that cannot succeed should not be constructible, not
/// because it was dangerous.
///
/// ⭐ The repair makes the mixed state **unrepresentable**, so after it no
/// fixture can construct one — `docs/knowledge/proving-a-race-is-closed.md`'s
/// case where atomicity, not ordering, is what changed. The control below is
/// therefore an INVARIANT control, and its discriminating power is recorded by
/// running it against the superseded two-lock design, where it fails.
#[cfg(test)]
mod lease_generation {
    use super::*;

    /// Each generation is self-describing: generation `n` has token `fnc_n` and
    /// epoch `n`, so any pair a reader observes can be checked against itself
    /// with no bookkeeping and no sampling of which generation "should" be live.
    fn channel() -> NodeChannel {
        NodeChannel::new(
            "http://127.0.0.1:1".to_string(),
            "nod_00000000-0000-7000-8000-000000000428".to_string(),
            Vec::new(),
            rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a test key"),
        )
    }

    #[test]
    fn a_reader_never_observes_two_generations_at_once() {
        let channel = channel();
        channel.install_lease_for_test("fnc_0".to_string(), 0);

        const GENERATIONS: i64 = 20_000;
        let writer = {
            let channel = channel.clone();
            std::thread::spawn(move || {
                for n in 1..=GENERATIONS {
                    channel.install_lease_for_test(format!("fnc_{n}"), n);
                }
            })
        };

        // Two readers, so the check does not depend on one thread's scheduling.
        let readers: Vec<_> = (0..2)
            .map(|_| {
                let channel = channel.clone();
                std::thread::spawn(move || {
                    let mut seen = 0usize;
                    let mut torn = Vec::new();
                    for _ in 0..GENERATIONS {
                        let (token, epoch) = channel.current_lease().expect("a lease is installed");
                        seen += 1;
                        if token != format!("fnc_{epoch}") {
                            torn.push((token, epoch));
                        }
                    }
                    (seen, torn)
                })
            })
            .collect();

        writer.join().expect("the writer thread");
        let mut observed = 0usize;
        let mut torn: Vec<(String, i64)> = Vec::new();
        for reader in readers {
            let (seen, mut t) = reader.join().expect("a reader thread");
            observed += seen;
            torn.append(&mut t);
        }

        assert!(
            observed >= GENERATIONS as usize,
            "the readers really ran: {observed} observations"
        );
        assert!(
            torn.is_empty(),
            "a reader observed a token and an epoch from DIFFERENT generations — \
             the pair is one fact and must be read in one acquisition; {} torn \
             of {observed}, first: {:?}",
            torn.len(),
            torn.first()
        );
    }

    /// The other half of the contract, so the repair is not "reads always fail":
    /// with no handshake yet, reading the pair is the typed refusal, and after
    /// one it is exactly what was installed.
    #[test]
    fn the_pair_is_absent_before_a_handshake_and_exact_after_one() {
        let channel = channel();
        assert!(matches!(
            channel.handshake_channel_version(),
            Err(ChannelError::NotAuthenticated)
        ));
        assert!(
            matches!(channel.current_lease(), Err(ChannelError::NotAuthenticated)),
            "no lease yet is the typed refusal, not a default"
        );
        channel.install_lease_for_test("fnc_7".to_string(), 7);
        assert_eq!(channel.handshake_channel_version().unwrap(), None);
        assert_eq!(
            channel.current_lease().expect("installed"),
            ("fnc_7".to_string(), 7)
        );
    }
}

/// `SIGNOFF-REPAIR.4.2.9` — a rotated identity is PERSISTED, not only held in
/// memory.
///
/// `handshake` rotates on its own when the workload leaf is within
/// `ROTATE_REMAINING_SECS` of expiry, and `install_identity` used to write only
/// the in-memory value. Nothing wrote `cert.der`/`key.der` after enrollment —
/// `rb-node`'s `save_workload_identity` takes an *enroll response* and is called
/// exactly once, at enrollment.
///
/// ⚠️ **The bound, measured rather than asserted.** A restart usually RECOVERED:
/// the stale certificate loads, `cert_expires_soon()` is true (it is why the
/// node rotated in the first place), and the next handshake rotates again. The
/// failure is the node that stays DOWN until that certificate actually expires —
/// at most `ROTATE_REMAINING_SECS` later. `rotate` then refuses, because it
/// requires a usable certificate, and the node is permanently locked out and
/// needs an operator-issued enrollment token. That is `.4.1.1`'s lockout class
/// reached through a different door.
#[cfg(test)]
mod identity_persistence {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn key() -> rcgen::KeyPair {
        rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a test key")
    }

    fn channel_with(sink: Option<IdentitySink>) -> NodeChannel {
        let c = NodeChannel::new(
            "http://127.0.0.1:1".to_string(),
            "nod_00000000-0000-7000-8000-000000000429".to_string(),
            vec![0x01, 0x02],
            key(),
        );
        match sink {
            Some(s) => c.persisting_identity_with(s),
            None => c,
        }
    }

    /// Installing an identity hands the EXACT bytes to the sink, every time.
    #[test]
    fn every_installed_identity_reaches_the_sink() {
        let seen: Arc<Mutex<Vec<Vec<u8>>>> = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::new(AtomicUsize::new(0));
        let channel = {
            let seen = Arc::clone(&seen);
            let calls = Arc::clone(&calls);
            channel_with(Some(Arc::new(move |cert: &[u8], k: &rcgen::KeyPair| {
                calls.fetch_add(1, Ordering::SeqCst);
                // The KEY is serializable here too — a sink that only got the
                // certificate could not restore a usable identity.
                assert!(
                    !k.serialize_der().is_empty(),
                    "the sink receives a usable key"
                );
                seen.lock().expect("seen").push(cert.to_vec());
            })))
        };

        channel.install_identity(vec![0xAA, 0xBB], key());
        channel.install_identity(vec![0xCC, 0xDD], key());

        assert_eq!(calls.load(Ordering::SeqCst), 2, "one call per rotation");
        assert_eq!(
            *seen.lock().expect("seen"),
            vec![vec![0xAA, 0xBB], vec![0xCC, 0xDD]],
            "the sink receives each certificate verbatim and in order"
        );
    }

    /// ⛔ The sink is PERSIST-FIRST: when it runs, the in-memory identity is
    /// still the OLD one. A crash between the two therefore leaves the new
    /// identity on disk and the old in memory, which the next start corrects by
    /// loading the new one. The reverse order would strand a node that had
    /// rotated in memory and lost the record of it.
    #[test]
    fn the_sink_runs_before_the_in_memory_swap() {
        let during: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));
        let channel = {
            let during = Arc::clone(&during);
            let observed: Arc<Mutex<Option<Vec<u8>>>> = Arc::clone(&during);
            let cell: Arc<Mutex<Option<NodeChannel>>> = Arc::new(Mutex::new(None));
            let cell_for_sink = Arc::clone(&cell);
            let c = channel_with(Some(Arc::new(move |_c: &[u8], _k: &rcgen::KeyPair| {
                if let Some(ch) = cell_for_sink.lock().expect("cell").as_ref() {
                    *observed.lock().expect("observed") = ch
                        .identity
                        .lock()
                        .expect("identity")
                        .as_ref()
                        .map(|(cert, _)| cert.clone());
                }
            })));
            *cell.lock().expect("cell") = Some(c.clone());
            c
        };

        channel.install_identity(vec![0xFF], key());
        assert_eq!(
            *during.lock().expect("during"),
            Some(vec![0x01, 0x02]),
            "while the sink ran, memory still held the OLD certificate — the \
             persist-first order"
        );
    }

    /// And a channel with no sink still works: the sink is optional, so every
    /// existing caller (and every integration fixture) is unaffected.
    #[test]
    fn a_channel_without_a_sink_still_installs() {
        let channel = channel_with(None);
        channel.install_identity(vec![0x09], key());
        assert_eq!(
            channel
                .identity
                .lock()
                .expect("identity")
                .as_ref()
                .map(|(c, _)| c.clone()),
            Some(vec![0x09])
        );
    }
}

#[cfg(test)]
mod redirect_tests;
