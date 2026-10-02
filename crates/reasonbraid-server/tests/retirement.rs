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

use reasonbraid_server::{api_router, ca::ensure_server_ca, node_router, PRINCIPAL_HEADER};
use serde_json::{json, Value};
use sqlx::PgPool;

static RETIREMENT_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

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
