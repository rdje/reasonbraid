//! `PHASE-8.6.5.3`: a node written from the published protocol alone takes part.
//!
//! `scripts/independent_node/node.py` is a Python program, standard library plus
//! the `openssl` command, built from the book and the published schemas and
//! held to that by `scripts/check_independent_node.py`. This suite sets up
//! everything through the public API — a tenant, an agent role, a one-time
//! enrollment token, a thread whose invitation the role accepted — then runs the
//! Python node as a child process and finds its work in the thread: an answer
//! folded as the role's contribution, or a work item it may not run given up
//! and taken out of delivery. No Rust type of the node is used here.
//!
//! Run with `scripts/run_pg_tests.sh independent_node`. Without `DATABASE_URL`
//! these skip, so `make check` stays green offline.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::{CommandEnvelope, RequestId, PROTOCOL_VERSION};
use reasonbraid_server::{api_router, ca::ensure_server_ca, node_router, PRINCIPAL_HEADER};
use serde_json::{json, Value};
use sqlx::PgPool;

/// The suite owns the thread, channel, authority and budget tables while it runs.
static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}

async fn pool() -> Option<PgPool> {
    let pool = pg_test_support::pool().await?;
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("apply migrations");
    pg_cleanup::delete_tables(
        &pool,
        &[
            "outbox_delivery",
            "outbox",
            "node_events",
            "node_inbox_cursors",
            "node_inbox",
            "node_leases",
            "budget_reservations",
            "budget_ceilings",
            "spend_breakers",
            "administrative_effects",
            "node_enrollment_tokens",
            "role_retirements",
            "mailbox_allocations",
            "mailbox_local_bindings",
            "mailbox_corrections",
            "mailbox_answers",
            "mailbox_report_receipts",
            "mailbox_command_accounting",
            "mailbox_scan_positions",
            "mailbox_claim_receipts",
            "mailbox_commands",
            "mailbox_handlings",
            "mailbox_message_lineage",
            "mailbox_roots",
            "mailbox_policy_versions",
            "authorization_records",
            "authority_grants",
            "enrollments",
            "enrollment_boundaries",
            "node_enroll_audit",
            "node_keys",
            "node_certificates",
            "server_ca",
            "runs",
            "incarnations",
            "node_ambiguous_attempts",
            "node_proof_nonces",
            "nodes",
            "hosts",
            "profile_versions",
            "agent_profiles",
            "recruitment_panels",
            "recruitment_responses",
            "recruitment_offers",
            "recruitment_calls",
            "card_imports",
            "role_messages",
            "message_refusals",
            "mailbox_broadcast_receipts",
            "agent_roles",
            "human_principals",
            "evidence_citations",
            "claim_assessments",
            "derivations",
            "evidence_snapshots",
            "reference_registrations",
            "resource_references",
            "quota_events",
            "usage_quotas",
            "federation_agreements",
            "cross_domain_receipts",
            "mcp_listen_state",
            "tenant_bootstrap_requests",
            "routing_recommendations",
            "routing_resolutions",
            "policy_reviews",
            "policy_outcomes",
            "policy_corrections",
            "policy_drift",
            "policy_publications",
            "policy_projections",
            "policy_approvals",
            "policy_decisions",
            "policy_proposals",
            "storm_refusals",
            "resolution_refusals",
            "tenants",
            "idempotency",
            "event_log",
            "aggregate_state",
        ],
    )
    .await
    .expect("purge checked fixture plan");
    Some(pool)
}

struct TestServer {
    addr: SocketAddr,
    _handle: tokio::task::JoinHandle<()>,
}

impl TestServer {
    async fn start(pool: &PgPool) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral loopback port");
        let addr = listener.local_addr().unwrap();
        let ca = Arc::new(ensure_server_ca(pool).await.expect("server CA"));
        let router = api_router(pool.clone()).merge(node_router(pool.clone(), ca));
        let handle = tokio::spawn(async move {
            axum::serve(listener, router).await.expect("serve");
        });
        Self {
            addr,
            _handle: handle,
        }
    }

    fn base(&self) -> String {
        format!("http://{}", self.addr)
    }
}

fn envelope(operation: &str, key: &str, body: Value) -> CommandEnvelope {
    CommandEnvelope {
        protocol_version: PROTOCOL_VERSION.to_string(),
        operation: operation.to_string(),
        request_id: RequestId::new(),
        idempotency_key: key.to_string(),
        expected_aggregate_version: None,
        body,
        authority_context: None,
        client_context: Default::default(),
        extensions: None,
    }
}

async fn post(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: Option<&str>,
    body: &Value,
) -> (u16, Value) {
    let mut request = client.post(format!("{base}{path}")).json(body);
    if let Some(principal) = principal {
        request = request.header(PRINCIPAL_HEADER, principal);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("json"))
}

async fn command(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    envelope: CommandEnvelope,
) -> Value {
    let (status, body) = post(
        client,
        base,
        path,
        Some(principal),
        &serde_json::to_value(envelope).unwrap(),
    )
    .await;
    assert_eq!(status, 200, "{path}: {body}");
    body
}

/// What the suite set up, through the public API only.
struct Scene {
    tenant: String,
    human: String,
    role: String,
    thread: String,
    token_id: String,
    token_nonce: String,
}

/// A tenant with an organizer and an agent role, a one-time enrollment token for
/// the role's node, and a thread (with `budget`, when given) whose invitation the
/// role accepted, which hands the role's node its work.
async fn scene(client: &reqwest::Client, base: &str, budget: Option<Value>) -> Scene {
    let (status, human) = post(
        client,
        base,
        "/v1/enrollments",
        None,
        &json!({ "kind": "human", "name": "organizer" }),
    )
    .await;
    assert_eq!(status, 200, "the organizer enrolls: {human}");
    let tenant = human["tenant_id"].as_str().unwrap().to_string();
    let human = human["principal_id"].as_str().unwrap().to_string();
    let (status, role) = post(
        client,
        base,
        "/v1/enrollments",
        None,
        &json!({ "kind": "role", "name": "outside-agent", "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role = role["principal_id"].as_str().unwrap().to_string();
    let (status, token) = post(
        client,
        base,
        "/v1/nodes/enroll-tokens",
        Some(&human),
        &json!({ "tenant_id": tenant, "node_id": role, "host_claim": "outside-host" }),
    )
    .await;
    assert_eq!(status, 200, "the token issues: {token}");
    let mut body = json!({
        "tenant_id": tenant,
        "subject": "Should the parser accept a trailing comma?",
        "objective": "A recommendation with its reason",
    });
    if let Some(budget) = budget {
        body["budget"] = budget;
    }
    let created = command(
        client,
        base,
        "/v1/threads",
        &human,
        envelope("thread.create", "key-create", body),
    )
    .await;
    let thread = created["thread_id"].as_str().unwrap().to_string();
    let commands = format!("/v1/threads/{thread}/commands");
    command(
        client,
        base,
        &commands,
        &human,
        envelope(
            "thread.invite",
            "key-invite",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    command(
        client,
        base,
        &commands,
        &role,
        envelope(
            "thread.accept_invitation",
            "key-accept",
            json!({ "tenant_id": tenant }),
        ),
    )
    .await;
    Scene {
        tenant,
        human,
        role,
        thread,
        token_id: token["token_id"].as_str().unwrap().to_string(),
        token_nonce: token["nonce"].as_str().unwrap().to_string(),
    }
}

/// Run the Python node until it has sent one report, and return its stderr.
async fn run_independent_node(base: &str, scene: &Scene, state: &Fixture, answer: &str) -> String {
    run_independent_node_with(base, scene, state, answer, &[]).await
}

/// The same, with extra arguments for the node.
async fn run_independent_node_with(
    base: &str,
    scene: &Scene,
    state: &Fixture,
    answer: &str,
    extra: &[&str],
) -> String {
    let (code, stderr) = run_node(base, scene, state, answer, extra).await;
    assert_eq!(
        code,
        Some(0),
        "the independent node exited {code:?}:\n{stderr}"
    );
    stderr
}

/// Run the Python node and return its exit code and stderr, whatever they are.
async fn run_node(
    base: &str,
    scene: &Scene,
    state: &Fixture,
    answer: &str,
    extra: &[&str],
) -> (Option<i32>, String) {
    let root = pg_test_support::repository_root().expect("the repository root");
    let run = tokio::process::Command::new("python3")
        .current_dir(&root)
        .arg("-B")
        .arg(root.join("scripts/independent_node/node.py"))
        .args(["--server", base])
        .args(["--node-id", &scene.role])
        .args(["--token-id", &scene.token_id])
        .args(["--token-nonce", &scene.token_nonce])
        .args(["--host-claim", "outside-host"])
        .arg("--state-dir")
        .arg(state.path())
        .args(["--answer", answer])
        .args(["--reports", "1", "--timeout", "120"])
        .args(extra)
        .output();
    let output = tokio::time::timeout(Duration::from_secs(180), run)
        .await
        .expect("the node finishes within its own timeout")
        .expect("python3 runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[tokio::test]
async fn a_node_written_from_the_page_alone_answers_a_thread() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let scene = scene(&client, &server.base(), None).await;
    let state = Fixture::create("independent-node", "answers").expect("a new fixture");
    let answer = "Accept it: the grammar already allows one in arrays.";

    let stderr = run_independent_node(&server.base(), &scene, &state, answer).await;
    assert!(
        stderr.contains("answered"),
        "the node says it answered:\n{stderr}"
    );

    let response = client
        .get(format!(
            "{}/v1/threads/{}/events?tenant_id={}",
            server.base(),
            scene.thread,
            scene.tenant
        ))
        .header(PRINCIPAL_HEADER, &scene.human)
        .send()
        .await
        .expect("events");
    let events: Value = response.json().await.expect("events json");
    let contributions: Vec<&Value> = events["events"]
        .as_array()
        .expect("events")
        .iter()
        .filter(|e| e["event_type"] == "thread.contribution_submitted")
        .collect();
    assert_eq!(contributions.len(), 1, "one contribution: {events}");
    assert_eq!(contributions[0]["body"]["author"], json!(scene.role));
    assert_eq!(contributions[0]["body"]["content"], json!(answer));

    let (settled, acknowledged): (String, bool) = sqlx::query_as(
        "SELECT r.status, i.acknowledged_at IS NOT NULL FROM node_inbox i \
         JOIN budget_reservations r ON r.reservation_id = i.payload->'reservation'->>'reservation_id' \
         WHERE i.node_id = $1",
    )
    .bind(&scene.role)
    .fetch_one(&pool)
    .await
    .expect("the work item and its reservation");
    assert_eq!(settled, "settled", "the reservation settled");
    assert!(acknowledged, "the node acknowledged the command");
}

#[tokio::test]
async fn a_node_written_from_the_page_alone_gives_up_work_it_may_not_run() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let scene = scene(&client, &server.base(), Some(json!({ "calls": 0 }))).await;
    let state = Fixture::create("independent-node", "gives-up").expect("a new fixture");

    let stderr = run_independent_node(&server.base(), &scene, &state, "unused").await;
    assert!(
        stderr.contains("gave up"),
        "the node says it gave up:\n{stderr}"
    );

    let (quarantined, reason): (bool, Option<String>) = sqlx::query_as(
        "SELECT quarantined_at IS NOT NULL, quarantine_reason FROM node_inbox WHERE node_id = $1",
    )
    .bind(&scene.role)
    .fetch_one(&pool)
    .await
    .expect("the work item");
    assert!(quarantined, "the given-up work is out of delivery");
    assert!(
        reason.as_deref().unwrap_or("").contains("no reservation"),
        "with the node's reason: {reason:?}"
    );
}

/// `PHASE-8.6.5.4`: the cached admission decision's rule, from the node-channel
/// page alone. A revocation anywhere in the tenant moves its epoch; work delivered
/// under the old epoch is still delivered (its own grant stands), and the node
/// must refuse it at the dispatch boundary. The server cannot see whether an
/// outside node does, which is why this runs one.
#[tokio::test]
async fn a_node_written_from_the_page_alone_refuses_a_decision_a_revocation_made_stale() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let scene = scene(&client, &server.base(), None).await;
    let (status, bystander) = post(
        &client,
        &server.base(),
        "/v1/enrollments",
        None,
        &json!({ "kind": "role", "name": "bystander", "tenant_id": scene.tenant }),
    )
    .await;
    assert_eq!(status, 200, "a second role enrolls: {bystander}");
    let grant: String = sqlx::query_scalar(
        "SELECT grant_id FROM authority_grants WHERE tenant_id = $1 AND status = 'active' \
         AND subject_kind = 'role' AND subject_id = $2",
    )
    .bind(&scene.tenant)
    .bind(bystander["principal_id"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .expect("the bystander's grant");
    let (status, revoked) = post(
        &client,
        &server.base(),
        &format!("/v1/admin/grants/{grant}/revoke"),
        Some(&scene.human),
        &json!({ "tenant_id": scene.tenant, "reason": "an unrelated revocation" }),
    )
    .await;
    assert_eq!(status, 200, "the bystander's grant is revoked: {revoked}");
    let state = Fixture::create("independent-node", "stale-epoch").expect("a new fixture");

    let stderr = run_independent_node(&server.base(), &scene, &state, "unused").await;
    assert!(
        stderr.contains("recorded epoch 0, current epoch 1"),
        "the node refused by the epoch:\n{stderr}"
    );
    let reason: Option<String> =
        sqlx::query_scalar("SELECT quarantine_reason FROM node_inbox WHERE node_id = $1")
            .bind(&scene.role)
            .fetch_one(&pool)
            .await
            .expect("the work item");
    assert!(
        reason
            .as_deref()
            .unwrap_or("")
            .contains("recorded epoch 0, current epoch 1"),
        "the work is given up with the node's reason: {reason:?}"
    );
}

/// `PHASE-8.6.5.5`: rotation and the lease, from the page alone. The node rotates
/// its certificate with the proof the protocol page gives to the byte, keeps the
/// new identity, hand-shakes with it, answers, and stays connected past its
/// lease's first minute by heartbeating.
#[tokio::test]
async fn a_node_written_from_the_page_alone_rotates_and_keeps_its_lease() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let scene = scene(&client, &server.base(), None).await;
    let state = Fixture::create("independent-node", "rotates").expect("a new fixture");
    let started: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT now()")
        .fetch_one(&pool)
        .await
        .expect("the database clock");

    let stderr = run_independent_node_with(
        &server.base(),
        &scene,
        &state,
        "An answer after a rotation.",
        &["--rotate-now", "--stay", "70"],
    )
    .await;
    assert!(stderr.contains("rotated"), "the node rotated:\n{stderr}");
    assert!(
        stderr.contains("heartbeat renewed the lease"),
        "and heartbeat:\n{stderr}"
    );

    // Two certificates now, and the node holds the newest.
    let fingerprints: Vec<String> = sqlx::query_scalar(
        "SELECT cert_fingerprint FROM node_certificates WHERE node_id = $1 ORDER BY issued_at",
    )
    .bind(&scene.role)
    .fetch_all(&pool)
    .await
    .expect("the certificates");
    assert_eq!(
        fingerprints.len(),
        2,
        "enrollment and rotation each issued one"
    );
    let kept: Value = serde_json::from_str(
        &std::fs::read_to_string(state.join("state.json")).expect("the node's state"),
    )
    .expect("state json");
    let held = hex_der(kept["cert_der"].as_str().unwrap());
    let newest: Vec<u8> =
        sqlx::query_scalar("SELECT cert_der FROM node_certificates WHERE cert_fingerprint = $1")
            .bind(&fingerprints[1])
            .fetch_one(&pool)
            .await
            .expect("the newest certificate");
    assert_eq!(held, newest, "the node keeps the rotated certificate");

    // More than a minute in, and the lease is still live: heartbeats renewed it.
    let (live, elapsed): (bool, f64) = sqlx::query_as(
        "SELECT lease_expires_at > now(), EXTRACT(EPOCH FROM now() - $2)::float8 \
         FROM node_leases WHERE node_id = $1",
    )
    .bind(&scene.role)
    .bind(started)
    .fetch_one(&pool)
    .await
    .expect("the lease");
    assert!(
        elapsed > 60.0,
        "the run outlasted the 60 s lease ({elapsed:.0} s)"
    );
    assert!(live, "and the lease is live at its end");

    let contributed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_log WHERE aggregate_id = $1 \
         AND event_type = 'thread.contribution_submitted'",
    )
    .bind(&scene.thread)
    .fetch_one(&pool)
    .await
    .expect("the contributions");
    assert_eq!(contributed, 1, "the answer folded after the rotation");
}

fn hex_der(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

/// `PHASE-8.6.5.6`: a crash after the report was sent and before its receipt was
/// recorded. On restart the node reports the operation as pending; the
/// handshake's `known_events` says the server holds its receipt, so the report is
/// not sent again, and the thread has its one answer.
#[tokio::test]
async fn a_node_written_from_the_page_alone_recovers_a_report_whose_receipt_it_lost() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let scene = scene(&client, &server.base(), None).await;
    let state = Fixture::create("independent-node", "lost-receipt").expect("a new fixture");
    let answer = "An answer sent just before a crash.";

    let (code, stderr) = run_node(
        &server.base(),
        &scene,
        &state,
        answer,
        &["--crash-at", "after-report"],
    )
    .await;
    assert_eq!(
        code,
        Some(70),
        "the node crashed where it was told:\n{stderr}"
    );
    let stderr = run_independent_node(&server.base(), &scene, &state, answer).await;
    assert!(
        stderr.contains("1 pending operation(s), 0 ambiguous attempt(s)"),
        "the restart reported its pending operation:\n{stderr}"
    );
    assert!(
        stderr.contains("the server holds its receipt: not re-sent"),
        "and trusted the known event:\n{stderr}"
    );
    let (events, contributions): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM node_events WHERE node_id = $1), \
                (SELECT COUNT(*) FROM event_log WHERE aggregate_id = $2 \
                   AND event_type = 'thread.contribution_submitted')",
    )
    .bind(&scene.role)
    .bind(&scene.thread)
    .fetch_one(&pool)
    .await
    .expect("the counts");
    assert_eq!((events, contributions), (1, 1), "one report, one answer");
}

/// `PHASE-8.6.5.6`: a crash after the attempt was journaled as dispatched and
/// before its answer existed. On restart the node reports the attempt as
/// ambiguous; the server holds no receipt, so the directive is
/// `needs_adjudication`, and the node, which may not run the work twice, gives it
/// up with `retry_requires_authorization`. The server keeps the reservation
/// counted and lists the attempt for an operator.
#[tokio::test]
async fn a_node_written_from_the_page_alone_gives_up_an_attempt_it_cannot_vouch_for() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let scene = scene(&client, &server.base(), None).await;
    let state = Fixture::create("independent-node", "ambiguous").expect("a new fixture");

    let (code, stderr) = run_node(
        &server.base(),
        &scene,
        &state,
        "unused",
        &["--crash-at", "after-dispatch"],
    )
    .await;
    assert_eq!(
        code,
        Some(70),
        "the node crashed where it was told:\n{stderr}"
    );
    let stderr = run_independent_node(&server.base(), &scene, &state, "unused").await;
    assert!(
        stderr.contains("1 pending operation(s), 1 ambiguous attempt(s)"),
        "the restart reported the ambiguous attempt:\n{stderr}"
    );
    assert!(
        stderr.contains("given up, retry_requires_authorization"),
        "and gave the work up:\n{stderr}"
    );
    let (reason, held, ambiguous): (Option<String>, bool, i64) = sqlx::query_as(
        "SELECT i.quarantine_reason, r.outcome_unknown_at IS NOT NULL, \
                (SELECT COUNT(*) FROM node_ambiguous_attempts a WHERE a.node_id = i.node_id) \
         FROM node_inbox i \
         JOIN budget_reservations r ON r.reservation_id = i.payload->'reservation'->>'reservation_id' \
         WHERE i.node_id = $1",
    )
    .bind(&scene.role)
    .fetch_one(&pool)
    .await
    .expect("the work item");
    assert!(
        reason
            .as_deref()
            .unwrap_or("")
            .contains("retry_requires_authorization"),
        "out of delivery with the reason: {reason:?}"
    );
    assert!(
        held,
        "the reservation stays counted: the provider may have run"
    );
    assert_eq!(ambiguous, 1, "and the attempt is on the operator surface");
}
