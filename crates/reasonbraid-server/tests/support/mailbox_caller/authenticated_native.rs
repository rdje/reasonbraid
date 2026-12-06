//! Actual signed9 service and normal Worker; synthetic H/policy/provider only.
use super::*;
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    middleware::Next,
};
use reasonbraid_adapter::{
    AdapterCapabilities, CancellationStrength, FakeAdapter, PolicyInjectionMode, StatusLookupSpec,
};
use reasonbraid_core::{
    fixture::Fixture, AuthorityGrant, BudgetDimensions, GrantAction, GrantStatus, GrantSubject,
    MailboxCommandId, MailboxOutcome, TargetSelector,
};
use reasonbraid_node::{LocalBudget, MailboxWorkerConfig, MailboxWorkerProgress, Node, Worker};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
};
use std::time::Duration;
use time::{Duration as SignedDuration, OffsetDateTime, UtcOffset};

#[path = "authenticated_native/cli.rs"]
mod cli;
#[path = "authenticated_native/conversation.rs"]
mod conversation;
#[path = "authenticated_native/tls_peer.rs"]
mod tls_peer;

const INPUT: &str = "First authenticated mailbox input\r\né🦀";
const ANSWER: &str = "reasonbraid synthetic startup response";

fn fixture_timestamp(at: OffsetDateTime) -> UtcTimestamp {
    UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond())
        .expect("fixture timestamp is in range")
}

fn policy_expiry_wire(expiry: OffsetDateTime) -> String {
    expiry
        .to_offset(UtcOffset::UTC)
        .format(time::macros::format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:6]Z"
        ))
        .expect("UTC policy fixture expiry")
}

#[test]
fn signed_policy_expiry_fixture_keeps_six_decimal_places() {
    let at = time::macros::datetime!(2026-12-06 02:00:00 +01:30);
    assert_eq!(policy_expiry_wire(at), "2026-12-06T00:30:00.000000Z");
    let at = at.replace_nanosecond(123_456_789).unwrap();
    assert_eq!(policy_expiry_wire(at), "2026-12-06T00:30:00.123456Z");
}

fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

fn private_json(path: &Path, value: &Value) {
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    use std::io::Write;
    file.write_all(&serde_json::to_vec(value).unwrap()).unwrap();
    file.sync_all().unwrap();
}

fn attempt_limits() -> Value {
    json!({"calls":2,"input_tokens":20,"output_tokens":4096,"wall_clock_seconds":80})
}
fn root_limits() -> Value {
    json!({"calls":6,"input_tokens":60,"output_tokens":12288,"wall_clock_seconds":240})
}

struct SourceGate {
    node: String,
    provider: PathBuf,
    observed: AtomicUsize,
    report_observer: Mutex<Option<Arc<cli::ReportLoss>>>,
    startup_observer: Mutex<Option<Arc<cli::StartupGate>>>,
    empty_observer: Mutex<Option<Arc<cli::EmptyObserver>>>,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
type Gates = Arc<Mutex<Vec<Arc<SourceGate>>>>;

// Original bytes always reach the real authentication/current-admission handler.
// An explicitly selected report-loss control may withhold its first committed
// response; it cannot fabricate permission or completion. Source gates only observe.
#[cfg(test)]
async fn observe_source(
    State(gates): State<Gates>,
    request: Request,
    next: Next,
) -> axum::response::Response {
    let startup = request.uri().path() == "/v1/nodes/startup-declaration";
    if !startup && request.uri().path() != "/v1/nodes/mailbox" {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, reasonbraid_node::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES)
        .await
        .unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    let selected = if startup
        || matches!(
            value["operation"]["kind"].as_str(),
            Some("check_start" | "report" | "claim")
        ) {
        gates
            .lock()
            .unwrap()
            .iter()
            .find(|gate| value["node_id"] == gate.node)
            .cloned()
    } else {
        None
    };
    if let Some(gate) = selected
        .as_ref()
        .filter(|_| value["operation"]["kind"] == "check_start")
    {
        let count = std::fs::read_dir(&gate.provider)
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .path()
                    .join("request.json")
                    .is_file()
            })
            .count();
        if count > gate.observed.load(Ordering::SeqCst) {
            gate.observed.store(count, Ordering::SeqCst);
            gate.arrived.notify_one();
            gate.release.notified().await;
        }
    }
    let response = next
        .run(Request::from_parts(parts, Body::from(bytes)))
        .await;
    if startup {
        let observer = selected.and_then(|gate| gate.startup_observer.lock().unwrap().clone());
        if let Some(observer) = observer {
            return observer.observe(response).await;
        }
        return response;
    }
    if value["operation"]["kind"] == "claim" {
        let observer = selected
            .as_ref()
            .and_then(|gate| gate.empty_observer.lock().unwrap().clone());
        if let Some(observer) = observer {
            return observer.observe(&value, response).await;
        }
    }
    if value["operation"]["kind"] == "report" {
        let observer = selected.and_then(|gate| gate.report_observer.lock().unwrap().clone());
        if let Some(observer) = observer {
            return observer.observe(&value, response).await;
        }
    }
    response
}

struct ObservedServer(Option<TestServer>);
impl std::ops::Deref for ObservedServer {
    type Target = TestServer;
    fn deref(&self) -> &TestServer {
        self.0.as_ref().unwrap()
    }
}
impl ObservedServer {
    async fn start(pool: &PgPool, gates: Gates) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let ca = Arc::new(ensure_server_ca(pool).await.unwrap());
        let router = api_router(pool.clone())
            .merge(node_router(pool.clone(), ca))
            .layer(axum::middleware::from_fn_with_state(gates, observe_source));
        let handle = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        Self(Some(TestServer { addr, handle }))
    }
    async fn finish(mut self) {
        let server = self.0.take().unwrap();
        server.handle.abort();
        assert!(server.handle.await.unwrap_err().is_cancelled());
    }
}
impl Drop for ObservedServer {
    fn drop(&mut self) {
        if let Some(server) = self.0.take() {
            server.handle.abort();
        }
    }
}

async fn grant_and_policy(
    pool: &PgPool,
    client: &reqwest::Client,
    server: &TestServer,
    tenant: &str,
    owner: &str,
    role: &str,
) {
    // Explicit synthetic preexisting enrollment parent only. Public operator/
    // human grant issuance below cannot widen a normal default boundary.
    let boundary: String = sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=CASE WHEN permitted_actions @> jsonb_build_array('message_handle') THEN permitted_actions ELSE permitted_actions || jsonb_build_array('message_handle') END WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(pool).await.unwrap();
    let now = OffsetDateTime::now_utc();
    use reasonbraid_server::site_authority as site;
    let reason = site::Reason::new("explicit Native mailbox issuer capability").unwrap();
    let scope = site::Scope {
        actions: vec![site::Action::MailboxHandleGrantIssue],
        valid_from: fixture_timestamp(now - SignedDuration::minutes(1)),
        expires_at: fixture_timestamp(now + SignedDuration::minutes(20)),
    };
    let root = site::issue_boundary(pool, &scope, &reason).await.unwrap();
    let cap = site::issue_grant(
        pool,
        root.result["boundary_id"].as_str().unwrap(),
        &GrantSubject::Human(owner.parse().unwrap()),
        &scope,
        &reason,
    )
    .await
    .unwrap();
    assert_eq!(cap.result["boundary_id"], root.result["boundary_id"]);
    let request = json!({"tenant_id":tenant,"recipient_role":role,
        "request_id":reasonbraid_core::EventId::new(),
        "requested_expires_at":policy_expiry_wire(now + SignedDuration::minutes(15)),
        "reason":"explicit Native mailbox Handle request"});
    let endpoint = format!("{}/v1/admin/mailbox/handle-grants", server.base_url());
    let response = client
        .post(&endpoint)
        .header(PRINCIPAL_HEADER, owner)
        .json(&request)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let admission = response
        .headers()
        .get("x-reasonbraid-authorization")
        .map(|value| value.to_str().unwrap().to_owned());
    let audit = response
        .headers()
        .get("x-reasonbraid-site-audit")
        .map(|value| value.to_str().unwrap().to_owned());
    let issued: Value = response.json().await.unwrap();
    assert_eq!(status, 201, "actual public Handle issuance: {issued}");
    assert_eq!(issued["outcome"], "issued");
    let grant: AuthorityGrant = serde_json::from_value(issued["grant"].clone()).unwrap();
    assert_eq!(grant.boundary_id, boundary);
    assert_eq!(grant.tenant_id.to_string(), tenant);
    assert_eq!(grant.issuer.to_string(), owner);
    assert_eq!(grant.subject, GrantSubject::Role(role.parse().unwrap()));
    assert_eq!(grant.actions, vec![GrantAction::MessageHandle]);
    assert_eq!(grant.selector, TargetSelector::TenantWide);
    assert_eq!(grant.status, GrantStatus::Active);
    assert!(!grant.delegable);
    assert_eq!(
        grant.expires_at,
        request["requested_expires_at"]
            .as_str()
            .unwrap()
            .parse::<reasonbraid_core::UtcTimestamp>()
            .unwrap()
    );
    let committed: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM authority_grants g JOIN administrative_effects e ON e.tenant_id=g.tenant_id AND e.record_id=$3 JOIN site_audit s ON s.audit_id=$4 WHERE g.tenant_id=$1 AND g.grant_id=$2 AND g.valid_from=e.effected_at AND g.valid_from=s.decided_at AND e.outcome->>'kind'='applied' AND s.outcome='applied')")
        .bind(tenant).bind(&grant.grant_id).bind(admission.unwrap()).bind(audit.unwrap())
        .fetch_one(pool).await.unwrap();
    assert!(
        committed,
        "public receipts name the committed grant/effect/root audit"
    );
    let response = client
        .post(&endpoint)
        .header(PRINCIPAL_HEADER, owner)
        .json(&request)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let existing: Value = response.json().await.unwrap();
    assert_eq!(status, 200, "actual public grant replay: {existing}");
    assert_eq!(existing["outcome"], "existing");
    assert_eq!(
        existing["grant"], issued["grant"],
        "same grant and finite window"
    );
    let response = client
        .post(format!("{}/v1/admin/mailbox/policies", server.base_url()))
        .header(PRINCIPAL_HEADER, owner)
        .json(
            &json!({"tenant_id":tenant,"recipient_role":role,"expected_version":null,
            "reason":"explicit authenticated Native fixture",
            "config":{"enabled":true,"total_dimensions":{"calls":12,"input_tokens":120,
                "output_tokens":24576,"wall_clock_seconds":480},
                "per_attempt":attempt_limits(),"per_root":root_limits(),
                "max_reply_depth":2,"max_concurrent":1,
                "expires_at":policy_expiry_wire(now + SignedDuration::minutes(15))}}),
        )
        .send()
        .await
        .unwrap();
    let status = response.status();
    let value: Value = response.json().await.unwrap();
    assert_eq!(status, 201, "actual policy: {value}");
}

// Protected inputs and synthetic TLS custody shared by library and shipped CLI.
// This creates no Node, workload identity or Worker.
struct NativeInputs {
    fixture: Fixture,
    tls: tls_peer::TlsPeer,
    gate: Arc<SourceGate>,
}
impl NativeInputs {
    fn start(
        gates: &Gates,
        tenant: &str,
        role: &str,
        sender: &str,
        response: &'static str,
    ) -> Self {
        let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
            .expect("explicit mailbox artifact");
        let assets =
            std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS").expect("explicit pinned assets");
        let mut fixture = Fixture::create("mailbox-authenticated-native", "peer").unwrap();
        fixture.retain();
        std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        for name in ["runtime-attempts", "provider-attempts", "credentials"] {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(fixture.join(name))
                .unwrap();
        }
        let base = relative(fixture.path());
        let tls = tls_peer::TlsPeer::start(fixture.path(), response);
        private_json(
            &fixture.join("credentials/key.json"),
            &json!({"version":"v1","kind":"api-key","value":"synthetic-mailbox-only"}),
        );
        let profile = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1";
        private_json(
            &fixture.join("runtime.json"),
            &json!({"version":1,"profile":profile,
            "assets":assets,"attempts":format!("{base}/runtime-attempts")}),
        );
        private_json(
            &fixture.join("provider.json"),
            &json!({"version":1,"profile":profile,
            "endpoint":"https://provider.example.invalid/v1/responses","model":"reasonbraid-probe-model",
            "credential":{"path":format!("{base}/credentials/key.json"),"version":"v1"},
            "attempts":format!("{base}/provider-attempts"),"tls":{"minimum":"1.3","trust":"system"}}),
        );
        private_json(
            &fixture.join("startup.json"),
            &json!({"version":1,"profile":"darwin_arm64_serial_mailbox",
            "runtime_profile":format!("{base}/runtime.json"),"provider_profile":format!("{base}/provider.json"),
            "artifacts":artifacts,"certificate":format!("{base}/certificate.pem"),"host_control_port":4312,
            "fixture_port":tls.port(),"startup_lifetime_ms":30000,"call_lifetime_ms":15000}),
        );
        private_json(
            &fixture.join("policy.json"),
            &json!({"version":1,"enabled":true,"disclose_full_input":true,
            "tenant_id":tenant,"recipient_role":role,"allowed_senders":[sender],"allowed_kinds":["question","reply"],
            "runtime_profile":format!("{base}/runtime.json"),"provider_profile":format!("{base}/provider.json"),
            "max_input_bytes":65536,"max_answer_bytes":65536,"limits":{"per_attempt":attempt_limits(),
                "per_root":root_limits(),"max_reply_depth":2,"max_concurrent":1,
                "issued_at":fixture_timestamp(OffsetDateTime::now_utc() - SignedDuration::minutes(1)),
                "expires_at":fixture_timestamp(OffsetDateTime::now_utc() + SignedDuration::minutes(15))}}),
        );
        private_json(
            &fixture.join("worker.json"),
            &json!({"version":1,"policy":format!("{base}/policy.json"),
            "startup_profile":format!("{base}/startup.json"),"max_calls":2,
            "call_maximum":{"calls":1,"input_tokens":10,"output_tokens":2048,"wall_clock_seconds":30,
                "request_bytes":reasonbraid_node::MAX_MAILBOX_SOURCE_REQUEST_BYTES,"response_bytes":2097152}}),
        );
        let gate = Arc::new(SourceGate {
            node: role.into(),
            provider: fixture.join("provider-attempts"),
            observed: AtomicUsize::new(0),
            report_observer: Mutex::new(None),
            startup_observer: Mutex::new(None),
            empty_observer: Mutex::new(None),
            arrived: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
        });
        gates.lock().unwrap().push(gate.clone());
        Self { fixture, tls, gate }
    }
}

struct NativePeer {
    tenant: TenantId,
    sender: String,
    worker: Worker<FakeAdapter>,
    node: Node,
    tls: tls_peer::TlsPeer,
    _fixture: Fixture,
    gate: Arc<SourceGate>,
}

impl NativePeer {
    async fn start(
        pool: &PgPool,
        server: &TestServer,
        gates: &Gates,
        tenant: &str,
        role: &str,
        sender: &str,
        response: &'static str,
    ) -> Self {
        let NativeInputs { fixture, tls, gate } =
            NativeInputs::start(gates, tenant, role, sender, response);
        let base = relative(fixture.path());
        let (cert, key) = seed_node_in_tenant(pool, tenant, role).await;
        let node = Node::open(
            fixture.join("node.db"),
            server.base_url(),
            role.into(),
            cert,
            key_from_der(&key),
        )
        .await
        .unwrap();
        node.reconcile().await.unwrap();
        assert_eq!(node.channel().handshake_channel_version().unwrap(), Some(9));
        let adapter = FakeAdapter::new(
            vec![],
            StatusLookupSpec::Unsupported,
            AdapterCapabilities {
                streaming: false,
                cancellation: CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: false,
                tool_support: false,
                policy_injection: PolicyInjectionMode::None,
            },
        );
        let worker = Worker::new_mailbox(
            node.clone(),
            adapter,
            LocalBudget::new(BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(1),
                output_tokens: Some(1),
                wall_clock_seconds: Some(1),
            }),
            Duration::from_millis(5),
            MailboxWorkerConfig::hold_file(&format!("{base}/worker.json")).unwrap(),
        );
        Self {
            tenant: tenant.parse().unwrap(),
            sender: sender.into(),
            worker,
            node,
            tls,
            _fixture: fixture,
            gate,
        }
    }

    async fn complete(&mut self, marker: &str) {
        let mut tick = Box::pin(self.worker.tick());
        tokio::time::timeout(Duration::from_secs(35), async {
            tokio::select! { _=self.gate.arrived.notified()=>{}, result=&mut tick=>panic!("actual source gate required: {result:?}") }
        }).await.unwrap();
        assert_eq!(self.gate.observed.load(Ordering::SeqCst), 1);
        let requests: Vec<_> = std::fs::read_dir(&self.gate.provider)
            .unwrap()
            .map(|entry| entry.unwrap().path().join("request.json"))
            .filter(|path| path.is_file())
            .collect();
        assert_eq!(requests.len(), 1);
        let raw = std::fs::read(&requests[0]).unwrap();
        let request: Value = serde_json::from_slice(&raw).unwrap();
        assert!(
            request.to_string().contains(marker),
            "actual original input marker"
        );
        self.tls.arm(&raw).await;
        self.gate.release.notify_one();
        tokio::select! { _=self.tls.arrived()=>{}, result=&mut tick=>panic!("actual TLS POST required: {result:?}") }
        self.tls.release();
        let (stopped, result) = tokio::join!(self.tls.finish(), tick);
        assert_eq!(stopped["state"]["responses_written"], 1);
        result.unwrap();
        assert_eq!(
            self.worker.mailbox_progress().await,
            Some(MailboxWorkerProgress::Retired)
        );
        assert!(self
            .node
            .journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .is_none());
    }
}

struct Accepted {
    reply: String,
    saved: reasonbraid_node::MailboxSavedReport,
}

struct JournalPeer<'a> {
    journal: &'a reasonbraid_node::Journal,
    tenant: TenantId,
    role: &'a str,
    sender: &'a str,
}

async fn accepted_answer(
    pool: &PgPool,
    peer: &NativePeer,
    input: &str,
    root: &str,
    expected: &str,
) -> Accepted {
    let accepted = accepted_journal_answer(
        pool,
        JournalPeer {
            journal: peer.node.journal(),
            tenant: peer.tenant,
            role: peer.node.node_id(),
            sender: &peer.sender,
        },
        input,
        root,
        expected,
    )
    .await;
    assert!(peer
        .node
        .pending_mailbox_host(accepted.saved.report.command_id)
        .await
        .is_none());
    accepted
}

async fn accepted_journal_answer(
    pool: &PgPool,
    peer: JournalPeer<'_>,
    input: &str,
    root: &str,
    expected: &str,
) -> Accepted {
    let tenant = peer.tenant.to_string();
    let command: String = sqlx::query_scalar(
        "SELECT command_id FROM mailbox_commands WHERE tenant_id=$1 AND input_message_id=$2",
    )
    .bind(&tenant)
    .bind(input)
    .fetch_one(pool)
    .await
    .unwrap();
    let command: MailboxCommandId = command.parse().unwrap();
    let saved = peer.journal.mailbox_report(command).await.unwrap().unwrap();
    match &saved.report.outcome {
        MailboxOutcome::Answer { body } => assert_eq!(body.as_str(), expected),
        other => panic!("actual known answer required: {other:?}"),
    }
    let usage = saved.report.usage.as_ref().unwrap();
    assert_eq!(
        (usage.calls, usage.input_tokens, usage.output_tokens),
        (Some(1), Some(1), Some(1))
    );
    assert_eq!(usage.wall_clock_seconds, None);
    assert!(peer
        .journal
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_some());
    let local = peer
        .journal
        .mailbox_local_root(
            peer.tenant,
            peer.role.parse().unwrap(),
            &reasonbraid_core::MailboxMessageRef::new(root).unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        local.held.dimensions(),
        BudgetDimensions {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(80)
        }
    );
    // The synthetic receipt measures no wall time. Its original wall hold
    // remains conservative; only the measured dimensions become local charges.
    assert_eq!(
        local.charged.dimensions(),
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(1),
            output_tokens: Some(1),
            wall_clock_seconds: Some(0)
        }
    );
    assert_eq!((local.slots, local.admissions), (0, 1));
    let result: (String,String,Value,String) = sqlx::query_as("SELECT r.completion_status,r.reply_message_id,a.charged_dimensions,m.body FROM mailbox_report_receipts r JOIN mailbox_command_accounting a USING(tenant_id,command_id) JOIN role_messages m ON m.message_id=r.reply_message_id WHERE r.tenant_id=$1 AND r.event_id=$2")
        .bind(&tenant).bind(saved.event_id.to_string()).fetch_one(pool).await.unwrap();
    assert_eq!(result.0, "answered");
    assert_eq!(
        result.2,
        json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":80})
    );
    assert_eq!(result.3, expected);
    let reply: (String,String,String) = sqlx::query_as("SELECT sender_id,recipient_role,reply_to FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
        .bind(&tenant).bind(&result.1).fetch_one(pool).await.unwrap();
    assert_eq!(reply, (peer.role.into(), peer.sender.into(), input.into()));
    assert!(sqlx::query_scalar::<_,bool>("SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
        .bind(&tenant).bind(input).fetch_one(pool).await.unwrap());
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM mailbox_answers WHERE tenant_id=$1 AND input_message_id=$2"
        )
        .bind(&tenant)
        .bind(input)
        .fetch_one(pool)
        .await
        .unwrap(),
        1
    );
    Accepted {
        reply: result.1,
        saved,
    }
}

#[tokio::test]
#[ignore = "explicit pinned Native mailbox artifacts/assets, owned PG and 8GiB admission; actual signed9 complete cycle"]
async fn signed_service_and_normal_native_worker_publish_one_atomic_answer() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let gates = Arc::new(Mutex::new(Vec::new()));
    let server = ObservedServer::start(&pool, gates.clone()).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"native-conversation-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let a = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"native-peer-a","tenant_id":tenant}),
    )
    .await;
    let a = a["principal_id"].as_str().unwrap();
    let b = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"native-peer-b","tenant_id":tenant}),
    )
    .await;
    let b = b["principal_id"].as_str().unwrap();
    grant_and_policy(&pool, &client, &server, tenant, human, b).await;
    let mut peer = NativePeer::start(&pool, &server, &gates, tenant, b, a, "positive").await;
    let ordinary_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM node_events WHERE node_id=$1")
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap();
    let response = client.post(format!("{}/v1/messages",server.base_url())).header(PRINCIPAL_HEADER,a)
        .json(&json!({"recipient_role":b,"kind":"question","body":INPUT,"idempotency_key":"native-first-input"}))
        .send().await.unwrap();
    assert_eq!(response.status(), 201);
    let input = response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();
    peer.complete("First authenticated mailbox input").await;
    let accepted = accepted_answer(&pool, &peer, &input, &input, ANSWER).await;
    assert_ne!(accepted.reply, input);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM node_events WHERE node_id=$1")
            .bind(b)
            .fetch_one(&pool)
            .await
            .unwrap(),
        ordinary_before,
        "mailbox output never becomes ordinary adapter work"
    );
    println!("authenticated Native answer witness: actual signed9 Node reconcile, real mailbox Claim/Receipt/current checks, original Native TLS1.3 source/known completion, same normal Worker report accepted/retired; central answer/charge/reply/ACK once with exact role routing, original native owners and TLS child joined. Synthetic authority/provider, no production/full qualification");
    drop(peer);
    server.finish().await;
}
