//! The per-role mailbox's sending half (`PARTICIPATION.2.2`, REASONBRAID-DOC-0255):
//! `POST /v1/messages` leaves a message for a role of the sender's tenant,
//! whether or not that role is online, under the `message_send` grant and the
//! per-sender quota. Security class 1: a role of another tenant is refused with
//! the answer a missing role gets, and the table's key refuses it underneath.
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

static MESSAGES_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    MESSAGES_LOCK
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

async fn enroll(client: &reqwest::Client, base: &str, body: Value) -> Value {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&body)
        .send()
        .await
        .expect("enroll request");
    let status = response.status().as_u16();
    let body: Value = response.json().await.expect("enroll json");
    assert_eq!(status, 200, "enrolment: {body}");
    body
}

/// A tenant: its administrator and two roles. Returns (tenant, admin, a, b).
async fn tenant_with_two_roles(
    client: &reqwest::Client,
    base: &str,
    tag: &str,
) -> (String, String, String, String) {
    let admin = enroll(
        client,
        base,
        json!({ "kind": "human", "name": format!("admin-{tag}") }),
    )
    .await;
    let tenant = admin["tenant_id"].as_str().unwrap().to_string();
    let a = enroll(
        client,
        base,
        json!({ "kind": "role", "name": format!("a-{tag}"), "tenant_id": tenant }),
    )
    .await;
    let b = enroll(
        client,
        base,
        json!({ "kind": "role", "name": format!("b-{tag}"), "tenant_id": tenant }),
    )
    .await;
    (
        tenant,
        admin["principal_id"].as_str().unwrap().to_string(),
        a["principal_id"].as_str().unwrap().to_string(),
        b["principal_id"].as_str().unwrap().to_string(),
    )
}

async fn send(client: &reqwest::Client, base: &str, sender: &str, body: Value) -> (u16, Value) {
    let response = client
        .post(format!("{base}/v1/messages"))
        .header(PRINCIPAL_HEADER, sender)
        .json(&body)
        .send()
        .await
        .expect("send request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("send json"))
}

fn question(to: &str, key: &str) -> Value {
    json!({ "recipient_role": to, "kind": "question", "body": "which build broke?", "idempotency_key": key })
}

async fn count(pool: &PgPool, sql: &str, bind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// A role sends another role of its tenant a question while the recipient has
/// no node at all: it is written, queued, expiring in 30 days, its sender bound
/// by the `sender` quota and its admission recorded.
#[tokio::test]
async fn a_message_to_a_role_of_the_same_tenant_is_kept_for_it() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "same").await;
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM nodes WHERE tenant_id = $1",
            &tenant
        )
        .await,
        0,
        "the recipient has no node: it is offline by construction"
    );

    let (status, receipt) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    assert_eq!(status, 201, "{receipt}");
    assert_eq!(receipt["recipient_role"], b);
    assert_eq!(receipt["sender_id"], a);
    assert_eq!(receipt["state"], "queued");
    assert!(
        receipt.get("body").is_none(),
        "the receipt does not echo the body"
    );
    let id = receipt["message_id"].as_str().unwrap();

    let (tenant_of, body, lifetime): (String, String, f64) = sqlx::query_as(
        "SELECT tenant_id, body, EXTRACT(EPOCH FROM expires_at - created_at)::FLOAT8 \
         FROM role_messages WHERE message_id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .expect("the stored message");
    assert_eq!(tenant_of, tenant);
    assert_eq!(body, "which build broke?");
    assert_eq!(lifetime, 30.0 * 24.0 * 3600.0);

    let uses = count(
        &pool,
        "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id \
         WHERE q.scope_kind = 'sender' AND q.scope_id = $1 AND e.kind = 'use'",
        &a,
    )
    .await;
    assert_eq!(uses, 1, "one send, one recorded use of the sender's bound");
    let allowed = count(
        &pool,
        "SELECT count(*) FROM authorization_records \
         WHERE tenant_id = $1 AND action = 'message_send' AND decision = 'allowed'",
        &tenant,
    )
    .await;
    assert_eq!(allowed, 1, "the admission is recorded");
}

/// ⛔ The class-1 control: a role of ANOTHER tenant is refused with exactly the
/// answer a role that does not exist gets, nothing is written, and the table's
/// key refuses the row even when the route is bypassed.
#[tokio::test]
async fn a_role_of_another_tenant_is_refused_like_a_role_that_does_not_exist() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant_one, _, a, _) = tenant_with_two_roles(&client, &server.base(), "one").await;
    let (_, _, _, foreign) = tenant_with_two_roles(&client, &server.base(), "two").await;
    let missing = "role_00000000000000000000000000";

    let (foreign_status, foreign_answer) =
        send(&client, &server.base(), &a, question(&foreign, "k-foreign")).await;
    let (missing_status, missing_answer) =
        send(&client, &server.base(), &a, question(missing, "k-missing")).await;
    assert_eq!(foreign_status, 400, "{foreign_answer}");
    assert_eq!(foreign_status, missing_status);
    assert_eq!(foreign_answer["code"], missing_answer["code"]);
    assert_eq!(
        foreign_answer["message"]
            .as_str()
            .unwrap()
            .replace(&foreign, "ROLE"),
        missing_answer["message"]
            .as_str()
            .unwrap()
            .replace(missing, "ROLE"),
        "the two refusals differ only by the id the sender gave"
    );
    // The ROUTE's refusal, not the key's: with the route's check gone the
    // database would still refuse the row, in different words.
    assert_eq!(
        foreign_answer["message"],
        format!("recipient_role `{foreign}` is not a role enrolled in this tenant")
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE tenant_id = $1",
            &tenant_one
        )
        .await,
        0
    );

    let bypass = sqlx::query(
        "INSERT INTO role_messages (message_id, tenant_id, sender_id, recipient_role, kind, body, \
         idempotency_key, created_at, expires_at) \
         VALUES ('msg_bypass', $1, $2, $3, 'question', 'x', 'k', now(), now() + interval '1 day')",
    )
    .bind(&tenant_one)
    .bind(&a)
    .bind(&foreign)
    .execute(&pool)
    .await
    .expect_err("the key refuses a recipient of another tenant");
    let code = bypass
        .as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.to_string());
    assert_eq!(code.as_deref(), Some("23503"), "{bypass}");
}

/// A principal whose grant lacks `message_send` is refused, and the denial is
/// recorded.
#[tokio::test]
async fn a_sender_without_the_grant_is_refused_and_the_denial_recorded() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, _, b) = tenant_with_two_roles(&client, &server.base(), "nogrant").await;
    let mute = enroll(
        &client,
        &server.base(),
        json!({ "kind": "role", "name": "mute", "tenant_id": tenant, "actions": ["thread_contribute"] }),
    )
    .await;
    let mute = mute["principal_id"].as_str().unwrap();

    let (status, answer) = send(&client, &server.base(), mute, question(&b, "k1")).await;
    assert_eq!(status, 403, "{answer}");
    assert_eq!(answer["code"], "unauthorized");
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM authorization_records \
             WHERE tenant_id = $1 AND action = 'message_send' AND decision = 'denied'",
            &tenant,
        )
        .await,
        1,
        "the denial is recorded"
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id = $1",
            mute
        )
        .await,
        0
    );
}

/// The tenant administrator, a human, may send too: `message_send` is among
/// the administrative actions, and a human has its own send bound.
#[tokio::test]
async fn a_person_may_send_a_role_a_message() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, admin, _, b) = tenant_with_two_roles(&client, &server.base(), "person").await;
    let (status, receipt) = send(&client, &server.base(), &admin, question(&b, "k1")).await;
    assert_eq!(status, 201, "{receipt}");
    assert_eq!(receipt["sender_id"], admin);
}

/// Over the sender's bound the send is refused `429 quota_exceeded`, the
/// denial recorded, nothing written.
#[tokio::test]
async fn a_sender_over_its_bound_is_refused_and_the_denial_recorded() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, _, a, b) = tenant_with_two_roles(&client, &server.base(), "quota").await;
    sqlx::query(
        "UPDATE usage_quotas SET ceiling = 1 WHERE scope_kind = 'sender' AND scope_id = $1",
    )
    .bind(&a)
    .execute(&pool)
    .await
    .expect("narrow the bound");

    let (first, _) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    assert_eq!(first, 201);
    let (second, answer) = send(&client, &server.base(), &a, question(&b, "k2")).await;
    assert_eq!(second, 429, "{answer}");
    assert_eq!(answer["code"], "quota_exceeded");
    let denials = count(
        &pool,
        "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id \
         WHERE q.scope_kind = 'sender' AND q.scope_id = $1 AND e.kind = 'denial'",
        &a,
    )
    .await;
    assert_eq!(denials, 1);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id = $1",
            &a
        )
        .await,
        1
    );
}

/// A body is one byte to 64 KiB, in bytes; the table holds the same bound.
#[tokio::test]
async fn a_body_is_at_most_sixty_four_kibibytes() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "bound").await;
    let full = "a".repeat(64 * 1024);
    let (status, receipt) = send(
        &client,
        &server.base(),
        &a,
        json!({ "recipient_role": b, "kind": "other", "body": full, "idempotency_key": "full" }),
    )
    .await;
    assert_eq!(status, 201, "{receipt}");
    let over = "a".repeat(64 * 1024 + 1);
    let (status, answer) = send(
        &client,
        &server.base(),
        &a,
        json!({ "recipient_role": b, "kind": "other", "body": over, "idempotency_key": "over" }),
    )
    .await;
    assert_eq!(status, 400, "{answer}");
    assert_eq!(answer["code"], "invalid_command");
    assert_eq!(
        answer["message"],
        "body is 65537 bytes; a message holds at most 65536"
    );
    let (status, answer) = send(
        &client,
        &server.base(),
        &a,
        json!({ "recipient_role": b, "kind": "other", "body": "x", "expires_in_seconds": 0, "idempotency_key": "ttl" }),
    )
    .await;
    assert_eq!(status, 400, "{answer}");
    assert_eq!(
        answer["message"],
        "expires_in_seconds must be between 1 and 31536000 (365 days); got 0"
    );

    let refused = sqlx::query(
        "INSERT INTO role_messages (message_id, tenant_id, sender_id, recipient_role, kind, body, \
         idempotency_key, created_at, expires_at) \
         VALUES ('msg_over', $1, $2, $3, 'other', repeat('a', 65537), 'k', now(), now() + interval '1 day')",
    )
    .bind(&tenant)
    .bind(&a)
    .bind(&b)
    .execute(&pool)
    .await
    .expect_err("the table holds the bound");
    let code = refused
        .as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.to_string());
    assert_eq!(code.as_deref(), Some("23514"), "{refused}");
}

/// A redelivery with the same key and message is answered with the stored one
/// and consumes nothing; the same key on a different message is a conflict.
#[tokio::test]
async fn a_redelivery_is_answered_once_and_a_reused_key_conflicts() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, _, a, b) = tenant_with_two_roles(&client, &server.base(), "replay").await;
    let (status, first) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    assert_eq!(status, 201);
    let (status, again) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["replayed"], true);
    assert_eq!(again["message_id"], first["message_id"]);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id = $1",
            &a
        )
        .await,
        1
    );
    let uses = count(
        &pool,
        "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id \
         WHERE q.scope_kind = 'sender' AND q.scope_id = $1",
        &a,
    )
    .await;
    assert_eq!(uses, 1, "the redelivery consumed nothing");

    let mut changed = question(&b, "k1");
    changed["body"] = json!("a different question");
    let (status, answer) = send(&client, &server.base(), &a, changed).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["code"], "idempotency_mismatch");
}

/// A reply names a message its sender received; one it neither sent nor
/// received is refused like one that does not exist. An invitation is never
/// sent by a principal.
#[tokio::test]
async fn a_reply_answers_a_message_its_sender_received() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "reply").await;
    let c = enroll(
        &client,
        &server.base(),
        json!({ "kind": "role", "name": "c-reply", "tenant_id": tenant }),
    )
    .await;
    let c = c["principal_id"].as_str().unwrap();

    let (_, asked) = send(&client, &server.base(), &a, question(&b, "q")).await;
    let asked = asked["message_id"].as_str().unwrap();
    let (status, replied) = send(
        &client,
        &server.base(),
        &b,
        json!({ "recipient_role": a, "kind": "reply", "body": "the parser", "reply_to": asked, "idempotency_key": "r" }),
    )
    .await;
    assert_eq!(status, 201, "{replied}");
    assert_eq!(replied["reply_to"], asked);

    let (status, answer) = send(
        &client,
        &server.base(),
        c,
        json!({ "recipient_role": a, "kind": "reply", "body": "me too", "reply_to": asked, "idempotency_key": "r" }),
    )
    .await;
    assert_eq!(status, 400, "{answer}");
    let (_, missing) = send(
        &client,
        &server.base(),
        c,
        json!({ "recipient_role": a, "kind": "reply", "body": "me too", "reply_to": "msg_none", "idempotency_key": "r2" }),
    )
    .await;
    assert_eq!(
        answer["message"].as_str().unwrap().replace(asked, "ID"),
        missing["message"]
            .as_str()
            .unwrap()
            .replace("msg_none", "ID"),
    );

    let (status, answer) = send(
        &client,
        &server.base(),
        &a,
        json!({ "recipient_role": b, "kind": "invitation", "body": "join", "idempotency_key": "i" }),
    )
    .await;
    assert_eq!(status, 400, "{answer}");
}

/// The tenant's export carries its messages whole: no column is the site's.
#[tokio::test]
async fn a_tenants_messages_travel_with_it_whole() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "export").await;
    let (_, receipt) = send(&client, &server.base(), &a, question(&b, "k1")).await;

    let mut connection = pool.acquire().await.expect("connection");
    let assigned = reasonbraid_server::tenant_export::assigned(&mut connection)
        .await
        .expect("assigned columns");
    assert!(!assigned.contains_key("role_messages"), "{assigned:?}");
    let carried = reasonbraid_server::tenant_export::read_carried(&mut connection, &tenant)
        .await
        .expect("carried rows");
    let rows = &carried["role_messages"];
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["message_id"], receipt["message_id"]);
    for column in [
        "created_at",
        "expires_at",
        "sender_id",
        "recipient_role",
        "body",
        "idempotency_key",
    ] {
        assert!(!rows[0][column].is_null(), "{column} travels");
    }
}

/// A tenant whose boundary was written before `message_send` existed keeps
/// enrolling: the default sets leave the action out instead of exceeding the
/// boundary, and its principals send nothing until the boundary carries it. An
/// explicit request for the action is still refused by name.
#[tokio::test]
async fn a_tenant_whose_boundary_predates_the_action_keeps_enrolling_and_sends_nothing() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let admin = enroll(
        &client,
        &server.base(),
        json!({ "kind": "human", "name": "admin-old" }),
    )
    .await;
    let tenant = admin["tenant_id"].as_str().unwrap().to_string();
    let narrowed = sqlx::query(
        "UPDATE enrollment_boundaries \
         SET permitted_actions = permitted_actions - 'message_send' WHERE tenant_id = $1",
    )
    .bind(&tenant)
    .execute(&pool)
    .await
    .expect("write the boundary as it was before the action");
    assert_eq!(narrowed.rows_affected(), 1);

    let role = enroll(
        &client,
        &server.base(),
        json!({ "kind": "role", "name": "late-role", "tenant_id": tenant }),
    )
    .await;
    let person = enroll(
        &client,
        &server.base(),
        json!({ "kind": "human", "name": "late-person", "tenant_id": tenant }),
    )
    .await;
    for principal in [&role, &person] {
        let id = principal["principal_id"].as_str().unwrap();
        let actions: Value =
            sqlx::query_scalar("SELECT actions FROM authority_grants WHERE subject_id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .expect("the enrolled grant");
        let names: Vec<&str> = actions
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(!names.contains(&"message_send"), "{id}: {names:?}");
        assert!(!names.is_empty(), "{id} keeps the rest of its defaults");
    }
    let (status, answer) = send(
        &client,
        &server.base(),
        role["principal_id"].as_str().unwrap(),
        question(role["principal_id"].as_str().unwrap(), "k1"),
    )
    .await;
    assert_eq!(status, 403, "{answer}");

    let response = client
        .post(format!("{}/v1/enrollments", server.base()))
        .json(&json!({ "kind": "role", "name": "asks", "tenant_id": tenant, "actions": ["thread_contribute", "message_send"] }))
        .send()
        .await
        .expect("enrol request");
    assert_eq!(
        response.status().as_u16(),
        400,
        "an explicit request beyond the boundary is refused"
    );
}
