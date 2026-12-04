//! A stub control plane a test node can REALLY reconcile against
//! (`SIGNOFF-REPAIR.4.4.4.2.1`).
//!
//! Every other node-crate control points its node at `http://127.0.0.1:1`, so no
//! test node could ever become `Schedulable`, and nothing a schedulable node does
//! — delivering a result, re-emitting a pending one — was visible below the live
//! server suites. This stub answers the three writes a reconcile and a delivery
//! make (`handshake`, `events`, `ack`) with the channel's OWN response types, so
//! the node's client parses exactly what it parses in production, and it records
//! every event it receives for the control to inspect. `poll` answers an empty
//! tail, so a control can drive `Worker::tick` (`SIGNOFF-REPAIR.4.4.5.2`).
//!
//! ⚠️ It is a stub, not a server. It verifies no certificate proof, keeps no
//! inbox, replays nothing and folds nothing; a control that needs any of those
//! belongs in the live suites. What it does check is the one credential a
//! delivery carries: an event or an acknowledgement under a fencing token the
//! stub never issued is refused, so a node cannot reach it without a handshake.

use reasonbraid_core::UtcTimestamp;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use reasonbraid_node::{
    AckResponse, ChannelVersionRange, EventReceipt, HandshakeResponse, HeartbeatResponse,
    KnownEvent, Node, NodeEnrollResponse, PollResponse, CHANNEL_VERSION,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// One-shot barrier after an actual HTTP request arrives. The handler's owned
/// guard signals barrier cleanup even if its client disconnects during the wait.
pub struct ResponseHold {
    arrived: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
    finished: tokio::sync::Semaphore,
}
impl ResponseHold {
    fn new() -> Self {
        Self {
            arrived: tokio::sync::Semaphore::new(0),
            release: tokio::sync::Semaphore::new(0),
            finished: tokio::sync::Semaphore::new(0),
        }
    }
    pub async fn arrived(&self) {
        self.arrived.acquire().await.expect("hold arrival").forget();
    }
    pub fn release(&self) {
        self.release.add_permits(1);
    }
    pub async fn finished(&self) {
        self.finished
            .acquire()
            .await
            .expect("held handler finished")
            .forget();
    }
}
struct HeldResponse(Arc<ResponseHold>);
impl Drop for HeldResponse {
    fn drop(&mut self) {
        self.0.finished.add_permits(1);
    }
}

/// The fencing token every handshake issues.
const STUB_TOKEN: &str = "stub-fencing-token";

/// One event the stub received, as the node sent it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReceivedEvent {
    pub channel_version: u32,
    pub event_id: String,
    pub operation_id: String,
    pub payload: Value,
}

struct Recorded {
    /// The epoch map every handshake and poll answers with. A response's map is
    /// the COMPLETE set of tenants the node may act for, and the node replaces
    /// its own with it, so a control that ticks must name its tenants here.
    revocation_epochs: BTreeMap<String, i64>,
    /// An event whose payload `content` holds this marker is refused the way the
    /// control plane refuses input it can never store (`SIGNOFF-REPAIR.4.4.10.2`):
    /// a PERMANENT `400 unrepresentable_input`, and nothing recorded.
    refuse_marker: Option<String>,
    handshakes: u32,
    events: Vec<ReceivedEvent>,
    serves: Option<ChannelVersionRange>,
    known_events: Vec<KnownEvent>,
    event_hold: Option<Arc<ResponseHold>>,
    poll_hold: Option<Arc<ResponseHold>>,
    cli_identity: Option<Value>,
    enrollments: u32,
    heartbeats: u32,
    enrollment_fingerprints: Vec<(String, String)>,
}

impl Default for Recorded {
    fn default() -> Self {
        Self {
            revocation_epochs: BTreeMap::new(),
            refuse_marker: None,
            handshakes: 0,
            events: Vec::new(),
            known_events: Vec::new(),
            event_hold: None,
            poll_hold: None,
            cli_identity: None,
            enrollments: 0,
            heartbeats: 0,
            enrollment_fingerprints: Vec::new(),
            serves: Some(ChannelVersionRange {
                min: CHANNEL_VERSION - 1,
                max: CHANNEL_VERSION,
            }),
        }
    }
}

/// A running stub; it stops when dropped.
pub struct StubControlPlane {
    base_url: String,
    recorded: Arc<Mutex<Recorded>>,
    server: tokio::task::JoinHandle<()>,
}

impl StubControlPlane {
    /// Synthetic CLI enrollment only: no token/proof/CA validation or real
    /// incarnation writer. Default fixtures issue no enrollment identity.
    pub async fn start_for_cli(revocation_epochs: BTreeMap<String, i64>, identity: Value) -> Self {
        Self::serve(Recorded {
            revocation_epochs,
            cli_identity: Some(identity),
            ..Recorded::default()
        })
        .await
    }

    pub fn cli_activity(&self) -> (u32, u32) {
        let recorded = self.recorded.lock().expect("not poisoned");
        (recorded.enrollments, recorded.heartbeats)
    }

    /// Replace only the synthetic response; this creates no real identity/lease.
    pub fn replace_cli_identity(&self, identity: Value) {
        self.recorded.lock().expect("not poisoned").cli_identity = Some(identity);
    }

    /// Hashes of supplied fixture strings, never one-time authorization proof.
    pub fn cli_enrollment_fingerprints(&self) -> Vec<(String, String)> {
        self.recorded
            .lock()
            .expect("not poisoned")
            .enrollment_fingerprints
            .clone()
    }

    /// Hold exactly the first event response after its actual envelope is
    /// recorded. Existing default/refusal behavior remains immediate.
    pub async fn start_holding_event_response(
        revocation_epochs: BTreeMap<String, i64>,
    ) -> (Self, Arc<ResponseHold>) {
        let hold = Arc::new(ResponseHold::new());
        let server = Self::serve(Recorded {
            revocation_epochs,
            event_hold: Some(hold.clone()),
            ..Recorded::default()
        })
        .await;
        (server, hold)
    }
    /// Hold exactly the first authenticated poll response after actual arrival.
    /// Other requests and existing default/event controls remain immediate.
    pub async fn start_holding_poll_response(
        revocation_epochs: BTreeMap<String, i64>,
    ) -> (Self, Arc<ResponseHold>) {
        let hold = Arc::new(ResponseHold::new());
        let server = Self::serve(Recorded {
            revocation_epochs,
            poll_hold: Some(hold.clone()),
            ..Recorded::default()
        })
        .await;
        (server, hold)
    }

    /// Bind a loopback port and serve until dropped, answering an EMPTY epoch map.
    pub async fn start() -> Self {
        Self::start_with_epochs(BTreeMap::new()).await
    }

    /// [`StubControlPlane::start`], answering `revocation_epochs` on every
    /// handshake and poll.
    pub async fn start_with_epochs(revocation_epochs: BTreeMap<String, i64>) -> Self {
        Self::serve(Recorded {
            revocation_epochs,
            ..Recorded::default()
        })
        .await
    }

    /// [`StubControlPlane::start_with_epochs`], refusing PERMANENTLY every event
    /// whose `content` holds `marker`.
    pub async fn start_refusing(revocation_epochs: BTreeMap<String, i64>, marker: &str) -> Self {
        Self::serve(Recorded {
            revocation_epochs,
            refuse_marker: Some(marker.to_string()),
            ..Recorded::default()
        })
        .await
    }

    async fn serve(recorded: Recorded) -> Self {
        let recorded = Arc::new(Mutex::new(recorded));
        let app = Router::new()
            .route("/v1/nodes/enroll", post(enroll))
            .route("/v1/nodes/heartbeat", post(heartbeat))
            .route("/v1/nodes/handshake", post(handshake))
            .route("/v1/nodes/events", post(events))
            .route("/v1/nodes/ack", post(ack))
            .route("/v1/nodes/poll", post(poll))
            .with_state(recorded.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind a loopback port");
        let base_url = format!("http://{}", listener.local_addr().expect("bound address"));
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.expect("the stub serves");
        });
        Self {
            base_url,
            recorded,
            server,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// How many handshakes the stub has answered.
    pub fn handshakes(&self) -> u32 {
        self.recorded.lock().expect("not poisoned").handshakes
    }

    /// Every event received, in arrival order.
    pub fn events(&self) -> Vec<ReceivedEvent> {
        self.recorded.lock().expect("not poisoned").events.clone()
    }

    /// Advertise compatibility on subsequent handshakes; changes no current lease.
    pub fn set_serves(&self, serves: Option<ChannelVersionRange>) {
        self.recorded.lock().expect("not poisoned").serves = serves;
    }

    /// A client-branch fixture for a receipt the peer already holds. This is not
    /// qualification of the real server's receipt/known-events query.
    pub fn remember_event(&self, operation_id: &str, event_id: &str) {
        self.recorded
            .lock()
            .expect("not poisoned")
            .known_events
            .push(KnownEvent {
                operation_id: operation_id.to_owned(),
                event_id: event_id.to_owned(),
            });
    }
}

/// A node journaling at `journal`, pointed at `stub` and RECONCILED against it,
/// so it is `Schedulable` and may dispatch (`SIGNOFF-REPAIR.4.4.4.2.2`: an
/// unschedulable node spends nothing). The reconcile replaces the journal's
/// epoch map with the stub's EMPTY one, so a control sets its epochs and server
/// time AFTER this returns.
pub async fn reconciled_node(stub: &StubControlPlane, journal: &Path) -> Node {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("keypair");
    let node = Node::open(
        journal,
        stub.base_url(),
        "nod_00000000-0000-7000-8000-000000000001".to_string(),
        vec![0x00, 0x01, 0x02],
        key,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("reconcile against the stub");
    node
}

impl Drop for StubControlPlane {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// A handshake with nothing to replay: no commands, no directives, no known
/// events, and the configured epoch map (EMPTY unless the control named one; a
/// control that never ticks sets its epochs on the journal AFTER reconciling,
/// which is when the gate reads them).
async fn handshake(State(recorded): State<Arc<Mutex<Recorded>>>) -> Json<HandshakeResponse> {
    let (revocation_epochs, serves, known_events) = {
        let mut recorded = recorded.lock().expect("not poisoned");
        recorded.handshakes += 1;
        (
            recorded.revocation_epochs.clone(),
            recorded.serves,
            recorded.known_events.clone(),
        )
    };
    let now = UtcTimestamp::now();
    Json(HandshakeResponse {
        channel_version: CHANNEL_VERSION,
        current_cursor: 0,
        replay: Vec::new(),
        directives: Vec::new(),
        known_events,
        fencing_token: STUB_TOKEN.to_string(),
        lease_expires_at: now.checked_add_millis(3_600_000).unwrap(),
        lease_epoch: 1,
        revocation_epochs,
        server_time: now,
        offers_pending: 0,
        serves,
        extensions: None,
    })
}

async fn enroll(
    State(recorded): State<Arc<Mutex<Recorded>>>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let mut recorded = recorded.lock().expect("not poisoned");
    let identity = recorded.cli_identity.clone().ok_or(StatusCode::FORBIDDEN)?;
    recorded.enrollments += 1;
    let fingerprint = |field: &str| {
        format!(
            "{:x}",
            Sha256::digest(
                body.get(field)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .as_bytes(),
            )
        )
    };
    recorded
        .enrollment_fingerprints
        .push((fingerprint("token_id"), fingerprint("nonce")));
    // Certificate material alone is not a current enrollment response. Keep
    // the same synthetic identity while supplying the strict public core.
    let field = |name: &str| {
        identity[name]
            .as_str()
            .map(str::to_owned)
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
    };
    let response = NodeEnrollResponse {
        node_id: body["node_id"]
            .as_str()
            .ok_or(StatusCode::BAD_REQUEST)?
            .to_owned(),
        host_id: "synthetic-cli-host".into(),
        cert_der: field("cert_der")?,
        key_der: field("key_der")?,
        cert_fingerprint: field("cert_fingerprint")?,
        cert_expires_at: UtcTimestamp::now().checked_add_millis(3_600_000).unwrap(),
        incarnation_id: None,
        extensions: None,
    };
    Ok(Json(
        serde_json::to_value(response).expect("typed fixture response"),
    ))
}

async fn heartbeat(
    State(recorded): State<Arc<Mutex<Recorded>>>,
    Json(body): Json<Value>,
) -> Result<Json<HeartbeatResponse>, StatusCode> {
    if !issued(&body) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    recorded.lock().expect("not poisoned").heartbeats += 1;
    Ok(Json(HeartbeatResponse {
        channel_version: CHANNEL_VERSION,
        fencing_token: STUB_TOKEN.into(),
        lease_expires_at: UtcTimestamp::now().checked_add_millis(3_600_000).unwrap(),
        extensions: None,
    }))
}

/// An empty delivery tail under the configured epoch map.
async fn poll(
    State(recorded): State<Arc<Mutex<Recorded>>>,
    Json(body): Json<Value>,
) -> Result<Json<PollResponse>, StatusCode> {
    if !issued(&body) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let (revocation_epochs, hold) = {
        let mut recorded = recorded.lock().expect("not poisoned");
        (
            recorded.revocation_epochs.clone(),
            recorded.poll_hold.take(),
        )
    };
    if let Some(hold) = hold {
        let waiting = HeldResponse(hold);
        waiting.0.arrived.add_permits(1);
        let _release = waiting
            .0
            .release
            .acquire()
            .await
            .expect("held poll release");
    }
    Ok(Json(PollResponse {
        channel_version: CHANNEL_VERSION,
        current_cursor: 0,
        commands: Vec::new(),
        revocation_epochs,
        server_time: UtcTimestamp::now(),
        extensions: None,
    }))
}

fn issued(body: &Value) -> bool {
    body["fencing_token"] == STUB_TOKEN
}

async fn events(
    State(recorded): State<Arc<Mutex<Recorded>>>,
    Json(body): Json<Value>,
) -> Result<Json<EventReceipt>, (StatusCode, Json<Value>)> {
    if !issued(&body) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "code": "unauthorized", "message": "fenced" })),
        ));
    }
    let marker = recorded.lock().expect("not poisoned").refuse_marker.clone();
    if let Some(marker) = marker {
        if body["payload"]["content"]
            .as_str()
            .is_some_and(|c| c.contains(&marker))
        {
            // The control plane's own answer (`SIGNOFF-REPAIR.4.4.10.1`).
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "code": "unrepresentable_input",
                    "message": "the input holds a character the store cannot represent",
                })),
            ));
        }
    }
    let event = ReceivedEvent {
        channel_version: body["channel_version"]
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or_default(),
        event_id: body["event_id"].as_str().unwrap_or_default().to_string(),
        operation_id: body["operation_id"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        payload: body["payload"].clone(),
    };
    let (accepted, version, hold) = {
        let mut recorded = recorded.lock().expect("not poisoned");
        let accepted = !recorded.events.iter().any(|e| e.event_id == event.event_id);
        let version = event.channel_version;
        recorded.events.push(event);
        (accepted, version, recorded.event_hold.take())
    };
    if let Some(hold) = hold {
        let waiting = HeldResponse(hold);
        waiting.0.arrived.add_permits(1);
        let _release = waiting
            .0
            .release
            .acquire()
            .await
            .expect("held event release");
    }
    Ok(Json(EventReceipt {
        channel_version: version,
        accepted,
        refused: None,
        extensions: None,
    }))
}

async fn ack(Json(body): Json<Value>) -> Result<Json<AckResponse>, StatusCode> {
    if !issued(&body) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(AckResponse {
        channel_version: CHANNEL_VERSION,
        acknowledged: body["ack_cursor"].as_i64().unwrap_or_default(),
        extensions: None,
    }))
}

/// A server that ACCEPTS every connection and never answers a byte
/// (`SIGNOFF-REPAIR.4.4.5.1`): the failure a timeout exists for. A refused
/// connection fails fast by itself; an accepted one that goes silent waits as
/// long as the client lets it. The accepted sockets are held open until the
/// server is dropped, so the silence is the server's and not a closed socket.
pub struct StalledServer {
    base_url: String,
    server: tokio::task::JoinHandle<()>,
}

impl StalledServer {
    pub async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind a loopback port");
        let base_url = format!("http://{}", listener.local_addr().expect("bound address"));
        let server = tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                held.push(socket);
            }
        });
        Self { base_url, server }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }
}

impl Drop for StalledServer {
    fn drop(&mut self) {
        self.server.abort();
    }
}
