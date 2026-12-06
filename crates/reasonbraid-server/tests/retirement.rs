//! Retiring a role (`PARTICIPATION.3.2.1`, REASONBRAID-DOC-0257): a role that
//! is GONE, not away, declared by its tenant's administrator and never undone.
//! The act revokes the role's grants and its node's certificates in one
//! exclusive-guard transaction and records the `role_retire` effect; and
//! nothing brings the role back — no token for its node, no redemption of one
//! issued before, no enrolment by its name.
//! Like the other PostgreSQL suites, these skip without `DATABASE_URL`.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reasonbraid_core::UtcTimestamp;
use reasonbraid_server::{api_router, ca::ensure_server_ca, node_router, PRINCIPAL_HEADER};
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;

static RETIREMENT_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

fn fixture_timestamp(at: OffsetDateTime) -> UtcTimestamp {
    UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond())
        .expect("fixture timestamp is in range")
}

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    RETIREMENT_LOCK
        .get_or_init(|| tokio::sync::Mutex::new(()))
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
            "policy_versions",
            "storm_refusals",
            "resolution_refusals",
            "tenants",
            "idempotency",
            "event_log",
            "aggregate_state",
            "site_audit",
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

async fn post(
    client: &reqwest::Client,
    url: String,
    principal: Option<&str>,
    body: Value,
) -> (u16, Value) {
    let mut request = client.post(url).json(&body);
    if let Some(p) = principal {
        request = request.header(PRINCIPAL_HEADER, p);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("json response"))
}

/// A tenant: its administrator and two roles. Returns (tenant, admin, a, b).
async fn tenant_with_two_roles(
    client: &reqwest::Client,
    base: &str,
    tag: &str,
) -> (String, String, String, String) {
    let enrol = |body: Value| async move {
        let (status, answer) = post(client, format!("{base}/v1/enrollments"), None, body).await;
        assert_eq!(status, 200, "enrolment: {answer}");
        answer
    };
    let admin = enrol(json!({ "kind": "human", "name": format!("admin-{tag}") })).await;
    let tenant = admin["tenant_id"].as_str().unwrap().to_string();
    let a = enrol(json!({ "kind": "role", "name": format!("a-{tag}"), "tenant_id": tenant })).await;
    let b = enrol(json!({ "kind": "role", "name": format!("b-{tag}"), "tenant_id": tenant })).await;
    (
        tenant,
        admin["principal_id"].as_str().unwrap().to_string(),
        a["principal_id"].as_str().unwrap().to_string(),
        b["principal_id"].as_str().unwrap().to_string(),
    )
}

async fn issue_token(
    client: &reqwest::Client,
    base: &str,
    admin: &str,
    tenant: &str,
    node: &str,
) -> (u16, Value) {
    post(
        client,
        format!("{base}/v1/nodes/enroll-tokens"),
        Some(admin),
        json!({ "tenant_id": tenant, "node_id": node, "host_claim": format!("host-{node}") }),
    )
    .await
}

async fn redeem(client: &reqwest::Client, base: &str, token: &Value, node: &str) -> (u16, Value) {
    post(
        client,
        format!("{base}/v1/nodes/enroll"),
        None,
        json!({
            "token_id": token["token_id"],
            "node_id": node,
            "host_claim": format!("host-{node}"),
            "nonce": token["nonce"],
            "channel_version": reasonbraid_server::CHANNEL_VERSION,
        }),
    )
    .await
}

async fn retire(
    client: &reqwest::Client,
    base: &str,
    caller: &str,
    tenant: &str,
    role: &str,
) -> (u16, Value) {
    post(
        client,
        format!("{base}/v1/admin/roles/{role}/retire"),
        Some(caller),
        json!({ "tenant_id": tenant, "reason": "decommissioned with its project" }),
    )
    .await
}

async fn scalar_i64(pool: &PgPool, sql: &str, bind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_one(pool)
        .await
        .expect("scalar")
}

/// The act: the role's node (enrolled for real, so it holds a certificate)
/// and its grant are revoked in one transaction, the epoch advances once, the
/// retirement is recorded and so is the `role_retire` effect with its reason.
#[tokio::test]
async fn retiring_a_role_revokes_its_authority_and_its_machine() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, _, b) = tenant_with_two_roles(&client, &base, "act").await;
    let (status, token) = issue_token(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200, "{token}");
    let (status, enrolled) = redeem(&client, &base, &token, &b).await;
    assert_eq!(status, 200, "the role's node enrols: {enrolled}");
    let epoch_before = scalar_i64(
        &pool,
        "SELECT revocation_epoch FROM tenants WHERE tenant_id = $1",
        &tenant,
    )
    .await;

    let (status, retired) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200, "{retired}");
    assert_eq!(retired["role_id"], b);
    assert!(
        retired["revoked_grants"].as_i64().unwrap() >= 1,
        "{retired}"
    );
    assert_eq!(retired["revoked_certificates"], 1, "{retired}");

    let (retired_at, decided_at, effected_at): (OffsetDateTime, OffsetDateTime, OffsetDateTime) =
        sqlx::query_as(
            "SELECT r.retired_at, a.decided_at, e.effected_at FROM role_retirements r \
         JOIN authorization_records a USING (tenant_id, record_id) \
         JOIN administrative_effects e USING (tenant_id, record_id) \
         WHERE r.tenant_id = $1 AND r.role_id = $2",
        )
        .bind(&tenant)
        .bind(&b)
        .fetch_one(&pool)
        .await
        .expect("the committed retirement and its evidence");
    assert_eq!(retired_at, decided_at);
    assert_eq!(retired_at, effected_at);
    let retired_at = fixture_timestamp(retired_at);
    assert_eq!(retired["retired_at"], retired_at.to_rfc3339());

    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM role_retirements WHERE role_id = $1",
            &b
        )
        .await,
        1
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM authority_grants WHERE subject_id = $1 AND status = 'active'",
            &b
        )
        .await,
        0,
        "no grant of the role is active"
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL",
            &b
        )
        .await,
        0,
        "no certificate of its node is active"
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT revocation_epoch FROM tenants WHERE tenant_id = $1",
            &tenant
        )
        .await,
        epoch_before + 1,
        "the epoch advances once"
    );
    let effect: (String, String, String) = sqlx::query_as(
        "SELECT operation->>'kind', outcome->>'kind', submitted_reason FROM administrative_effects \
         WHERE tenant_id = $1 AND operation->>'kind' = 'role_retire'",
    )
    .bind(&tenant)
    .fetch_one(&pool)
    .await
    .expect("the effect");
    assert_eq!(
        effect,
        (
            "role_retire".into(),
            "applied".into(),
            "decommissioned with its project".into()
        )
    );
}

/// A repeat is a recorded no-op; a role of another tenant and a missing one
/// are one 404; a malformed id is refused before admission; a caller who does
/// not administer the tenant is refused.
#[tokio::test]
async fn retirement_refusals_say_nothing_about_another_tenant() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &base, "refuse").await;
    let (_, _, _, foreign) = tenant_with_two_roles(&client, &base, "refuse-two").await;
    let missing = "rol_00000000-0000-7000-8000-0000000000ee";

    let (status, _) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200);
    let (status, again) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 409, "{again}");
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM administrative_effects \
             WHERE operation->>'kind' = 'role_retire' AND outcome->>'kind' = 'no_op' AND tenant_id = $1",
            &tenant
        )
        .await,
        1
    );

    let (theirs, theirs_answer) = retire(&client, &base, &admin, &tenant, &foreign).await;
    let (none, none_answer) = retire(&client, &base, &admin, &tenant, missing).await;
    assert_eq!((theirs, none), (404, 404), "{theirs_answer}");
    assert_eq!(
        theirs_answer["message"]
            .as_str()
            .unwrap()
            .replace(&foreign, "ID"),
        none_answer["message"]
            .as_str()
            .unwrap()
            .replace(missing, "ID"),
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM role_retirements WHERE role_id = $1",
            &foreign
        )
        .await,
        0,
        "another tenant's role is untouched"
    );
    let (status, _) = retire(&client, &base, &admin, &tenant, "not-a-role").await;
    assert_eq!(status, 400);
    let (status, denied) = retire(&client, &base, &a, &tenant, &a).await;
    assert_eq!(
        status, 403,
        "a role without tenant_admin retires nothing: {denied}"
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM role_retirements WHERE role_id = $1",
            &a
        )
        .await,
        0
    );
}

/// Nothing brings a retired role back: no token for its node, no redemption
/// of a token issued before, no enrolment by its name.
#[tokio::test]
async fn a_retired_role_does_not_come_back() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &base, "back").await;
    let (status, early) = issue_token(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(
        status, 200,
        "a token issued while the role is live: {early}"
    );

    // The refusals below are a RETIRED role's, not every role's: a live role's
    // name still replays, and a live node with a token outstanding still gets
    // the established answer, `invalid_command`.
    let (status, replay) = post(
        &client,
        format!("{base}/v1/enrollments"),
        None,
        json!({ "kind": "role", "name": "a-back", "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["principal_id"], a);
    let (status, _) = issue_token(&client, &base, &admin, &tenant, &a).await;
    assert_eq!(status, 200);
    let (status, outstanding) = issue_token(&client, &base, &admin, &tenant, &a).await;
    assert_eq!(status, 409, "{outstanding}");
    assert_eq!(outstanding["code"], "invalid_command");

    let (status, _) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200);

    let (status, refused) = redeem(&client, &base, &early, &b).await;
    assert_ne!(
        status, 200,
        "a token issued before the retirement is redeemed by nothing: {refused}"
    );
    let audited: i64 = scalar_i64(
        &pool,
        "SELECT count(*) FROM node_enroll_audit WHERE node_id = $1 \
         AND reason = 'the role this node serves is retired'",
        &b,
    )
    .await;
    assert_eq!(audited, 1, "the refusal is audited");
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM node_certificates WHERE node_id = $1",
            &b
        )
        .await,
        0,
        "no certificate was issued"
    );

    // The early token is still outstanding; the retirement answers first.
    let (status, answer) = issue_token(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["code"], "invalid_transition");

    let (status, answer) = post(
        &client,
        format!("{base}/v1/enrollments"),
        None,
        json!({ "kind": "role", "name": "b-back", "tenant_id": tenant }),
    )
    .await;
    assert_eq!(
        status, 409,
        "the name is not replayed back into use: {answer}"
    );
    assert_eq!(answer["code"], "invalid_transition");
}

// ── Presence's eighth state (`PARTICIPATION.3.2.2`) ──────────────────────────

async fn get(client: &reqwest::Client, url: String, principal: &str) -> (u16, Value) {
    let response = client
        .get(url)
        .header(PRINCIPAL_HEADER, principal)
        .send()
        .await
        .expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("json response"))
}

async fn states(
    client: &reqwest::Client,
    base: &str,
    admin: &str,
    tenant: &str,
    node: &str,
) -> (String, String) {
    let (status, own) = get(
        client,
        format!("{base}/v1/nodes/presence?node_id={node}"),
        admin,
    )
    .await;
    assert_eq!(status, 200, "{own}");
    let (status, listed) = get(
        client,
        format!("{base}/v1/admin/nodes/presence?tenant_id={tenant}"),
        admin,
    )
    .await;
    assert_eq!(status, 200, "{listed}");
    let entry = listed["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["node_id"] == node)
        .cloned()
        .expect("the node is listed");
    (
        own["state"].as_str().unwrap().to_owned(),
        entry["state"].as_str().unwrap().to_owned(),
    )
}

/// A retired role's node reads `retired` at the node read and the tenant's
/// administrative list, where before it read `offline`: retirement outranks a
/// lapsed lease and a revoked certificate alike.
#[tokio::test]
async fn a_retired_roles_node_reads_retired() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, _, b) = tenant_with_two_roles(&client, &base, "presence").await;
    let (_, token) = issue_token(&client, &base, &admin, &tenant, &b).await;
    let (status, enrolled) = redeem(&client, &base, &token, &b).await;
    assert_eq!(status, 200, "{enrolled}");

    assert_eq!(
        states(&client, &base, &admin, &tenant, &b).await,
        ("offline".to_owned(), "offline".to_owned()),
        "enrolled and never leased: away"
    );
    let (status, _) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200);
    assert_eq!(
        states(&client, &base, &admin, &tenant, &b).await,
        ("retired".to_owned(), "retired".to_owned()),
        "gone, not away — though its certificate is revoked too, which alone reads suspended"
    );
}

// ── A retired role is not a principal (`PARTICIPATION.3.2.3`) ───────────────

async fn call(
    client: &reqwest::Client,
    method: reqwest::Method,
    url: String,
    principal: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = client
        .request(method, url)
        .header(PRINCIPAL_HEADER, principal);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (
        status,
        serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text })),
    )
}

fn envelope(operation: &str, key: &str, body: Value) -> Value {
    serde_json::to_value(reasonbraid_core::CommandEnvelope {
        protocol_version: reasonbraid_core::PROTOCOL_VERSION.to_string(),
        operation: operation.to_string(),
        request_id: reasonbraid_core::RequestId::new(),
        idempotency_key: key.to_string(),
        expected_aggregate_version: None,
        body,
        authority_context: None,
        client_context: Default::default(),
        extensions: None,
    })
    .expect("an envelope serializes")
}

fn question(to: &str, key: &str) -> Value {
    json!({ "recipient_role": to, "kind": "question", "body": "still there?", "idempotency_key": key })
}

/// ⛔ The class-1 control: once retired, a role acts on nothing — not its
/// mailbox, its sent view, its refusal list, its offers, a send, a shared
/// read or a thread listing — every route refuses it before its handler. A
/// live role and a person beside it are untouched.
#[tokio::test]
async fn a_retired_role_acts_on_nothing() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &base, "nothing").await;
    let (status, sent) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/messages"),
        &a,
        Some(question(&b, "k1")),
    )
    .await;
    assert_eq!(status, 201, "{sent}");
    let (status, _) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200);

    for (method, path, body) in [
        (reqwest::Method::GET, "/v1/messages".to_owned(), None),
        (reqwest::Method::GET, "/v1/messages/sent".to_owned(), None),
        (
            reqwest::Method::GET,
            "/v1/messages/refusals".to_owned(),
            None,
        ),
        (
            reqwest::Method::PUT,
            format!("/v1/messages/refusals/{a}"),
            None,
        ),
        (reqwest::Method::GET, "/v1/calls/offered".to_owned(), None),
        (
            reqwest::Method::POST,
            "/v1/messages".to_owned(),
            Some(question(&a, "k2")),
        ),
        (reqwest::Method::GET, "/v1/policies".to_owned(), None),
        (
            reqwest::Method::GET,
            format!("/v1/threads?tenant_id={tenant}"),
            None,
        ),
    ] {
        let (status, answer) =
            call(&client, method.clone(), format!("{base}{path}"), &b, body).await;
        assert_eq!(status, 403, "{method} {path}: {answer}");
        assert_eq!(answer["code"], "unauthorized", "{method} {path}");
        assert!(
            answer["message"].as_str().unwrap().contains("retired"),
            "{method} {path}: {answer}"
        );
    }
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id = $1",
            &b
        )
        .await,
        0,
        "the retired role wrote nothing"
    );
    let (status, page) = call(
        &client,
        reqwest::Method::GET,
        format!("{base}/v1/messages/sent"),
        &a,
        None,
    )
    .await;
    assert_eq!(status, 200, "a live role is untouched: {page}");
    let (status, listed) = call(
        &client,
        reqwest::Method::GET,
        format!("{base}/v1/threads?tenant_id={tenant}"),
        &admin,
        None,
    )
    .await;
    assert_eq!(status, 200, "a person is untouched: {listed}");
}

/// A send to a retired role is answered `410 recipient_retired`, distinct from
/// a missing role, writes nothing and uses none of the sender's bound.
#[tokio::test]
async fn a_send_to_a_retired_role_is_answered_gone() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &base, "gone").await;
    let (status, _) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200);

    let (status, answer) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/messages"),
        &a,
        Some(question(&b, "k1")),
    )
    .await;
    assert_eq!(status, 410, "{answer}");
    assert_eq!(answer["code"], "recipient_retired");
    let (status, missing) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/messages"),
        &a,
        Some(question("rol_00000000-0000-7000-8000-0000000000dd", "k2")),
    )
    .await;
    assert_eq!(
        (status, &missing["code"]),
        (400, &json!("invalid_command")),
        "a missing role is not a retired one"
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM role_messages WHERE recipient_role = $1",
            &b
        )
        .await,
        0
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id \
             WHERE q.scope_kind = 'sender' AND q.scope_id = $1",
            &a
        )
        .await,
        0,
        "a send to a retired role uses none of the sender's bound"
    );
}

/// A retired role is offered no seat and no call: an invite naming it is
/// refused, and a call whose interests it declared offers it nothing while
/// offering the live role that declared the same.
#[tokio::test]
async fn a_retired_role_is_neither_invited_nor_offered() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &base, "offered").await;
    let profile = json!({
        "display_label": "a reviewer",
        "purpose": "reviews parsers",
        "conversation_modes": ["architecture_deliberation"],
        "capabilities": [{ "taxonomy_id": "code_review", "confidence": "self_asserted" }],
        "interests": ["parser trivia"],
        "languages": ["en"],
        "structured_output_formats": ["json"],
        "scopes": ["repo:example/parser"],
        "confidentiality_classes": ["internal"],
        "cost_latency_class": "cheap",
        "resource_ceilings": { "calls": 100 },
    });
    for role in [&a, &b] {
        let (status, written) = call(
            &client,
            reqwest::Method::PUT,
            format!("{base}/v1/profiles/{role}"),
            role,
            Some(profile.clone()),
        )
        .await;
        assert_eq!(status, 200, "{written}");
    }
    let (status, created) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/threads"),
        &admin,
        Some(envelope(
            "thread.create",
            "create-offered",
            json!({ "tenant_id": tenant, "subject": "a parser question", "objective": "an answer" }),
        )),
    )
    .await;
    assert_eq!(status, 200, "{created}");
    let thread = created["thread_id"].as_str().unwrap().to_owned();
    let (status, _) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200);

    let (status, invited) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/threads/{thread}/commands"),
        &admin,
        Some(envelope(
            "thread.invite",
            "invite-retired",
            json!({ "tenant_id": tenant, "agent_role": b }),
        )),
    )
    .await;
    assert_eq!(status, 400, "{invited}");
    assert!(
        invited["message"].as_str().unwrap().contains("retired"),
        "{invited}"
    );

    let deadline = UtcTimestamp::now()
        .checked_add_duration(Duration::from_secs(60 * 60))
        .unwrap()
        .to_rfc3339();
    let expiry = UtcTimestamp::now()
        .checked_add_duration(Duration::from_secs(2 * 60 * 60))
        .unwrap()
        .to_rfc3339();
    let (status, opened) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/calls"),
        &admin,
        Some(json!({
            "tenant_id": tenant,
            "thread_id": thread,
            "expression": {
                "scope": "tenant",
                "capabilities": [],
                "interests": ["parser trivia"],
                "presence_states": ["available", "offline"],
            },
            "min_participants": 1,
            "max_participants": 2,
            "join_deadline": deadline,
            "expires_at": expiry,
        })),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    assert_eq!(opened["offered_to"], 1, "only the live role: {opened}");
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM recruitment_offers WHERE role_id = $1",
            &b
        )
        .await,
        0
    );
    assert_eq!(
        scalar_i64(
            &pool,
            "SELECT count(*) FROM recruitment_offers WHERE role_id = $1",
            &a
        )
        .await,
        1
    );
}

// ── What waited for a retired role (`PARTICIPATION.3.3`) ─────────────────────

async fn open_thread(
    client: &reqwest::Client,
    base: &str,
    admin: &str,
    tenant: &str,
    key: &str,
) -> String {
    let (status, created) = call(
        client,
        reqwest::Method::POST,
        format!("{base}/v1/threads"),
        admin,
        Some(envelope(
            "thread.create",
            key,
            json!({ "tenant_id": tenant, "subject": "a question", "objective": "an answer" }),
        )),
    )
    .await;
    assert_eq!(status, 200, "{created}");
    created["thread_id"].as_str().unwrap().to_owned()
}

async fn thread_op(
    client: &reqwest::Client,
    base: &str,
    who: &str,
    thread: &str,
    operation: &str,
    key: &str,
    body: Value,
) -> (u16, Value) {
    call(
        client,
        reqwest::Method::POST,
        format!("{base}/v1/threads/{thread}/commands"),
        who,
        Some(envelope(operation, key, body)),
    )
    .await
}

async fn seat(pool: &PgPool, thread: &str, role: &str) -> Option<String> {
    sqlx::query_scalar(
        "SELECT state->'participants'->>$2 FROM aggregate_state WHERE aggregate_id = $1",
    )
    .bind(thread)
    .bind(role)
    .fetch_one(pool)
    .await
    .expect("the thread's projection")
}

/// DOC-0257 §7's control: an invitation, an accepted seat with the work it
/// handed the role's node, and an unread message all wait for a role; the
/// role is retired; each is settled where its sender looks — the threads
/// record the participant removed, the work is set aside `role_retired`, and
/// the sender reads `recipient_retired`. A repeat retirement settles again,
/// replaying rather than repeating.
#[tokio::test]
async fn what_waited_for_a_retired_role_is_settled_where_its_sender_looks() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &base, "settle").await;
    let invited = open_thread(&client, &base, &admin, &tenant, "create-invited").await;
    let seated = open_thread(&client, &base, &admin, &tenant, "create-seated").await;
    for (thread, key) in [(&invited, "inv-1"), (&seated, "inv-2")] {
        let (status, answer) = thread_op(
            &client,
            &base,
            &admin,
            thread,
            "thread.invite",
            key,
            json!({ "tenant_id": tenant, "agent_role": b }),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
    }
    let (status, accepted) = thread_op(
        &client,
        &base,
        &b,
        &seated,
        "thread.accept_invitation",
        "acc-1",
        json!({ "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "{accepted}");
    assert_eq!(seat(&pool, &invited, &b).await.as_deref(), Some("invited"));
    assert_eq!(seat(&pool, &seated, &b).await.as_deref(), Some("accepted"));
    let waiting: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM node_inbox_state WHERE node_id = $1 AND delivery_state IN ('queued', 'offered')",
    )
    .bind(&b)
    .fetch_one(&pool)
    .await
    .expect("the role's queued work");
    assert!(waiting >= 1, "the accepted seat handed the role work");
    let (status, sent) = call(
        &client,
        reqwest::Method::POST,
        format!("{base}/v1/messages"),
        &a,
        Some(question(&b, "k1")),
    )
    .await;
    assert_eq!(status, 201, "{sent}");

    let (status, retired) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 200, "{retired}");
    assert_eq!(retired["threads_removed"], 2, "{retired}");
    assert_eq!(retired["quarantined_work"], waiting, "{retired}");

    for thread in [&invited, &seated] {
        assert_eq!(
            seat(&pool, thread, &b).await.as_deref(),
            Some("revoked"),
            "{thread}"
        );
        let removed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM event_log WHERE aggregate_id = $1 AND event_type = 'thread.participant_removed'",
        )
        .bind(thread)
        .fetch_one(&pool)
        .await
        .expect("the thread's events");
        assert_eq!(removed, 1, "the thread records the removal: {thread}");
    }
    let set_aside: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM node_inbox WHERE node_id = $1 AND quarantine_reason = 'role_retired'",
    )
    .bind(&b)
    .fetch_one(&pool)
    .await
    .expect("the quarantined work");
    assert_eq!(
        set_aside, waiting,
        "the work leaves the backlog, its reason named"
    );
    let (status, view) = call(
        &client,
        reqwest::Method::GET,
        format!("{base}/v1/messages/sent"),
        &a,
        None,
    )
    .await;
    assert_eq!(status, 200, "{view}");
    assert_eq!(view["messages"][0]["state"], "recipient_retired", "{view}");

    let (status, again) = retire(&client, &base, &admin, &tenant, &b).await;
    assert_eq!(status, 409, "{again}");
    assert!(
        again["message"].as_str().unwrap().contains("(0 removed)"),
        "{again}"
    );
    let removed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM event_log WHERE aggregate_id = ANY($1) AND event_type = 'thread.participant_removed'",
    )
    .bind(vec![invited.clone(), seated.clone()])
    .fetch_one(&pool)
    .await
    .expect("the threads' events");
    assert_eq!(removed, 2, "the repeat removed nothing twice");
}

#[path = "support/admin_role_retirement.rs"]
mod admin_role_retirement;
