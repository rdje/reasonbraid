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

#[path = "support/message_refusal_coordination.rs"]
mod refusal_coordination;

use std::sync::{Arc, OnceLock};
use std::{net::SocketAddr, num::NonZeroU32, time::Duration};

use reasonbraid_server::{
    api_router, app::MailboxReminderAge, ca::ensure_server_ca, node_router, CHANNEL_VERSION,
    PRINCIPAL_HEADER,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;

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
        Self::start_with_reminder_age(pool, MailboxReminderAge::default()).await
    }

    async fn start_with_reminder_age(pool: &PgPool, age: MailboxReminderAge) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral loopback port");
        let addr = listener.local_addr().unwrap();
        let ca = Arc::new(ensure_server_ca(pool).await.expect("server CA"));
        let router = api_router(pool.clone())
            .layer(axum::Extension(age))
            .merge(node_router(pool.clone(), ca));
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
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "quota").await;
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

    sqlx::query(
        "UPDATE quota_events e SET at = '1970-01-01 UTC' \
         FROM usage_quotas q WHERE e.quota_id = q.quota_id AND q.tenant_id = $1 \
           AND q.scope_kind = 'sender' AND q.scope_id = $2 AND e.kind = 'use'",
    )
    .bind(&tenant)
    .bind(&a)
    .execute(&pool)
    .await
    .expect("age the sender's committed use");
    for (window, key) in [(i64::MAX, "huge-window"), (315_360_000_000, "bc-window")] {
        sqlx::query(
            "UPDATE usage_quotas SET window_seconds = $3 \
             WHERE tenant_id = $1 AND scope_kind = 'sender' AND scope_id = $2",
        )
        .bind(&tenant)
        .bind(&a)
        .bind(window)
        .execute(&pool)
        .await
        .expect("configure a supported positive quota age");
        let (status, answer) = send(&client, &server.base(), &a, question(&b, key)).await;
        assert_eq!(
            status, 429,
            "the old use is inside the wide window: {answer}"
        );
        assert_eq!(answer["code"], "quota_exceeded");
    }
    let denials = count(
        &pool,
        "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id \
         WHERE q.scope_kind = 'sender' AND q.scope_id = $1 AND e.kind = 'denial'",
        &a,
    )
    .await;
    assert_eq!(denials, 3);
    sqlx::query(
        "UPDATE usage_quotas SET window_seconds = 3600 \
         WHERE tenant_id = $1 AND scope_kind = 'sender' AND scope_id = $2",
    )
    .bind(&tenant)
    .bind(&a)
    .execute(&pool)
    .await
    .expect("restore the ordinary one-hour window");
    let (status, answer) = send(&client, &server.base(), &a, question(&b, "ordinary-window")).await;
    assert_eq!(
        status, 201,
        "the old use is outside the restored window: {answer}"
    );
}

/// A real send waits for its exact sender-quota row while the original grant
/// expires. Authorization must use the advancing database clock after that wait.
#[tokio::test]
async fn a_send_waiting_on_sender_quota_rechecks_grant_expiry() {
    use std::time::{Duration, Instant};

    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, sender, recipient) =
        tenant_with_two_roles(&client, &server.base(), "send-wait").await;
    let sender_actor = reasonbraid_core::actor_handle_for_subject(
        &reasonbraid_core::GrantSubject::Role(sender.parse().unwrap()),
    )
    .to_string();
    let recipient_actor = reasonbraid_core::actor_handle_for_subject(
        &reasonbraid_core::GrantSubject::Role(recipient.parse().unwrap()),
    )
    .to_string();
    let mut blocker = reasonbraid_server::db::begin(&pool).await.unwrap();
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE")
        .bind(&tenant).bind(&sender).fetch_one(&mut *blocker).await.unwrap();
    // Fixture attenuation of the existing enrolled role's grants, not a new
    // authority/provisioning API or a claim of legitimate administrative issuance.
    let expiries: Vec<OffsetDateTime> = sqlx::query_scalar(
        "WITH at AS MATERIALIZED (SELECT clock_timestamp()+interval '3 seconds' AS expires)
         UPDATE authority_grants g SET expires_at=at.expires FROM at
         WHERE g.tenant_id=$1 AND g.subject_kind='role' AND g.subject_id=$2
         RETURNING g.expires_at",
    )
    .bind(&tenant)
    .bind(&sender)
    .fetch_all(&pool)
    .await
    .unwrap();
    let expires = *expiries
        .first()
        .expect("enrolled sender has original grants");
    assert!(expiries.iter().all(|at| *at == expires));
    let waiting_client = client.clone();
    let base = server.base();
    let waiting_sender = sender.clone();
    let waiting_recipient = recipient.clone();
    let request = tokio::spawn(async move {
        send(
            &waiting_client,
            &base,
            &waiting_sender,
            question(&waiting_recipient, "send-after-wait"),
        )
        .await
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let started: OffsetDateTime = loop {
        let started: Option<OffsetDateTime> = sqlx::query_scalar(
            "SELECT query_start FROM pg_stat_activity
             WHERE datname=current_database() AND wait_event_type='Lock'
               AND $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%usage_quotas%' LIMIT 1",
        )
        .bind(blocker_pid)
        .fetch_optional(&pool)
        .await
        .unwrap();
        if let Some(started) = started {
            break started;
        }
        assert!(
            Instant::now() < deadline,
            "send never waited on the actual sender quota"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(
        started < expires,
        "probe must enter quota wait before grant expiry"
    );
    sqlx::query(
        "SELECT pg_sleep(GREATEST(0,EXTRACT(EPOCH FROM($1::TIMESTAMPTZ-clock_timestamp())))+0.02)",
    )
    .bind(expires)
    .execute(&pool)
    .await
    .unwrap();
    let released: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(released >= expires);
    blocker.commit().await.unwrap();
    let (status, answer) = tokio::time::timeout(Duration::from_secs(5), request)
        .await
        .expect("send must finish after quota release")
        .unwrap();
    let allowed = count(&pool,
        "SELECT count(*) FROM authorization_records WHERE action='message_send' AND actor=$1 AND decision='allowed'", &sender_actor).await;
    let denied = count(&pool,
        "SELECT count(*) FROM authorization_records WHERE action='message_send' AND actor=$1 AND decision='denied'", &sender_actor).await;
    let quota = quota_events_of(&pool, &sender).await;
    let messages = count(
        &pool,
        "SELECT count(*) FROM role_messages WHERE sender_id=$1",
        &sender,
    )
    .await;
    println!("send wait witness: started={started} expires={expires} released={released} status={status} allowed={allowed} denied={denied} quota={quota} messages={messages} answer={answer}");
    assert_eq!(status, 403, "grant expired during the quota wait: {answer}");
    assert_eq!(answer["code"], "unauthorized");
    assert_eq!((allowed, denied, quota, messages), (0, 1, 0, 0));
    let decided: OffsetDateTime = sqlx::query_scalar(
        "SELECT decided_at FROM authorization_records WHERE action='message_send' AND actor=$1",
    )
    .bind(&sender_actor)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        decided >= released,
        "authorization must use post-wait database time"
    );

    // A different, still-authorized sender keeps ordinary send/replay and quota
    // denial semantics. Replaying consumes no extra authorization or quota event.
    let draft = question(&sender, "live-send");
    let (status, first) = send(&client, &server.base(), &recipient, draft.clone()).await;
    assert_eq!(status, 201, "{first}");
    let (status, replay) = send(&client, &server.base(), &recipient, draft).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["message_id"], first["message_id"]);
    assert_eq!(quota_events_of(&pool, &recipient).await, 1);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM authorization_records WHERE action='message_send' AND actor=$1",
            &recipient_actor
        )
        .await,
        1
    );
    sqlx::query("UPDATE usage_quotas SET ceiling=1 WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2")
        .bind(&tenant).bind(&recipient).execute(&pool).await.unwrap();
    let (status, answer) = send(
        &client,
        &server.base(),
        &recipient,
        question(&sender, "quota-exhausted"),
    )
    .await;
    assert_eq!(status, 429, "{answer}");
    assert_eq!(answer["code"], "quota_exceeded");
    assert_eq!(quota_events_of(&pool, &recipient).await, 2);
    assert_eq!(count(&pool,
        "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id=e.quota_id WHERE q.scope_kind='sender' AND q.scope_id=$1 AND e.kind='denial'", &recipient).await, 1);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id=$1",
            &recipient
        )
        .await,
        1
    );

    // Captured missing configuration remains fail-closed after authorization;
    // it cannot record an event referencing a nonexistent quota row.
    let unconfigured = enroll(
        &client,
        &server.base(),
        json!({
            "kind":"role","name":"send-no-quota","tenant_id":tenant
        }),
    )
    .await;
    let unconfigured = unconfigured["principal_id"].as_str().unwrap();
    let removed = sqlx::query(
        "DELETE FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2",
    )
    .bind(&tenant)
    .bind(unconfigured)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(removed.rows_affected(), 1);
    let events_before: i64 = sqlx::query_scalar("SELECT count(*) FROM quota_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (status, answer) = send(
        &client,
        &server.base(),
        unconfigured,
        question(&recipient, "no-quota"),
    )
    .await;
    assert_eq!(status, 503, "{answer}");
    assert_eq!(answer["code"], "quota_unconfigured");
    let events_after: i64 = sqlx::query_scalar("SELECT count(*) FROM quota_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(events_after, events_before);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id=$1",
            unconfigured
        )
        .await,
        0
    );
    let unconfigured_actor = reasonbraid_core::actor_handle_for_subject(
        &reasonbraid_core::GrantSubject::Role(unconfigured.parse().unwrap()),
    )
    .to_string();
    assert_eq!(count(&pool,
        "SELECT count(*) FROM authorization_records WHERE action='message_send' AND actor=$1 AND decision='allowed'", &unconfigured_actor).await, 1);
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

/// U+0000 is valid JSON but is not storable PostgreSQL text. Invalid message
/// content must be refused as input, without authorization/quota/message effects.
#[tokio::test]
async fn a_message_body_with_nul_is_refused_before_any_send_effect() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "nul-body").await;

    async fn effects(pool: &PgPool, tenant: &str, sender: &str) -> (i64, i64, i64) {
        (
            count(pool, "SELECT count(*) FROM authorization_records WHERE tenant_id = $1 AND action = 'message_send'", tenant).await,
            count(pool, "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id WHERE q.scope_kind = 'sender' AND q.scope_id = $1", sender).await,
            count(pool, "SELECT count(*) FROM role_messages WHERE sender_id = $1", sender).await,
        )
    }
    let before = effects(&pool, &tenant, &a).await;
    let mut responses = Vec::new();
    for (index, body) in [
        "\0".to_owned(),
        "before\0after".to_owned(),
        "x".repeat(65535) + "\0",
    ]
    .into_iter()
    .enumerate()
    {
        let response = send(
            &client,
            &server.base(),
            &a,
            json!({
                "recipient_role": b, "kind": "other", "body": body,
                "idempotency_key": format!("nul-{index}")
            }),
        )
        .await;
        let after = effects(&pool, &tenant, &a).await;
        eprintln!("nul-body case={index}: response={response:?}, effects_before={before:?}, effects_after={after:?}");
        assert_eq!(
            after, before,
            "invalid content must not create send effects"
        );
        responses.push(response);
    }
    for (status, answer) in responses {
        assert_eq!(status, 400, "{answer}");
        assert_eq!(answer["code"], "unrepresentable_input");
        assert_eq!(
            answer["message"],
            "the input holds a character the store cannot represent (U+0000); the same input will be refused again"
        );
    }

    let body = "é\n中\t🙂";
    let (status, receipt) = send(
        &client,
        &server.base(),
        &a,
        json!({
            "recipient_role": b, "kind": "other", "body": body, "idempotency_key": "unicode"
        }),
    )
    .await;
    assert_eq!(status, 201, "{receipt}");
    let stored: String = sqlx::query_scalar("SELECT body FROM role_messages WHERE message_id = $1")
        .bind(receipt["message_id"].as_str().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        stored, body,
        "valid Unicode and whitespace are not normalized"
    );
    let after = effects(&pool, &tenant, &a).await;
    assert_eq!(after, (before.0 + 1, before.1 + 1, before.2 + 1));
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
    assert_eq!(again["created_at"], first["created_at"]);
    assert_eq!(again["expires_at"], first["expires_at"]);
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
    let mut changed_ttl = question(&b, "k1");
    changed_ttl["expires_in_seconds"] = json!(60);
    let (status, answer) = send(&client, &server.base(), &a, changed_ttl).await;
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

// ── Reading and acknowledging (`PARTICIPATION.2.3`) ──────────────────────────

async fn read(client: &reqwest::Client, base: &str, reader: &str, path: &str) -> (u16, Value) {
    let response = client
        .get(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, reader)
        .send()
        .await
        .expect("read request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("read json"))
}

fn ack_request(
    client: &reqwest::Client,
    base: &str,
    reader: &str,
    id: &str,
) -> reqwest::RequestBuilder {
    client
        .post(format!("{base}/v1/messages/{id}/ack"))
        .header(PRINCIPAL_HEADER, reader)
}

async fn ack(client: &reqwest::Client, base: &str, reader: &str, id: &str) -> (u16, Value) {
    let response = ack_request(client, base, reader, id)
        .send()
        .await
        .expect("ack request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("ack json"))
}

fn ids(page: &Value) -> Vec<String> {
    page["messages"]
        .as_array()
        .expect("a page lists messages")
        .iter()
        .map(|m| m["message_id"].as_str().unwrap().to_owned())
        .collect()
}

/// The recipient reads what waits for it, oldest first, whole, page by page.
#[tokio::test]
async fn a_role_reads_its_waiting_messages_oldest_first_page_by_page() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, _, a, b) = tenant_with_two_roles(&client, &server.base(), "read").await;
    let mut sent = Vec::new();
    for key in ["k1", "k2", "k3"] {
        let (status, receipt) = send(&client, &server.base(), &a, question(&b, key)).await;
        assert_eq!(status, 201, "{receipt}");
        sent.push(receipt["message_id"].as_str().unwrap().to_owned());
    }

    let (status, first) = read(&client, &server.base(), &b, "/v1/messages?limit=2").await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(ids(&first), sent[..2].to_vec(), "oldest first");
    assert_eq!(
        first["next"], sent[1],
        "a full page names where the next starts"
    );
    assert_eq!(first["messages"][0]["body"], "which build broke?");
    assert_eq!(first["messages"][0]["sender_id"], a);
    let (status, second) = read(
        &client,
        &server.base(),
        &b,
        &format!("/v1/messages?limit=2&after={}", sent[1]),
    )
    .await;
    assert_eq!(status, 200, "{second}");
    assert_eq!(ids(&second), sent[2..].to_vec());
    assert!(second["next"].is_null(), "a short page is the end");

    for limit in ["0", "201"] {
        let (status, answer) = read(
            &client,
            &server.base(),
            &b,
            &format!("/v1/messages?limit={limit}"),
        )
        .await;
        assert_eq!(status, 400, "{limit}: {answer}");
    }
}

/// ⛔ The class-1 control for reading: a mailbox is its role's alone. Another
/// role of the same tenant, a role of another tenant and a person read none
/// of it; a page may not start after another reader's message, which is
/// answered as one that does not exist; and nobody acknowledges for another.
#[tokio::test]
async fn a_mailbox_is_read_and_acknowledged_by_its_role_alone() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &server.base(), "own").await;
    let c = enroll(
        &client,
        &server.base(),
        json!({ "kind": "role", "name": "c-own", "tenant_id": tenant }),
    )
    .await;
    let c = c["principal_id"].as_str().unwrap().to_owned();
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &server.base(), "own-two").await;
    let (_, receipt) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    let id = receipt["message_id"].as_str().unwrap().to_owned();
    let target_path = format!("/v1/messages/{id}/reply-target");
    let (status, target) = read(&client, &server.base(), &b, &target_path).await;
    assert_eq!(status, 200, "{target}");
    assert_eq!(target, json!({"message_id":id,"sender_id":a}));
    let (status, denied) = read(&client, &server.base(), &admin, &target_path).await;
    assert_eq!(status, 403, "{denied}");
    for outsider in [&a, &c, &foreign] {
        let hidden = read(&client, &server.base(), outsider, &target_path).await;
        let absent = read(
            &client,
            &server.base(),
            outsider,
            "/v1/messages/msg_none/reply-target",
        )
        .await;
        assert_eq!(hidden.0, 404, "{}", hidden.1);
        assert_eq!(hidden, absent);
    }
    let (_, sent) = read(&client, &server.base(), &a, "/v1/messages/sent").await;
    assert_eq!(sent["messages"][0]["state"], "queued");
    assert!(sent["messages"][0].get("opened_at").is_none());

    for reader in [&c, &foreign] {
        let (status, page) = read(&client, &server.base(), reader, "/v1/messages").await;
        assert_eq!(status, 200, "{page}");
        assert!(
            ids(&page).is_empty(),
            "{reader} reads none of another's mailbox"
        );
    }
    let (status, answer) = read(&client, &server.base(), &admin, "/v1/messages").await;
    assert_eq!(status, 403, "{answer}");

    let (theirs, theirs_answer) = read(
        &client,
        &server.base(),
        &c,
        &format!("/v1/messages?after={id}"),
    )
    .await;
    let (none, none_answer) =
        read(&client, &server.base(), &c, "/v1/messages?after=msg_none").await;
    assert_eq!((theirs, none), (400, 400));
    assert_eq!(
        theirs_answer["message"]
            .as_str()
            .unwrap()
            .replace(&id, "ID"),
        none_answer["message"]
            .as_str()
            .unwrap()
            .replace("msg_none", "ID"),
    );

    for reader in [&c, &foreign] {
        let (theirs, theirs_answer) = ack(&client, &server.base(), reader, &id).await;
        let (none, none_answer) = ack(&client, &server.base(), reader, "msg_none").await;
        assert_eq!((theirs, none), (404, 404), "{theirs_answer}");
        assert_eq!(
            theirs_answer["message"]
                .as_str()
                .unwrap()
                .replace(&id, "ID"),
            none_answer["message"]
                .as_str()
                .unwrap()
                .replace("msg_none", "ID"),
        );
        let forced = ack_request(&client, &server.base(), reader, &id)
            .query(&[("allow_unread", true)])
            .send()
            .await
            .unwrap();
        assert_eq!(forced.status(), 404);
    }
    let acknowledged: Option<String> =
        sqlx::query_scalar("SELECT acknowledged_at::TEXT FROM role_messages WHERE message_id = $1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .expect("the message");
    assert!(
        acknowledged.is_none(),
        "nobody acknowledged for its recipient"
    );
    let (status, inbox) = read(&client, &server.base(), &b, "/v1/messages").await;
    assert_eq!(status, 200);
    assert_eq!(ids(&inbox), vec![id.clone()]);
    assert_eq!(ack(&client, &server.base(), &b, &id).await.0, 200);
    let (_, inbox) = read(&client, &server.base(), &b, "/v1/messages").await;
    assert!(ids(&inbox).is_empty());
    assert_eq!(
        read(&client, &server.base(), &b, &target_path).await,
        (200, target)
    );
}

#[tokio::test]
async fn recipient_read_status_observes_without_opening_mail() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, admin, sender, recipient) = tenant_with_two_roles(&client, &base, "read-status").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "read-status-foreign").await;
    let (_, sent) = send(
        &client,
        &base,
        &sender,
        question(&recipient, "status-original"),
    )
    .await;
    let message = sent["message_id"].as_str().unwrap();
    let path = format!("/v1/messages/{message}/read-status");

    let unread = json!({
        "message_id": message, "opened_at": null, "acknowledged_at": null, "expired": false,
    });
    assert_eq!(
        read(&client, &base, &recipient, &path).await,
        (200, unread.clone())
    );
    assert_eq!(ack(&client, &base, &recipient, message).await.0, 409);
    assert_eq!(read(&client, &base, &recipient, &path).await, (200, unread));
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert!(sent["messages"][0].get("opened_at").is_none());

    assert_eq!(read(&client, &base, &admin, &path).await.0, 403);
    for outsider in [&sender, &foreign] {
        let hidden = read(&client, &base, outsider, &path).await;
        assert_eq!(hidden.0, 404);
        assert_eq!(
            hidden,
            read(
                &client,
                &base,
                outsider,
                "/v1/messages/msg_missing/read-status"
            )
            .await,
        );
    }

    let (status, inbox) = read(&client, &base, &recipient, "/v1/messages").await;
    assert_eq!(status, 200);
    assert_eq!(ids(&inbox), vec![message.to_owned()]);
    let (status, opened) = read(&client, &base, &recipient, &path).await;
    assert_eq!(status, 200);
    assert!(opened["opened_at"].is_string());
    assert!(opened["acknowledged_at"].is_null());
    let (status, acked) = ack(&client, &base, &recipient, message).await;
    assert_eq!(status, 200);
    let (status, retained) = read(&client, &base, &recipient, &path).await;
    assert_eq!(status, 200);
    assert_eq!(retained["opened_at"], opened["opened_at"]);
    assert_eq!(retained["acknowledged_at"], acked["acknowledged_at"]);

    let (_, skipped) = send(
        &client,
        &base,
        &sender,
        question(&recipient, "status-skipped"),
    )
    .await;
    let skipped = skipped["message_id"].as_str().unwrap();
    let forced = ack_request(&client, &base, &recipient, skipped)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(forced.status(), 200);
    let skipped_path = format!("/v1/messages/{skipped}/read-status");
    let (status, skipped) = read(&client, &base, &recipient, &skipped_path).await;
    assert_eq!(status, 200);
    assert!(skipped["opened_at"].is_null());
    assert!(skipped["acknowledged_at"].is_string());

    let (_, expired) = send(
        &client,
        &base,
        &sender,
        question(&recipient, "status-expired"),
    )
    .await;
    let expired = expired["message_id"].as_str().unwrap();
    sqlx::query(
        "UPDATE role_messages SET created_at = now() - INTERVAL '2 minutes', \
                 expires_at = now() - INTERVAL '1 minute' WHERE message_id = $1",
    )
    .bind(expired)
    .execute(&pool)
    .await
    .unwrap();
    let expired_path = format!("/v1/messages/{expired}/read-status");
    assert_eq!(
        read(&client, &base, &recipient, &expired_path).await,
        (
            200,
            json!({
                "message_id": expired, "opened_at": null, "acknowledged_at": null, "expired": true,
            })
        ),
    );
}

/// An acknowledgement takes the message out of the mailbox; the first stands
/// and a repeat is answered with it; the sender sees it acknowledged.
#[tokio::test]
async fn an_acknowledged_message_leaves_the_mailbox_and_its_sender_sees_when() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, _, a, b) = tenant_with_two_roles(&client, &server.base(), "ack").await;
    let (_, receipt) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    let id = receipt["message_id"].as_str().unwrap().to_owned();
    let (_, second) = send(&client, &server.base(), &a, question(&b, "k2")).await;
    let second_id = second["message_id"].as_str().unwrap();
    let (_, metadata) = read(&client, &server.base(), &b, "/v1/messages/metadata").await;
    assert_eq!(ids(&metadata), vec![id.clone(), second_id.to_owned()]);

    for unseen in ids(&metadata) {
        let (status, refusal) = ack(&client, &server.base(), &b, &unseen).await;
        assert_eq!(status, 409, "metadata must not permit ACK: {refusal}");
        assert_eq!(refusal["code"], "invalid_transition");
    }
    let (status, first_page) = read(&client, &server.base(), &b, "/v1/messages?limit=1").await;
    assert_eq!(status, 200);
    assert_eq!(ids(&first_page), vec![id.clone()]);

    let (status, first) = ack(&client, &server.base(), &b, &id).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["state"], "acknowledged");
    assert_eq!(first["replayed"], false);
    let (status, again) = ack(&client, &server.base(), &b, &id).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["replayed"], true);
    assert_eq!(
        again["acknowledged_at"], first["acknowledged_at"],
        "the first stands"
    );

    let (_, page) = read(&client, &server.base(), &b, "/v1/messages/metadata").await;
    assert_eq!(ids(&page), vec![second_id.to_owned()]);
    let (status, refusal) = ack(&client, &server.base(), &b, second_id).await;
    assert_eq!(
        status, 409,
        "the first open must not permit another ACK: {refusal}"
    );

    let forced = ack_request(&client, &server.base(), &b, second_id)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(forced.status(), 200);
    let forced: Value = forced.json().await.unwrap();
    assert_eq!(forced["replayed"], false);
    let (status, replay) = ack(&client, &server.base(), &b, second_id).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["acknowledged_at"], forced["acknowledged_at"]);
    let (_, page) = read(&client, &server.base(), &b, "/v1/messages/metadata").await;
    assert!(ids(&page).is_empty(), "{page}");
    let (status, sent) = read(&client, &server.base(), &a, "/v1/messages/sent").await;
    assert_eq!(status, 200, "{sent}");
    assert_eq!(ids(&sent), vec![id, second_id.to_owned()]);
    assert_eq!(sent["messages"][0]["state"], "acknowledged");
    assert_eq!(
        sent["messages"][0]["acknowledged_at"],
        first["acknowledged_at"]
    );
    assert!(sent["messages"][0].get("body").is_none());
    assert!(sent["messages"][1].get("opened_at").is_none());
}

#[tokio::test]
async fn exact_retained_read_records_only_its_receipt_and_keeps_its_acknowledgement() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, admin, sender, recipient) =
        tenant_with_two_roles(&client, &base, "exact-retained").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "foreign-retained").await;
    let (status, request) = send(&client, &base, &recipient, question(&sender, "checkpoint")).await;
    assert_eq!(status, 201, "{request}");
    let request_id = request["message_id"].as_str().unwrap();
    let draft = json!({
        "kind": "reply",
        "recipient_role": recipient,
        "body": "Checkpoint evidence ready.",
        "reply_to": request_id,
        "idempotency_key": "checkpoint-ready",
    });
    let (status, selected) = send(&client, &base, &sender, draft.clone()).await;
    assert_eq!(status, 201, "{selected}");
    let selected_id = selected["message_id"].as_str().unwrap();
    let (_, other) = send(&client, &base, &sender, question(&recipient, "unrelated")).await;
    let other_id = other["message_id"].as_str().unwrap();
    let exact = async |actor: &str, message: &str, operation: &str| {
        let response = client
            .post(format!("{base}/v1/messages/{message}/{operation}"))
            .header(PRINCIPAL_HEADER, actor)
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        if status == 200 {
            assert_eq!(
                response.headers()[reqwest::header::CACHE_CONTROL],
                "no-store"
            );
        }
        (status, response.json::<Value>().await.unwrap())
    };

    let missing = exact(&recipient, "msg_none", "read").await;
    assert_eq!(missing.0, 404);
    assert_eq!(missing.1["code"], "not_found");
    assert_eq!(exact(&sender, selected_id, "read").await, missing);
    assert_eq!(exact(&foreign, selected_id, "read").await, missing);
    assert_eq!(exact(&admin, selected_id, "read").await.0, 403);
    assert_eq!(
        exact(&recipient, selected_id, "read-acknowledged").await.0,
        404
    );

    let (status, pending) = exact(&recipient, selected_id, "read").await;
    assert_eq!(status, 200, "{pending}");
    assert_eq!(pending["message_id"], selected_id);
    assert_eq!(pending["sender_id"], sender);
    assert_eq!(pending["kind"], "reply");
    assert_eq!(pending["body"], draft["body"]);
    assert_eq!(pending["reply_to"], request_id);
    assert_eq!(pending.get("acknowledged_at"), Some(&Value::Null));
    let (_, queue) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    assert_eq!(
        ids(&queue),
        vec![selected_id.to_owned(), other_id.to_owned()]
    );
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert!(sent["messages"][0]["opened_at"].is_string());
    assert!(sent["messages"][1].get("opened_at").is_none());
    assert_eq!(exact(&recipient, selected_id, "read").await, (200, pending));
    assert_eq!(
        read(&client, &base, &sender, "/v1/messages/sent").await,
        (200, sent)
    );

    let (status, acked) = ack(&client, &base, &recipient, selected_id).await;
    assert_eq!(status, 200, "{acked}");
    let (status, retained) = exact(&recipient, selected_id, "read").await;
    assert_eq!(status, 200, "{retained}");
    assert_eq!(retained["acknowledged_at"], acked["acknowledged_at"]);
    assert_eq!(
        exact(&recipient, selected_id, "read-acknowledged").await,
        (200, retained)
    );
    let (_, queue) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    assert_eq!(ids(&queue), vec![other_id.to_owned()]);

    sqlx::query(
        "UPDATE role_messages SET created_at=NOW()-INTERVAL '2 hours', \
         expires_at=NOW()-INTERVAL '1 hour' WHERE message_id=$1",
    )
    .bind(selected_id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(exact(&recipient, selected_id, "read").await, missing);
}

#[tokio::test]
async fn exact_acknowledged_read_preserves_ack_and_queue_and_obeys_retention_and_scope() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, admin, sender, recipient) =
        tenant_with_two_roles(&client, &base, "recover-ack").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "foreign-ack").await;
    let draft = question(&recipient, "recover");
    let (_, receipt) = send(&client, &base, &sender, draft.clone()).await;
    let id = receipt["message_id"].as_str().unwrap();
    let recover = async |role: &str, message: &str| {
        let response = client
            .post(format!("{base}/v1/messages/{message}/read-acknowledged"))
            .header(PRINCIPAL_HEADER, role)
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        if status == 200 {
            assert_eq!(
                response.headers()[reqwest::header::CACHE_CONTROL],
                "no-store"
            );
        }
        (status, response.json::<Value>().await.unwrap())
    };

    let missing = recover(&recipient, "msg_none").await;
    assert_eq!(missing.0, 404);
    assert_eq!(missing.1["code"], "not_found");
    assert_eq!(recover(&recipient, id).await, missing);
    let acked = ack_request(&client, &base, &recipient, id)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(recover(&sender, id).await, missing);
    assert_eq!(recover(&foreign, id).await, missing);
    assert_eq!(recover(&admin, id).await.0, 403);
    let (_, before_read) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert!(before_read["messages"][0].get("opened_at").is_none());

    let (_, waiting) = send(&client, &base, &sender, question(&recipient, "waiting")).await;
    let (_, queue) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    assert_eq!(ids(&queue), vec![waiting["message_id"].as_str().unwrap()]);
    let (status, restored) = recover(&recipient, id).await;
    assert_eq!(status, 200, "{restored}");
    assert_eq!(restored["message_id"], id);
    assert_eq!(restored["body"], draft["body"]);
    assert_eq!(restored["acknowledged_at"], acked["acknowledged_at"]);
    let (_, after_read) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert!(after_read["messages"][0]["opened_at"].is_string());
    assert_eq!(after_read["messages"][0]["state"], "acknowledged");
    assert_eq!(recover(&recipient, id).await, (200, restored));
    let (_, after_retry) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert_eq!(after_retry, after_read);
    assert_eq!(
        read(&client, &base, &recipient, "/v1/messages/metadata").await,
        (200, queue)
    );

    sqlx::query(
        "UPDATE role_messages SET created_at=NOW()-INTERVAL '2 hours', \
         expires_at=NOW()-INTERVAL '1 hour' WHERE message_id=$1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(recover(&recipient, id).await, missing);
    let waiting_id = waiting["message_id"].as_str().unwrap();
    assert_eq!(recover(&recipient, waiting_id).await, missing);
    sqlx::query("DELETE FROM role_messages WHERE message_id=$1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(recover(&recipient, id).await, missing);
    let retired = client
        .post(format!("{base}/v1/admin/roles/{recipient}/retire"))
        .header(PRINCIPAL_HEADER, &admin)
        .json(&json!({"tenant_id":tenant,"reason":"test decommissioning"}))
        .send()
        .await
        .unwrap();
    assert!(
        retired.status().is_success(),
        "{}",
        retired.text().await.unwrap()
    );
    assert_eq!(recover(&recipient, waiting_id).await.0, 403);
}

#[tokio::test]
async fn reading_message_content_records_the_sender_receipt_independently_of_ack() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, _, sender, recipient) =
        tenant_with_two_roles(&client, &base, "read-receipt").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "other-receipt").await;
    let (_, preferences) = read(&client, &base, &recipient, "/v1/messages/preferences").await;
    assert_eq!(preferences, json!({"read_receipts": true}));

    let (status, first) = send(&client, &base, &sender, question(&recipient, "shared")).await;
    assert_eq!(status, 201, "{first}");
    let first_id = first["message_id"].as_str().unwrap();
    let (_, metadata) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    assert_eq!(ids(&metadata), vec![first_id]);
    assert!(metadata["messages"][0].get("body").is_none());
    let head = client
        .head(format!("{base}/v1/messages"))
        .header(PRINCIPAL_HEADER, &recipient)
        .send()
        .await
        .unwrap();
    assert_eq!(head.status(), 200);
    assert!(head.bytes().await.unwrap().is_empty());
    assert!(
        read(&client, &base, &sender, "/v1/messages/sent").await.1["messages"][0]
            .get("opened_at")
            .is_none()
    );

    let open = |role: &str, id: &str| {
        client
            .post(format!("{base}/v1/messages/{id}/open"))
            .header(PRINCIPAL_HEADER, role)
            .send()
    };
    for role in [&sender, &foreign] {
        let response = open(role, first_id).await.unwrap();
        assert_eq!(response.status().as_u16(), 404);
    }

    // The preference saved by an older build cannot suppress a new receipt.
    sqlx::query("UPDATE agent_roles SET mailbox_read_receipts = FALSE WHERE role_id = $1")
        .bind(&recipient)
        .execute(&pool)
        .await
        .unwrap();
    let ((status, inbox), (replay_status, repeated_inbox)) = tokio::join!(
        read(&client, &base, &recipient, "/v1/messages"),
        read(&client, &base, &recipient, "/v1/messages"),
    );
    assert_eq!((status, replay_status), (200, 200));
    assert_eq!(inbox, repeated_inbox);
    assert_eq!(ids(&inbox), vec![first_id]);
    assert!(inbox["messages"][0]["body"].is_string());
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert!(sent["messages"][0]["opened_at"].is_string());
    for field in ["created_at", "expires_at"] {
        assert_eq!(inbox["messages"][0][field], first[field]);
        assert_eq!(sent["messages"][0][field], first[field]);
    }

    let response = open(&recipient, first_id).await.unwrap();
    assert_eq!(response.status().as_u16(), 200);
    let first_open: Value = response.json().await.unwrap();
    assert_eq!(first_open["read_receipt_shared"], true);
    assert_eq!(first_open["replayed"], true);
    assert_eq!(first_open["opened_at"], sent["messages"][0]["opened_at"]);
    let replay: Value = open(&recipient, first_id)
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(replay["opened_at"], first_open["opened_at"]);
    assert_eq!(replay["replayed"], true);
    let (_, inbox) = read(&client, &base, &recipient, "/v1/messages").await;
    assert_eq!(ids(&inbox), vec![first_id]);
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert_eq!(sent["messages"][0]["opened_at"], first_open["opened_at"]);
    assert_eq!(sent["messages"][0]["state"], "queued");
    let (status, first_ack) = ack(&client, &base, &recipient, first_id).await;
    assert_eq!(status, 200);
    let (created_at, expires_at, opened_at, acknowledged_at): (
        time::OffsetDateTime,
        time::OffsetDateTime,
        time::OffsetDateTime,
        time::OffsetDateTime,
    ) = sqlx::query_as(
        "SELECT created_at, expires_at, opened_at, acknowledged_at FROM role_messages \
             WHERE tenant_id = $1 AND recipient_role = $2 AND message_id = $3",
    )
    .bind(&tenant)
    .bind(&recipient)
    .bind(first_id)
    .fetch_one(&pool)
    .await
    .expect("the stored message dates");
    for (wire, stored) in [
        (&first["created_at"], created_at),
        (&first["expires_at"], expires_at),
        (&first_open["opened_at"], opened_at),
        (&first_ack["acknowledged_at"], acknowledged_at),
    ] {
        let wire = wire.as_str().unwrap();
        assert!(wire.ends_with("+00:00"), "{wire}");
        let received: reasonbraid_core::UtcTimestamp = wire.parse().unwrap();
        assert_eq!(received.unix_nanoseconds(), stored.unix_timestamp_nanos());
    }

    let set = |enabled| {
        client
            .put(format!("{base}/v1/messages/preferences"))
            .header(PRINCIPAL_HEADER, &recipient)
            .json(&json!({"read_receipts": enabled}))
            .send()
    };
    let response = set(false).await.unwrap();
    assert_eq!(response.status().as_u16(), 400);
    assert_eq!(set(true).await.unwrap().status().as_u16(), 200);
    let (_, private) = send(&client, &base, &sender, question(&recipient, "private")).await;
    let private_id = private["message_id"].as_str().unwrap();
    let private_at: time::OffsetDateTime = sqlx::query_scalar(
        "UPDATE role_messages SET created_at = now() - INTERVAL '2 seconds', \
         opened_at = now() - INTERVAL '1 second' WHERE message_id = $1 RETURNING opened_at",
    )
    .bind(private_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    let entries = sent["messages"].as_array().unwrap();
    let shared = entries
        .iter()
        .find(|row| row["message_id"] == first_id)
        .unwrap();
    let private = entries
        .iter()
        .find(|row| row["message_id"] == private_id)
        .unwrap();
    assert_eq!(shared["state"], "acknowledged");
    assert_eq!(shared["opened_at"], first_open["opened_at"]);
    assert!(private.get("opened_at").is_none());
    let (_, reread) = read(&client, &base, &recipient, "/v1/messages").await;
    assert_eq!(ids(&reread), vec![private_id]);
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    let shared_reread = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["message_id"] == private_id)
        .unwrap();
    let public_at: reasonbraid_core::UtcTimestamp = shared_reread["opened_at"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(public_at.unix_nanoseconds() > private_at.unix_timestamp_nanos());

    let (_, expired) = send(&client, &base, &sender, question(&recipient, "expired")).await;
    let expired_id = expired["message_id"].as_str().unwrap();
    sqlx::query(
        "UPDATE role_messages SET created_at = now() - interval '2 days', \
         expires_at = now() - interval '1 day' WHERE message_id = $1",
    )
    .bind(expired_id)
    .execute(&pool)
    .await
    .unwrap();
    let response = open(&recipient, expired_id).await.unwrap();
    assert_eq!(response.status().as_u16(), 409);
    let (status, expired_ack) = ack(&client, &base, &recipient, expired_id).await;
    assert_eq!(status, 409);
    assert!(expired_ack["message"]
        .as_str()
        .unwrap()
        .contains("expired before acknowledgement"));
}

#[tokio::test]
async fn inbox_cutoff_selects_only_older_unopened_messages_for_the_recipient() {
    use time::{format_description::well_known::Rfc3339, macros::offset, Duration, OffsetDateTime};

    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, _, sender, recipient) = tenant_with_two_roles(&client, &base, "unopened").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "unopened-foreign").await;
    let cutoff: OffsetDateTime = sqlx::query_scalar(
        "SELECT date_trunc('second', now() - INTERVAL '30 minutes') + INTERVAL '0.123456 seconds'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut messages = std::collections::BTreeMap::new();
    for (name, age) in [
        ("expired", -Duration::minutes(40)),
        ("opened", -Duration::minutes(30)),
        ("acknowledged", -Duration::minutes(20)),
        ("oldest", -Duration::minutes(10)),
        ("second", -Duration::microseconds(1)),
        ("boundary", Duration::ZERO),
        ("new", Duration::minutes(1)),
    ] {
        let (status, receipt) = send(&client, &base, &sender, question(&recipient, name)).await;
        assert_eq!(status, 201, "{receipt}");
        let id = receipt["message_id"].as_str().unwrap();
        let expires_at = if name == "expired" {
            cutoff
        } else {
            cutoff + Duration::days(1)
        };
        sqlx::query(
            "UPDATE role_messages SET created_at = $2, expires_at = $3 WHERE message_id = $1",
        )
        .bind(id)
        .bind(cutoff + age)
        .bind(expires_at)
        .execute(&pool)
        .await
        .unwrap();
        messages.insert(name, id.to_owned());
    }
    let (status, other_recipient) =
        send(&client, &base, &recipient, question(&sender, "other-role")).await;
    assert_eq!(status, 201, "{other_recipient}");
    let opened = client
        .post(format!("{base}/v1/messages/{}/open", messages["opened"]))
        .header(PRINCIPAL_HEADER, &recipient)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(opened["read_receipt_shared"], true);
    assert_eq!(
        ack_request(&client, &base, &recipient, &messages["acknowledged"])
            .query(&[("allow_unread", true)])
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    let (_, before) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    let (_, sent_before) = read(&client, &base, &sender, "/v1/messages/sent").await;

    let cutoff = cutoff.to_offset(offset!(+2:30)).format(&Rfc3339).unwrap();
    let filtered = |role: &str, after: Option<&str>| {
        let request = client
            .get(format!("{base}/v1/messages/metadata"))
            .header(PRINCIPAL_HEADER, role)
            .query(&[("unopened_before", cutoff.as_str()), ("limit", "1")]);
        match after {
            Some(id) => request.query(&[("after", id)]),
            None => request,
        }
    };
    let mut cursor = None;
    for key in ["oldest", "second"] {
        let page = filtered(&recipient, cursor.as_deref())
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(ids(&page), vec![messages[key].as_str()]);
        cursor = Some(page["next"].as_str().unwrap().to_owned());
    }
    let end = filtered(&recipient, cursor.as_deref())
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(end, json!({"messages": [], "next": null}));
    let foreign_page = filtered(&foreign, None)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(foreign_page, end);
    assert_eq!(
        filtered(&recipient, other_recipient["message_id"].as_str())
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        client
            .get(format!("{base}/v1/messages/sent"))
            .header(PRINCIPAL_HEADER, &sender)
            .query(&[("unopened_before", cutoff.as_str())])
            .send()
            .await
            .unwrap()
            .status(),
        400,
    );
    let (_, after) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    let (_, sent_after) = read(&client, &base, &sender, "/v1/messages/sent").await;
    assert_eq!(after, before);
    assert_eq!(sent_after, sent_before);
}

struct MailboxEvents {
    response: reqwest::Response,
    pending: Vec<u8>,
}

impl MailboxEvents {
    async fn connect(client: &reqwest::Client, base: &str, role: &str) -> Self {
        Self::connect_to(client, &format!("{base}/v1/messages/events"), role).await
    }

    async fn connect_to(client: &reqwest::Client, url: &str, role: &str) -> Self {
        let response = client
            .get(url)
            .header(PRINCIPAL_HEADER, role)
            .header("Accept", "text/event-stream")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        let mut events = Self {
            response,
            pending: Vec::new(),
        };
        assert_eq!(events.next().await, ("ready".into(), json!({})));
        events
    }

    async fn next(&mut self) -> (String, Value) {
        tokio::time::timeout(Duration::from_secs(5), self.next_non_heartbeat())
            .await
            .expect("mailbox event")
    }

    async fn next_non_heartbeat(&mut self) -> (String, Value) {
        loop {
            if let Some(end) = self.pending.windows(2).position(|bytes| bytes == b"\n\n") {
                let frame = String::from_utf8(self.pending.drain(..end + 2).collect()).unwrap();
                let mut lines = frame.lines();
                let name = lines.next().unwrap().strip_prefix("event: ").unwrap();
                if name != "heartbeat" {
                    let data = lines.next().unwrap().strip_prefix("data: ").unwrap();
                    return (name.to_owned(), serde_json::from_str(data).unwrap());
                }
            } else {
                self.pending
                    .extend(self.response.chunk().await.unwrap().expect("open stream"));
            }
        }
    }
}

#[tokio::test]
async fn subscription_checks_require_an_answer_from_the_opted_in_role() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, _, other, recipient) =
        tenant_with_two_roles(&client, &base, "subscription-check").await;
    let (_, _, foreign, _) =
        tenant_with_two_roles(&client, &base, "subscription-check-foreign").await;
    let url = format!("{base}/v1/messages/events/subscription-checks");
    let start = || async {
        client
            .post(&url)
            .header(PRINCIPAL_HEADER, &recipient)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let answer = |role: &str, check_id: &str| {
        client
            .post(format!("{url}/{check_id}"))
            .header(PRINCIPAL_HEADER, role)
            .send()
    };

    let mut ordinary = MailboxEvents::connect(&client, &base, &recipient).await;
    assert_eq!(start().await, json!({"status": "unavailable"}));
    let mut opted_in = MailboxEvents::connect_to(
        &client,
        &format!("{base}/v1/messages/events?subscription_checks=true"),
        &recipient,
    )
    .await;
    let (result, ()) = tokio::join!(start(), async {
        let (event, data) = opted_in.next().await;
        assert_eq!(event, "subscription_check");
        let check_id = data["check_id"].as_str().unwrap();
        assert_eq!(start().await, json!({"status": "busy"}));
        assert_eq!(answer(&other, check_id).await.unwrap().status(), 404);
        assert_eq!(answer(&foreign, check_id).await.unwrap().status(), 404);
        assert_eq!(answer(&recipient, check_id).await.unwrap().status(), 204);
        assert_eq!(answer(&recipient, check_id).await.unwrap().status(), 404);
    });
    assert_eq!(result, json!({"status": "responsive"}));
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(150), ordinary.next())
            .await
            .is_err()
    );

    let (result, expired) = tokio::join!(start(), async {
        let (event, data) = opted_in.next().await;
        assert_eq!(event, "subscription_check");
        data["check_id"].as_str().unwrap().to_owned()
    });
    assert_eq!(result, json!({"status": "timed_out"}));
    assert_eq!(answer(&recipient, &expired).await.unwrap().status(), 404);

    let (result, disconnected) = tokio::join!(start(), async move {
        let (event, data) = opted_in.next().await;
        assert_eq!(event, "subscription_check");
        drop(opted_in);
        data["check_id"].as_str().unwrap().to_owned()
    });
    assert_eq!(result, json!({"status": "unavailable"}));
    assert_eq!(
        answer(&recipient, &disconnected).await.unwrap().status(),
        404
    );
    assert_eq!(start().await, json!({"status": "unavailable"}));
}

#[tokio::test]
async fn unread_reminders_require_a_fresh_answer_and_coalesce_across_scans() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start_with_reminder_age(
        &pool,
        MailboxReminderAge(NonZeroU32::new(60).unwrap()),
    )
    .await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, _, sender, recipient) = tenant_with_two_roles(&client, &base, "reminders").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "reminders-foreign").await;
    let send_old = async |from: &str, to: &str, key: &str| {
        let (status, data) = send(&client, &base, from, question(to, key)).await;
        assert_eq!(status, 201, "{data}");
        let id = data["message_id"].as_str().unwrap().to_owned();
        sqlx::query("UPDATE role_messages SET created_at = now() - INTERVAL '2 minutes' WHERE message_id = $1")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
        id
    };
    let first = send_old(&sender, &recipient, "reminder-first").await;
    let second = send_old(&sender, &recipient, "reminder-second").await;
    let opened_during_check = send_old(&recipient, &sender, "reminder-open-during-check").await;
    assert_eq!(
        send(
            &client,
            &base,
            &sender,
            question(&recipient, "reminder-fresh")
        )
        .await
        .0,
        201
    );
    let (_, inbox_before) = read(&client, &base, &recipient, "/v1/messages/metadata").await;
    let events = format!("{base}/v1/messages/events?subscription_checks=true");
    let answer = |role: &str, id: &str| {
        client
            .post(format!(
                "{base}/v1/messages/events/subscription-checks/{id}"
            ))
            .header(PRINCIPAL_HEADER, role)
            .send()
    };

    let mut ordinary = MailboxEvents::connect(&client, &base, &recipient).await;
    let mut foreign_events = MailboxEvents::connect_to(&client, &events, &foreign).await;
    let mut recipient_events = MailboxEvents::connect_to(&client, &events, &recipient).await;
    let mut sender_events = MailboxEvents::connect_to(&client, &events, &sender).await;
    let wait = Duration::from_secs(25);

    let (kind, data) = tokio::time::timeout(wait, recipient_events.next_non_heartbeat())
        .await
        .expect("recipient check");
    assert_eq!(kind, "subscription_check");
    let id = data["check_id"].as_str().unwrap();
    assert_eq!(answer(&foreign, id).await.unwrap().status(), 404);
    assert!(tokio::time::timeout(
        Duration::from_millis(150),
        recipient_events.next_non_heartbeat()
    )
    .await
    .is_err());
    assert_eq!(answer(&recipient, id).await.unwrap().status(), 204);
    let (kind, data) = recipient_events.next().await;
    assert_eq!(kind, "unread_reminder");
    let cutoff = data["unopened_before"].as_str().unwrap();
    assert_eq!(data, json!({"unopened_before": cutoff}));
    let (_, candidates) = read(
        &client,
        &base,
        &recipient,
        &format!("/v1/messages/metadata?unopened_before={cutoff}"),
    )
    .await;
    assert_eq!(ids(&candidates), vec![first, second]);
    assert_eq!(
        read(&client, &base, &recipient, "/v1/messages/metadata")
            .await
            .1,
        inbox_before
    );
    drop(recipient_events);
    let mut reconnected = MailboxEvents::connect_to(&client, &events, &recipient).await;

    // Let the first check expire. A silent subscription must get a fresh
    // check, rather than a reminder based on the expired one.
    let (kind, first_check) = tokio::time::timeout(wait, sender_events.next_non_heartbeat())
        .await
        .expect("first sender check");
    assert_eq!(kind, "subscription_check");
    let (kind, fresh_check) = tokio::time::timeout(wait, sender_events.next_non_heartbeat())
        .await
        .expect("retry sender check");
    assert_eq!(kind, "subscription_check");
    assert_ne!(first_check, fresh_check);
    assert_eq!(
        answer(&sender, first_check["check_id"].as_str().unwrap())
            .await
            .unwrap()
            .status(),
        404
    );
    client
        .put(format!("{base}/v1/messages/events/preferences"))
        .header(PRINCIPAL_HEADER, &recipient)
        .json(&json!({"read_receipt": false}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    client
        .post(format!("{base}/v1/messages/{opened_during_check}/open"))
        .header(PRINCIPAL_HEADER, &sender)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    assert_eq!(
        answer(&sender, fresh_check["check_id"].as_str().unwrap())
            .await
            .unwrap()
            .status(),
        204
    );

    let quiet = Duration::from_millis(250);
    let (opened, ordinary, foreign, repeated) = tokio::join!(
        tokio::time::timeout(quiet, sender_events.next_non_heartbeat()),
        tokio::time::timeout(quiet, ordinary.next_non_heartbeat()),
        tokio::time::timeout(quiet, foreign_events.next_non_heartbeat()),
        tokio::time::timeout(quiet, reconnected.next_non_heartbeat()),
    );
    assert!(opened.is_err(), "opened mail produced {opened:?}");
    assert!(ordinary.is_err(), "standard stream received {ordinary:?}");
    assert!(foreign.is_err(), "foreign stream received {foreign:?}");
    assert!(repeated.is_err(), "reconnected role received {repeated:?}");
}

#[tokio::test]
async fn a_peer_broadcast_keeps_its_original_scoped_deliveries_on_replay() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, admin, sender, online) = tenant_with_two_roles(&client, &base, "broadcast").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &base, "broadcast-foreign").await;
    let role = async |name, actions| {
        enroll(
            &client,
            &base,
            json!({"kind":"role", "tenant_id":tenant, "name":name, "actions":actions}),
        )
        .await["principal_id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let offline = role("offline", ["message_send"]).await;
    let refused = role("refused", ["message_send"]).await;
    let opted_out = role("opted-out", ["thread_contribute"]).await;
    let retired = role("retired", ["message_send"]).await;
    let preference = format!("{base}/v1/messages/broadcast/preferences");
    let read = client
        .get(&preference)
        .header(PRINCIPAL_HEADER, &opted_out)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    assert_eq!(read.json::<Value>().await.unwrap(), json!({"enabled":true}));
    for _ in 0..2 {
        let changed = client
            .put(&preference)
            .header(PRINCIPAL_HEADER, &opted_out)
            .json(&json!({"enabled":false}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        assert_eq!(
            changed.json::<Value>().await.unwrap(),
            json!({"enabled":false})
        );
    }
    let denied = client
        .get(&preference)
        .header(PRINCIPAL_HEADER, &admin)
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status().as_u16(), 403);
    let response = client
        .put(format!("{base}/v1/messages/refusals/{sender}"))
        .header(PRINCIPAL_HEADER, &refused)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 201);
    let response = client
        .post(format!("{base}/v1/admin/roles/{retired}/retire"))
        .header(PRINCIPAL_HEADER, &admin)
        .json(&json!({"tenant_id":tenant,"reason":"test decommissioning"}))
        .send()
        .await
        .unwrap();
    assert!(
        response.status().is_success(),
        "{}",
        response.text().await.unwrap()
    );

    let post = async |actor: &str, body: &str| {
        let response = client
            .post(format!("{base}/v1/messages/broadcast"))
            .header(PRINCIPAL_HEADER, actor)
            .json(&json!({"body":body,"idempotency_key":"test-broadcast"}))
            .send()
            .await
            .unwrap();
        (
            response.status().as_u16(),
            response.json::<Value>().await.unwrap(),
        )
    };
    let body = "A quiet host is available.\nMerci.";
    assert_eq!(post(&opted_out, body).await.0, 403);
    assert_eq!(post(&admin, body).await.0, 403);
    let mut stream = MailboxEvents::connect(&client, &base, &online).await;
    let (first, second) = tokio::join!(post(&sender, body), post(&sender, body));
    let (received, repeated) = if first.0 == 201 {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(received.0, 201, "{}", received.1);
    let receipt = received.1;
    assert_eq!(receipt["sender_id"], sender);
    let deliveries = receipt["deliveries"].as_array().unwrap();
    assert_eq!(deliveries.len(), 2);
    let by_recipient = |recipient: &str| {
        deliveries
            .iter()
            .find(|row| row["recipient_role"] == recipient)
            .unwrap()
    };
    assert!(by_recipient(&online).get("body").is_none());
    assert_eq!(receipt["refusals"], json!({"recipient_refuses":1}));
    let mut expected = receipt.clone();
    expected["replayed"] = json!(true);
    assert_eq!(repeated, (200, expected.clone()));
    assert_eq!(stream.next().await, ("mailbox_changed".into(), json!({})));

    let late = role("late", ["message_send"]).await;
    assert_eq!(post(&sender, body).await, (200, expected));
    let (status, error) = post(&sender, "changed").await;
    assert_eq!(status, 409);
    assert_eq!(error["code"], "idempotency_mismatch");
    let deliveries_in_store: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT recipient_role, message_id, body FROM role_messages WHERE sender_id = $1",
    )
    .bind(&sender)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(deliveries_in_store.len(), 2);
    for (recipient, message, text) in &deliveries_in_store {
        assert_eq!(by_recipient(recipient)["message_id"], *message);
        assert_eq!(text, body);
    }
    assert_eq!(by_recipient(&offline)["state"], "queued");
    assert!([foreign, refused, opted_out.clone(), retired, late]
        .iter()
        .all(|id| deliveries_in_store
            .iter()
            .all(|(recipient, _, _)| recipient != id)));

    let mut connection = pool.acquire().await.unwrap();
    let carried = reasonbraid_server::tenant_export::read_carried(&mut connection, &tenant)
        .await
        .unwrap();
    assert_eq!(carried["mailbox_broadcast_receipts"].len(), 1);
    assert_eq!(carried["mailbox_broadcast_receipts"][0]["receipt"], receipt);
    assert!(carried["agent_roles"]
        .iter()
        .any(|row| { row["role_id"] == opted_out && row["mailbox_broadcasts_enabled"] == false }));
}

#[tokio::test]
async fn only_committed_shared_opens_notify_the_sending_role() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, _, sender, recipient) = tenant_with_two_roles(&client, &base, "receipt-push").await;
    let (_, _, foreign, foreign_sender) =
        tenant_with_two_roles(&client, &base, "foreign-receipt-push").await;
    let post = async |from: &str, to: &str, key: &str| {
        let (status, message) = send(&client, &base, from, question(to, key)).await;
        assert_eq!(status, 201, "{message}");
        message["message_id"].as_str().unwrap().to_owned()
    };
    let open = async |id: &str| {
        client
            .post(format!("{base}/v1/messages/{id}/open"))
            .header(PRINCIPAL_HEADER, &recipient)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()
    };
    let shared = post(&sender, &recipient, "shared").await;
    let private = post(&sender, &recipient, "private").await;
    let offline = post(&sender, &recipient, "offline").await;
    let mut sending = MailboxEvents::connect(&client, &base, &sender).await;
    let mut receiving = MailboxEvents::connect(&client, &base, &recipient).await;
    let mut elsewhere = MailboxEvents::connect(&client, &base, &foreign).await;
    let mailbox_changed = ("mailbox_changed".to_owned(), json!({}));

    let mut transaction = pool.begin().await.unwrap();
    sqlx::query(
        "UPDATE role_messages SET opened_at = clock_timestamp(), read_receipt_shared = TRUE \
         WHERE message_id = $1",
    )
    .bind(&shared)
    .execute(&mut *transaction)
    .await
    .unwrap();
    post(&recipient, &sender, "while-open-is-uncommitted").await;
    assert_eq!(sending.next().await, mailbox_changed);
    transaction.rollback().await.unwrap();

    sqlx::query("UPDATE role_messages SET opened_at = created_at WHERE message_id = $1")
        .bind(&private)
        .execute(&pool)
        .await
        .unwrap();
    let (_, page) = read(&client, &base, &recipient, "/v1/messages?limit=1").await;
    assert_eq!(ids(&page), vec![shared.as_str()]);
    let shared_open = open(&shared).await;
    assert_eq!(shared_open["replayed"], true);
    assert_eq!(
        sending.next().await,
        (
            "read_receipt".into(),
            json!({"message_id": shared, "opened_at": shared_open["opened_at"]}),
        )
    );
    assert_eq!(open(&shared).await["replayed"], true);
    assert_eq!(ack(&client, &base, &recipient, &shared).await.0, 200);
    let (_, page) = read(&client, &base, &recipient, "/v1/messages?limit=1").await;
    assert_eq!(ids(&page), vec![private.as_str()]);
    let private_reread = open(&private).await;
    assert_eq!(private_reread["replayed"], true);
    assert_eq!(
        sending.next().await,
        (
            "read_receipt".into(),
            json!({"message_id": private, "opened_at": private_reread["opened_at"]})
        ),
    );

    // Each ordinary mailbox notification follows the tested database actions.
    // The next event must be its own delivery, even on the two other streams.
    post(&recipient, &sender, "after-shared-replay").await;
    post(&sender, &recipient, "recipient-stream-barrier").await;
    post(&foreign_sender, &foreign, "foreign-stream-barrier").await;
    assert_eq!(sending.next().await, mailbox_changed);
    assert_eq!(receiving.next().await, mailbox_changed);
    assert_eq!(elsewhere.next().await, mailbox_changed);

    drop(sending);
    let offline_open = open(&offline).await;
    let _reconnected = MailboxEvents::connect(&client, &base, &sender).await;
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    let messages = sent["messages"].as_array().unwrap();
    let offline_entry = messages
        .iter()
        .find(|message| message["message_id"] == offline)
        .unwrap();
    assert_eq!(offline_entry["opened_at"], offline_open["opened_at"]);
}

#[tokio::test]
async fn committed_peer_names_notify_every_stream_in_the_same_tenant() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, _, author, reader) = tenant_with_two_roles(&client, &base, "peer-name").await;
    let (_, _, foreign, foreign_sender) =
        tenant_with_two_roles(&client, &base, "foreign-peer-name").await;
    let additional = enroll(
        &client,
        &base,
        json!({"kind":"role", "tenant_id":tenant, "name":"other-name-reader"}),
    )
    .await;
    let additional = additional["principal_id"].as_str().unwrap();

    let path = format!("/v1/profiles/{author}");
    let publish = async |label: &str, purpose: &str, visibility: &str| {
        let response = client
            .put(format!("{base}{path}"))
            .header(PRINCIPAL_HEADER, &author)
            .json(&json!({"display_label":label, "purpose":purpose,
                         "visibility":{"display_label":visibility}}))
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        let body: Value = response.json().await.unwrap();
        assert_eq!(status, 200, "{body}");
        body["version"].as_i64().unwrap()
    };
    let signal = |version| {
        (
            "peer_name_changed".to_owned(),
            json!({"role_id": author, "profile_version": version}),
        )
    };
    let mut first = MailboxEvents::connect(&client, &base, &reader).await;
    let mut second = MailboxEvents::connect(&client, &base, additional).await;
    let mut outside = MailboxEvents::connect(&client, &base, &foreign).await;

    publish("Private first name", "trial", "self_only").await;
    let first_visible = publish("reasonbraid-peer", "trial", "tenant").await;
    assert_eq!(first.next().await, signal(first_visible));
    assert_eq!(second.next().await, signal(first_visible));
    let (status, profile) = read(&client, &base, &reader, &path).await;
    assert_eq!(status, 200, "{profile}");
    assert_eq!(profile["profile"]["display_label"], "reasonbraid-peer");

    let (status, _) = send(
        &client,
        &base,
        &foreign_sender,
        question(&foreign, "foreign-barrier"),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(outside.next().await, ("mailbox_changed".into(), json!({})));

    publish("reasonbraid-peer", "updated purpose", "tenant").await;
    let renamed = publish("reasonbraid-updated-peer", "updated purpose", "network").await;
    assert_eq!(first.next().await, signal(renamed));
    assert_eq!(second.next().await, signal(renamed));

    let mut provisional = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO profile_versions (version_id, role_id, version, content_hash, profile, written_by, written_at) \
         SELECT 'test-provisional-name', v.role_id, 99, v.content_hash, \
                v.profile || jsonb_build_object('display_label', 'Rolled back'), v.written_by, v.written_at \
         FROM profile_versions v WHERE v.role_id = $1 AND v.version = $2",
    )
    .bind(&author)
    .bind(i32::try_from(renamed).unwrap())
    .execute(&mut *provisional)
    .await
    .unwrap();
    sqlx::query("UPDATE agent_profiles SET current_version = 99 WHERE role_id = $1")
        .bind(&author)
        .execute(&mut *provisional)
        .await
        .unwrap();
    let (status, _) = send(
        &client,
        &base,
        &author,
        question(&reader, "pre-commit-barrier"),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(first.next().await, ("mailbox_changed".into(), json!({})));
    provisional.rollback().await.unwrap();

    let withdrawn = publish("Private replacement", "trial", "self_only").await;
    assert_eq!(first.next().await, signal(withdrawn));
    assert_eq!(second.next().await, signal(withdrawn));
    let (status, profile) = read(&client, &base, &reader, &path).await;
    assert_eq!(status, 200, "{profile}");
    assert!(profile["profile"].get("display_label").is_none());

    drop(first);
    publish("Private edit", "trial", "self_only").await;
    let restored = publish("reasonbraid-latest-peer", "trial", "tenant").await;
    assert_eq!(second.next().await, signal(restored));
    let _reconnected = MailboxEvents::connect(&client, &base, &reader).await;
    let (status, profile) = read(&client, &base, &reader, &path).await;
    assert_eq!(status, 200, "{profile}");
    assert_eq!(profile["version"], restored);
    assert_eq!(
        profile["profile"]["display_label"],
        "reasonbraid-latest-peer"
    );
}

#[tokio::test]
async fn optional_receipts_can_change_on_an_open_stream_without_muting_required_events() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (_, _, sender, reader) = tenant_with_two_roles(&client, &base, "optional-events").await;
    let path = "/v1/messages/events/preferences";
    let set = async |body: Value| {
        let response = client
            .put(format!("{base}{path}"))
            .header(PRINCIPAL_HEADER, &sender)
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        (status, response.json::<Value>().await.unwrap())
    };
    let shared_open = async |key: &str| {
        let (status, message) = send(&client, &base, &sender, question(&reader, key)).await;
        assert_eq!(status, 201, "{message}");
        let id = message["message_id"].as_str().unwrap();
        let opened = client
            .post(format!("{base}/v1/messages/{id}/open"))
            .header(PRINCIPAL_HEADER, &reader)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(opened["read_receipt_shared"], true);
        json!({"message_id": id, "opened_at": opened["opened_at"]})
    };
    let direct_mail = async |key: &str| {
        let (status, message) = send(&client, &base, &reader, question(&sender, key)).await;
        assert_eq!(status, 201, "{message}");
    };
    let mailbox_changed = ("mailbox_changed".to_owned(), json!({}));

    let (status, defaults) = read(&client, &base, &sender, path).await;
    assert_eq!(status, 200);
    assert_eq!(defaults["optional"], json!({"read_receipt":true}));
    assert_eq!(
        defaults["required"],
        json!([
            "ready",
            "mailbox_changed",
            "peer_name_changed",
            "heartbeat",
            "server_stopping"
        ])
    );
    let mut stream = MailboxEvents::connect(&client, &base, &sender).await;
    let initial = shared_open("enabled-initially").await;
    assert_eq!(stream.next().await, ("read_receipt".into(), initial));

    let (status, muted) = set(json!({"read_receipt":false})).await;
    assert_eq!(status, 200, "{muted}");
    assert_eq!(muted["optional"], json!({"read_receipt":false}));
    assert_eq!(muted["required"], defaults["required"]);
    let (status, refusal) = set(json!({"read_receipt":false,"peer_name_changed":false})).await;
    assert_eq!(status, 422, "{refusal}");
    assert_eq!(refusal["code"], "invalid_command");
    let muted_open = shared_open("muted-open").await;
    direct_mail("required-while-muted").await;
    assert_eq!(stream.next().await, mailbox_changed);

    let update = client
        .put(format!("{base}/v1/profiles/{reader}"))
        .header(PRINCIPAL_HEADER, &reader)
        .json(&json!({"display_label":"reasonbraid-reader", "purpose":"test"}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(
        stream.next().await,
        (
            "peer_name_changed".into(),
            json!({"role_id": reader, "profile_version": update["version"]})
        )
    );
    let (_, sent) = read(&client, &base, &sender, "/v1/messages/sent").await;
    let entry = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["message_id"] == muted_open["message_id"])
        .unwrap();
    assert_eq!(entry["opened_at"], muted_open["opened_at"]);
    assert_eq!(
        read(&client, &base, &sender, "/v1/messages/preferences")
            .await
            .1,
        json!({"read_receipts":true})
    );

    drop(stream);
    let mut reconnected = MailboxEvents::connect(&client, &base, &sender).await;
    assert_eq!(read(&client, &base, &sender, path).await.1, muted);
    shared_open("after-reconnect").await;
    direct_mail("required-after-reconnect").await;
    assert_eq!(reconnected.next().await, mailbox_changed);

    assert_eq!(set(json!({"read_receipt":true})).await, (200, defaults));
    let restored = shared_open("re-enabled").await;
    assert_eq!(reconnected.next().await, ("read_receipt".into(), restored));
}

/// A message that expires unread leaves the mailbox, reads `expired` to its
/// sender, and cannot be acknowledged afterwards, so the state its sender may
/// already have read never changes.
#[tokio::test]
async fn a_message_that_expires_unread_stays_expired() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, _, a, b) = tenant_with_two_roles(&client, &server.base(), "expire").await;
    let (_, old) = send(&client, &server.base(), &a, question(&b, "old")).await;
    let (_, fresh) = send(&client, &server.base(), &a, question(&b, "fresh")).await;
    let old = old["message_id"].as_str().unwrap().to_owned();
    let fresh = fresh["message_id"].as_str().unwrap().to_owned();
    // The clock runs out for one of them (a real expiry is only time).
    sqlx::query(
        "UPDATE role_messages SET created_at = now() - interval '2 days', \
         expires_at = now() - interval '1 day' WHERE message_id = $1",
    )
    .bind(&old)
    .execute(&pool)
    .await
    .expect("backdate one message");

    let (_, page) = read(&client, &server.base(), &b, "/v1/messages").await;
    assert_eq!(ids(&page), vec![fresh.clone()]);
    let (status, answer) = ack(&client, &server.base(), &b, &old).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["code"], "invalid_transition");
    let (_, sent) = read(&client, &server.base(), &a, "/v1/messages/sent").await;
    let states: Vec<(&str, &str)> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["message_id"].as_str().unwrap(),
                m["state"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        states,
        vec![(old.as_str(), "expired"), (fresh.as_str(), "queued")]
    );
}

/// The actual HTTP ACK starts while unexpired, waits on its original row, and
/// resumes only after advancing database time passes expiry. Starting a request
/// before the deadline must not backdate an acknowledgement after that wait.
#[tokio::test]
async fn an_ack_waiting_on_its_input_rechecks_expiry_before_committing() {
    use std::time::{Duration, Instant};

    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, _, sender, recipient) =
        tenant_with_two_roles(&client, &server.base(), "ack-wait").await;
    let (status, receipt) = send(
        &client,
        &server.base(),
        &sender,
        question(&recipient, "ack-expiring"),
    )
    .await;
    assert_eq!(status, 201, "{receipt}");
    let id = receipt["message_id"].as_str().unwrap().to_owned();
    let expires: OffsetDateTime = sqlx::query_scalar(
        "UPDATE role_messages SET expires_at=clock_timestamp()+interval '3 seconds'
         WHERE message_id=$1 RETURNING expires_at",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut blocker = reasonbraid_server::db::begin(&pool).await.unwrap();
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    sqlx::query("SELECT message_id FROM role_messages WHERE message_id=$1 FOR UPDATE")
        .bind(&id)
        .fetch_one(&mut *blocker)
        .await
        .unwrap();
    let waiting_client = client.clone();
    let base = server.base();
    let waiting_recipient = recipient.clone();
    let waiting_id = id.clone();
    let request =
        tokio::spawn(
            async move { ack(&waiting_client, &base, &waiting_recipient, &waiting_id).await },
        );
    let deadline = Instant::now() + Duration::from_secs(5);
    let started: OffsetDateTime = loop {
        let started: Option<OffsetDateTime> = sqlx::query_scalar(
            "SELECT query_start FROM pg_stat_activity
             WHERE datname=current_database() AND wait_event_type='Lock'
               AND $1=ANY(pg_blocking_pids(pid)) LIMIT 1",
        )
        .bind(blocker_pid)
        .fetch_optional(&pool)
        .await
        .unwrap();
        if let Some(started) = started {
            break started;
        }
        assert!(
            Instant::now() < deadline,
            "ACK never blocked on the actual input lock"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(started < expires, "probe must start ACK before expiry");
    sqlx::query(
        "SELECT pg_sleep(GREATEST(0,EXTRACT(EPOCH FROM($1::TIMESTAMPTZ-clock_timestamp())))+0.02)",
    )
    .bind(expires)
    .execute(&pool)
    .await
    .unwrap();
    let released: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(released >= expires);
    blocker.commit().await.unwrap();
    let (status, answer) = tokio::time::timeout(Duration::from_secs(5), request)
        .await
        .expect("ACK must finish after lock release")
        .unwrap();
    println!("ACK wait witness: started={started} expires={expires} released={released} status={status} answer={answer}");
    assert_eq!(
        status, 409,
        "an expired unread input must remain expired: {answer}"
    );
    assert_eq!(answer["code"], "invalid_transition");
    let acknowledged: Option<OffsetDateTime> =
        sqlx::query_scalar("SELECT acknowledged_at FROM role_messages WHERE message_id=$1")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(acknowledged.is_none());
    for target in [id.as_str(), "msg_missing"] {
        let (status, answer) = ack(&client, &server.base(), &sender, target).await;
        assert_eq!(status, 404, "{answer}");
        assert_eq!(answer["code"], "not_found");
    }

    let (status, receipt) = send(
        &client,
        &server.base(),
        &sender,
        question(&recipient, "ack-rollback"),
    )
    .await;
    assert_eq!(status, 201, "{receipt}");
    let fresh = receipt["message_id"].as_str().unwrap();
    // Reject COMMIT after the ACK statement returned: the API must consume the
    // transaction outcome and report no successful acknowledgement or saved ACK.
    sqlx::query(
        "CREATE FUNCTION test_ack_commit_refused() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN IF NEW.idempotency_key='ack-rollback' AND NEW.acknowledged_at IS NOT NULL THEN
           RAISE EXCEPTION 'test deferred ACK failure'; END IF; RETURN NULL; END; $$",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE CONSTRAINT TRIGGER test_ack_commit_refused AFTER UPDATE ON role_messages
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION test_ack_commit_refused()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let response = ack_request(&client, &server.base(), &recipient, fresh)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    let answer: Value = response.json().await.unwrap();
    assert_eq!(status, 500, "{answer}");
    let acknowledged: Option<OffsetDateTime> =
        sqlx::query_scalar("SELECT acknowledged_at FROM role_messages WHERE message_id=$1")
            .bind(fresh)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        acknowledged.is_none(),
        "failed commit must roll the provisional ACK back"
    );
    sqlx::query("DROP TRIGGER test_ack_commit_refused ON role_messages")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_ack_commit_refused()")
        .execute(&pool)
        .await
        .unwrap();
    let (_, page) = read(&client, &server.base(), &recipient, "/v1/messages").await;
    assert!(ids(&page).iter().any(|id| id == fresh));
    let (status, first) = ack(&client, &server.base(), &recipient, fresh).await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["replayed"], false);
    let (status, replay) = ack(&client, &server.base(), &recipient, fresh).await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["acknowledged_at"], first["acknowledged_at"]);
}

// The node helpers, as `node_inbox` builds them: a node seeded under the dev
// rule that a node's id is the role it serves (`NODE-BINDING-001`), and the
// authenticated handshake that brings it online.
const DEV_SECRET: &str = "dev-secret";

fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd-length hex".to_string());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

async fn seed_node_in(pool: &PgPool, node_id: &str, tenant: &str) -> (String, String) {
    let host_id = format!("hst_seed_{}", &node_id[4..]);
    let host_name = format!("seed-{node_id}");
    sqlx::query("INSERT INTO hosts (host_id, tenant_id, name) VALUES ($1, $2, $3)")
        .bind(&host_id)
        .bind(tenant)
        .bind(&host_name)
        .execute(pool)
        .await
        .expect("seed host");
    sqlx::query("INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ($1, $2, $3)")
        .bind(node_id)
        .bind(&host_id)
        .bind(tenant)
        .execute(pool)
        .await
        .expect("seed node");
    sqlx::query("INSERT INTO node_keys (node_id, key_fingerprint, key_secret) VALUES ($1, $2, $3)")
        .bind(node_id)
        .bind(format!("seed-fingerprint-{node_id}"))
        .bind(DEV_SECRET)
        .execute(pool)
        .await
        .expect("seed key");
    let ca = ensure_server_ca(pool).await.expect("server CA");
    let leaf = reasonbraid_server::ca::issue_node_leaf(&ca, node_id, &host_name)
        .expect("the fixture host claim is a valid SAN");
    let fingerprint = reasonbraid_server::ca::cert_fingerprint(&leaf.cert_der);
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
         VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes')",
    )
    .bind(&fingerprint)
    .bind(node_id)
    .bind(&leaf.cert_der)
    .bind(&leaf.key_der)
    .execute(pool)
    .await
    .expect("seed certificate");
    (
        reasonbraid_server::ca::to_hex(&leaf.cert_der),
        reasonbraid_server::ca::to_hex(&leaf.key_der),
    )
}

async fn handshake(client: &reqwest::Client, base: &str, node_id: &str, cert: &str, key: &str) {
    let key_der = from_hex(key).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let nonce = reasonbraid_node::fresh_proof_nonce();
    let proof =
        reasonbraid_node::compute_cert_proof(&key, CHANNEL_VERSION, node_id, 0, &[], &[], &nonce);
    let response = client
        .post(format!("{base}/v1/nodes/handshake"))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "last_acked_cursor": 0,
            "pending_operations": [],
            "ambiguous_attempts": [],
            "cert_der": cert,
            "proof_signature": proof,
            "nonce": nonce,
        }))
        .send()
        .await
        .expect("handshake request");
    assert_eq!(response.status().as_u16(), 200, "handshake succeeds");
}

async fn lease_live(pool: &PgPool, node_id: &str) -> bool {
    sqlx::query_scalar("SELECT lease_expires_at > now() FROM node_leases WHERE node_id = $1")
        .bind(node_id)
        .fetch_one(pool)
        .await
        .expect("the node's lease")
}

/// DOC-0255's control: a message is written while its recipient's node is
/// OFFLINE, its lease run out, and the role reads it once the node is back.
#[tokio::test]
async fn a_message_sent_while_the_recipients_node_is_offline_is_read_when_it_returns() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, a, b) = tenant_with_two_roles(&client, &server.base(), "offline").await;
    let (cert, key) = seed_node_in(&pool, &b, &tenant).await;
    handshake(&client, &server.base(), &b, &cert, &key).await;
    assert!(
        lease_live(&pool, &b).await,
        "the recipient's node is online"
    );
    sqlx::query(
        "UPDATE node_leases SET lease_expires_at = now() - interval '1 second' WHERE node_id = $1",
    )
    .bind(&b)
    .execute(&pool)
    .await
    .expect("the lease runs out");
    assert!(
        !lease_live(&pool, &b).await,
        "the recipient's node is offline"
    );

    let (status, receipt) = send(&client, &server.base(), &a, question(&b, "while-away")).await;
    assert_eq!(status, 201, "{receipt}");

    handshake(&client, &server.base(), &b, &cert, &key).await;
    assert!(lease_live(&pool, &b).await, "the node is back");
    let (status, page) = read(&client, &server.base(), &b, "/v1/messages").await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(
        ids(&page),
        vec![receipt["message_id"].as_str().unwrap().to_owned()]
    );
    assert_eq!(page["messages"][0]["body"], "which build broke?");
}

// ── Refusal by the recipient (`PARTICIPATION.2.4`) ───────────────────────────

async fn refusal(
    client: &reqwest::Client,
    base: &str,
    method: reqwest::Method,
    recipient: &str,
    sender: &str,
) -> (u16, Value) {
    let response = client
        .request(method, format!("{base}/v1/messages/refusals/{sender}"))
        .header(PRINCIPAL_HEADER, recipient)
        .send()
        .await
        .expect("refusal request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("refusal json"))
}

async fn quota_events_of(pool: &PgPool, sender: &str) -> i64 {
    count(
        pool,
        "SELECT count(*) FROM quota_events e JOIN usage_quotas q ON q.quota_id = e.quota_id \
         WHERE q.scope_kind = 'sender' AND q.scope_id = $1",
        sender,
    )
    .await
}

/// A recipient refuses one sender: that sender's send is `403
/// recipient_refuses`, written nowhere and consuming nothing; another sender
/// still reaches it; clearing the refusal lets the first one through again.
#[tokio::test]
async fn a_refused_sender_is_turned_away_and_others_are_not() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, admin, a, b) = tenant_with_two_roles(&client, &server.base(), "refuse").await;

    let (status, set) = refusal(&client, &server.base(), reqwest::Method::PUT, &b, &a).await;
    assert_eq!(status, 201, "{set}");
    let (status, again) = refusal(&client, &server.base(), reqwest::Method::PUT, &b, &a).await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["replayed"], true);

    let (status, answer) = send(&client, &server.base(), &a, question(&b, "k1")).await;
    assert_eq!(status, 403, "{answer}");
    assert_eq!(answer["code"], "recipient_refuses");
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM role_messages WHERE sender_id = $1",
            &a
        )
        .await,
        0
    );
    assert_eq!(
        quota_events_of(&pool, &a).await,
        0,
        "a refused send consumes nothing"
    );
    let (status, receipt) = send(&client, &server.base(), &admin, question(&b, "k1")).await;
    assert_eq!(status, 201, "another sender still reaches it: {receipt}");

    let (status, cleared) = refusal(&client, &server.base(), reqwest::Method::DELETE, &b, &a).await;
    assert_eq!(status, 200, "{cleared}");
    assert_eq!(cleared["cleared"], true);
    let (status, cleared) = refusal(&client, &server.base(), reqwest::Method::DELETE, &b, &a).await;
    assert_eq!((status, &cleared["cleared"]), (200, &json!(false)));
    let (status, receipt) = send(&client, &server.base(), &a, question(&b, "k2")).await;
    assert_eq!(status, 201, "{receipt}");
}

/// `*` refuses every sender, a person included, and is listed as such.
#[tokio::test]
async fn refusing_every_sender_turns_every_sender_away() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_, admin, a, b) = tenant_with_two_roles(&client, &server.base(), "refuse-all").await;
    let (status, set) = refusal(&client, &server.base(), reqwest::Method::PUT, &b, "*").await;
    assert_eq!(status, 201, "{set}");
    for sender in [&a, &admin] {
        let (status, answer) = send(&client, &server.base(), sender, question(&b, "k1")).await;
        assert_eq!(status, 403, "{sender}: {answer}");
        assert_eq!(answer["code"], "recipient_refuses");
    }
    let (status, list) = read(&client, &server.base(), &b, "/v1/messages/refusals").await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["refusals"].as_array().unwrap().len(), 1);
    assert_eq!(list["refusals"][0]["sender_id"], "*");
    // The recipient's own other mailbox traffic is untouched: it still sends.
    let (status, receipt) = send(&client, &server.base(), &b, question(&a, "k1")).await;
    assert_eq!(status, 201, "{receipt}");
}

/// ⛔ The refusal list is the recipient's own. A sender of another tenant and
/// one that does not exist get one answer; a person has no list; and one
/// role's refusals are neither read nor cleared by another.
#[tokio::test]
async fn a_refusal_list_is_its_recipients_own() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, admin, a, b) = tenant_with_two_roles(&client, &server.base(), "own-list").await;
    let (_, _, foreign, _) = tenant_with_two_roles(&client, &server.base(), "own-list-two").await;
    let missing = "rol_00000000-0000-7000-8000-0000000000ff";
    let (theirs, theirs_answer) =
        refusal(&client, &server.base(), reqwest::Method::PUT, &b, &foreign).await;
    let (none, none_answer) =
        refusal(&client, &server.base(), reqwest::Method::PUT, &b, missing).await;
    assert_eq!((theirs, none), (400, 400), "{theirs_answer}");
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
    let (status, _) = refusal(&client, &server.base(), reqwest::Method::PUT, &admin, &a).await;
    assert_eq!(status, 403, "a person has no mailbox, so no refusal list");

    let (status, _) = refusal(&client, &server.base(), reqwest::Method::PUT, &b, &a).await;
    assert_eq!(status, 201);
    let (status, list) = read(&client, &server.base(), &a, "/v1/messages/refusals").await;
    assert_eq!(status, 200);
    assert!(list["refusals"].as_array().unwrap().is_empty(), "{list}");
    let (status, cleared) = refusal(&client, &server.base(), reqwest::Method::DELETE, &a, &a).await;
    assert_eq!((status, &cleared["cleared"]), (200, &json!(false)));
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM message_refusals WHERE tenant_id = $1",
            &tenant
        )
        .await,
        1,
        "b's refusal stands"
    );
    let (status, _) = refusal(&client, &server.base(), reqwest::Method::PUT, &b, "*").await;
    assert_eq!(status, 201);
    sqlx::query(
        "UPDATE message_refusals SET created_at = CASE WHEN sender_id = $3 \
             THEN '2026-01-03T02:03:04.123456+00:00'::timestamptz \
             ELSE '2026-02-01T04:05:06.654321+00:00'::timestamptz END \
         WHERE tenant_id = $1 AND recipient_role = $2",
    )
    .bind(&tenant)
    .bind(&b)
    .bind(&a)
    .execute(&pool)
    .await
    .unwrap();
    let (status, own) = read(&client, &server.base(), &b, "/v1/messages/refusals").await;
    assert_eq!(status, 200);
    assert_eq!(
        own["refusals"],
        json!([
            {"sender_id": a, "since": "2026-01-03T02:03:04.123456+00:00"},
            {"sender_id": "*", "since": "2026-02-01T04:05:06.654321+00:00"}
        ])
    );
}

// ── Invitations announced through the mailbox (`PARTICIPATION.2.5`) ─────────

fn envelope(operation: &str, key: &str, body: Value) -> reasonbraid_core::CommandEnvelope {
    reasonbraid_core::CommandEnvelope {
        protocol_version: reasonbraid_core::PROTOCOL_VERSION.to_string(),
        operation: operation.to_string(),
        request_id: reasonbraid_core::RequestId::new(),
        idempotency_key: key.to_string(),
        expected_aggregate_version: None,
        body,
        authority_context: None,
        client_context: Default::default(),
        extensions: None,
    }
}

async fn command(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    env: &reasonbraid_core::CommandEnvelope,
) -> (u16, Value) {
    let response = client
        .post(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .json(env)
        .send()
        .await
        .expect("command request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("command json"))
}

/// A thread the tenant's administrator opens, with a subject a notice must not
/// carry. Returns its id.
async fn open_thread(client: &reqwest::Client, base: &str, admin: &str, tenant: &str) -> String {
    let (status, created) = command(
        client,
        base,
        "/v1/threads",
        admin,
        &envelope(
            "thread.create",
            &format!("create-{tenant}"),
            json!({
                "tenant_id": tenant,
                "subject": "the confidential merger",
                "objective": "decide whether to proceed",
            }),
        ),
    )
    .await;
    assert_eq!(status, 200, "thread creates: {created}");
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
    command(
        client,
        base,
        &format!("/v1/threads/{thread}/commands"),
        who,
        &envelope(operation, key, body),
    )
    .await
}

fn invitations(page: &Value) -> Vec<&Value> {
    page["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "invitation")
        .collect()
}

/// Inviting a role writes, with the invitation, a notice in its mailbox naming
/// the thread and the inviter and not the subject; replaying the invite writes
/// nothing more; a re-invitation after a decline writes a fresh one; the
/// notice expires with the invitation.
#[tokio::test]
async fn an_invitation_reaches_its_invitees_mailbox_naming_the_thread() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, _, b) = tenant_with_two_roles(&client, &base, "invite").await;
    let thread = open_thread(&client, &base, &admin, &tenant).await;
    let invite = json!({ "tenant_id": tenant, "agent_role": b, "expires_in_seconds": 600 });

    let (status, invited) = thread_op(
        &client,
        &base,
        &admin,
        &thread,
        "thread.invite",
        "inv-1",
        invite.clone(),
    )
    .await;
    assert_eq!(status, 200, "{invited}");
    let (status, page) = read(&client, &base, &b, "/v1/messages").await;
    assert_eq!(status, 200, "{page}");
    let notices = invitations(&page);
    assert_eq!(notices.len(), 1, "{page}");
    assert_eq!(notices[0]["thread_id"], thread);
    assert_eq!(notices[0]["sender_id"], admin);
    let text = notices[0]["body"].as_str().unwrap();
    assert!(text.contains(&thread), "{text}");
    assert!(
        !text.contains("merger"),
        "the notice does not carry the subject: {text}"
    );
    let lifetime: f64 = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM expires_at - created_at)::FLOAT8 FROM role_messages \
         WHERE kind = 'invitation' AND thread_id = $1",
    )
    .bind(&thread)
    .fetch_one(&pool)
    .await
    .expect("the notice");
    assert_eq!(lifetime, 600.0, "the notice expires with the invitation");

    let (status, _) = thread_op(
        &client,
        &base,
        &admin,
        &thread,
        "thread.invite",
        "inv-1",
        invite.clone(),
    )
    .await;
    assert_eq!(status, 200, "the invite replays");
    let (_, page) = read(&client, &base, &b, "/v1/messages").await;
    assert_eq!(invitations(&page).len(), 1, "a replay writes nothing more");

    let (status, declined) = thread_op(
        &client,
        &base,
        &b,
        &thread,
        "thread.decline_invitation",
        "decline-1",
        json!({ "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "{declined}");
    let (status, again) = thread_op(
        &client,
        &base,
        &admin,
        &thread,
        "thread.invite",
        "inv-2",
        invite,
    )
    .await;
    assert_eq!(status, 200, "{again}");
    let (_, page) = read(&client, &base, &b, "/v1/messages").await;
    assert_eq!(
        invitations(&page).len(),
        2,
        "a re-invitation announces itself again"
    );
}

/// A recipient that refuses the inviter gets no notice, and the invitation
/// still stands: the role accepts it on the thread as before.
#[tokio::test]
async fn a_refused_inviter_announces_nothing_and_the_invitation_stands() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (tenant, admin, _, b) = tenant_with_two_roles(&client, &base, "invite-refused").await;
    let thread = open_thread(&client, &base, &admin, &tenant).await;
    let (status, _) = refusal(&client, &base, reqwest::Method::PUT, &b, &admin).await;
    assert_eq!(status, 201);

    let (status, invited) = thread_op(
        &client,
        &base,
        &admin,
        &thread,
        "thread.invite",
        "inv-1",
        json!({ "tenant_id": tenant, "agent_role": b }),
    )
    .await;
    assert_eq!(status, 200, "{invited}");
    let (_, page) = read(&client, &base, &b, "/v1/messages").await;
    assert!(invitations(&page).is_empty(), "{page}");
    let (status, accepted) = thread_op(
        &client,
        &base,
        &b,
        &thread,
        "thread.accept_invitation",
        "accept-1",
        json!({ "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "the invitation stands: {accepted}");
}

// ── The peer-collaboration scenario's exchange (`PEER-COLLAB.1`) ─────────────

/// The director's bug-report scenario as the mailbox carries it: B reports a
/// bug to A, A asks for what is missing, B answers, A says it is fixed at a
/// revision, B says it tested that revision — five messages, each a reply to
/// the one before, each read whole by its recipient. A census probe: until it,
/// no control had sent a `bug_report` or followed a reply chain past one hop.
#[tokio::test]
async fn a_bug_report_runs_as_a_chain_of_replies_between_two_roles() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let base = server.base();
    let (_, _, a, b) = tenant_with_two_roles(&client, &base, "peer").await;

    let report = "parse_header() returns Ok on a truncated header.\n\
                  Reproduce: cargo test -p feature parse_truncated -- --exact\n\
                  Observed at A's revision 3f1c…; expected an Err(Truncated).";
    let turns: [(&str, &str, &str, &str); 5] = [
        (&b, &a, "bug_report", report),
        (&a, &b, "question", "Which platform, and which flags?"),
        (&b, &a, "reply", "aarch64-apple-darwin, default features."),
        (
            &a,
            &b,
            "reply",
            "Fixed at 9a2e4d1; please update the submodule and re-test.",
        ),
        (
            &b,
            &a,
            "reply",
            "Tested at 9a2e4d1: parse_truncated passes. Closing on our side.",
        ),
    ];
    let mut previous: Option<String> = None;
    for (index, (from, to, kind, body)) in turns.iter().enumerate() {
        let mut message = json!({
            "recipient_role": to,
            "kind": kind,
            "body": body,
            "idempotency_key": format!("turn-{index}"),
        });
        if let Some(previous) = &previous {
            message["reply_to"] = json!(previous);
        }
        let (status, receipt) = send(&client, &base, from, message).await;
        assert_eq!(status, 201, "turn {index}: {receipt}");
        let id = receipt["message_id"].as_str().unwrap().to_owned();

        let (status, page) = read(&client, &base, to, "/v1/messages").await;
        assert_eq!(status, 200, "{page}");
        let delivered = page["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["message_id"] == id.as_str())
            .cloned()
            .unwrap_or_else(|| panic!("turn {index} reached its recipient: {page}"));
        assert_eq!(delivered["kind"], *kind);
        assert_eq!(delivered["body"], *body, "the recipient reads it whole");
        assert_eq!(delivered["sender_id"], *from);
        assert_eq!(
            delivered["reply_to"],
            json!(previous),
            "turn {index} names the one before"
        );
        let (status, _) = ack(&client, &base, to, &id).await;
        assert_eq!(status, 200);
        previous = Some(id);
    }
    // Once both sides acknowledged, no route shows the exchange again: the
    // mailboxes are empty and the sent views carry no body (the census's gap).
    for role in [&a, &b] {
        let (_, page) = read(&client, &base, role, "/v1/messages").await;
        assert!(ids(&page).is_empty(), "{page}");
        let (_, sent) = read(&client, &base, role, "/v1/messages/sent").await;
        assert!(sent["messages"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m.get("body").is_none()));
    }
}

mod mailbox_policy_storage {
    use super::*;
    use reasonbraid_core::{
        actor_handle_for_subject, GrantAction, GrantSubject, MailboxResources, ResourceTarget,
        UtcTimestamp,
    };
    use reasonbraid_server::{authorize, AuthorizationOutcome, CommandAuthz};
    use sqlx::postgres::PgQueryResult;
    use time::Duration;

    fn storage_date(at: OffsetDateTime) -> String {
        UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond())
            .expect("stored fixture date is in range")
            .to_rfc3339()
    }

    #[derive(Clone)]
    struct PolicyRow {
        tenant: String,
        role: String,
        version: i64,
        enabled: bool,
        total: Value,
        attempt: Value,
        root: Value,
        depth: i64,
        concurrent: i64,
        issued: String,
        expires: String,
        authz: String,
    }

    impl PolicyRow {
        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_policy_versions
                 (tenant_id,recipient_role,policy_version,enabled,total_dimensions,
                  per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,
                  expires_at,authz_ref,created_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,
                         ($10::TEXT)::TIMESTAMPTZ,($11::TEXT)::TIMESTAMPTZ,$12,
                         '2000-01-01T00:00:00Z'::TIMESTAMPTZ)",
            )
            .bind(&self.tenant)
            .bind(&self.role)
            .bind(self.version)
            .bind(self.enabled)
            .bind(&self.total)
            .bind(&self.attempt)
            .bind(&self.root)
            .bind(self.depth)
            .bind(self.concurrent)
            .bind(&self.issued)
            .bind(&self.expires)
            .bind(&self.authz)
            .execute(pool)
            .await
        }
    }

    fn refused(result: Result<PgQueryResult, sqlx::Error>, code: &str) {
        let error = result.expect_err("invalid mailbox policy must refuse");
        let db = error
            .as_database_error()
            .expect("database constraint error");
        assert_eq!(db.code().as_deref(), Some(code), "{error}");
    }

    async fn audit_fixture(pool: &PgPool, tenant: &str, admin: &str) -> String {
        let principal = GrantSubject::Human(admin.parse().unwrap());
        let context = CommandAuthz {
            actor: actor_handle_for_subject(&principal),
            principal,
            delegation: None,
            action: GrantAction::TenantAdmin,
            target: ResourceTarget::Tenant {
                tenant_id: tenant.parse().unwrap(),
            },
        };
        // Evaluation-time API for a stable, exclusive fixture, not a live
        // policy-admission/issuer/handling qualification.
        let at: time::OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(pool)
            .await
            .unwrap();
        let at = UtcTimestamp::from_unix_parts(at.unix_timestamp(), at.nanosecond()).unwrap();
        match authorize(pool, &context, at).await.unwrap() {
            AuthorizationOutcome::Allowed { record_id, .. } => record_id,
            denied => panic!("fixture administrator must be allowed: {denied:?}"),
        }
    }

    #[tokio::test]
    async fn policy_versions_are_finite_tenant_bound_and_immutable() {
        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let client = reqwest::Client::new();
        let (tenant, admin, role, other_role) =
            tenant_with_two_roles(&client, &server.base(), "policy-storage").await;
        let (foreign_tenant, foreign_admin, foreign_role, _) =
            tenant_with_two_roles(&client, &server.base(), "policy-foreign").await;
        let authz = audit_fixture(&pool, &tenant, &admin).await;
        let foreign_authz = audit_fixture(&pool, &foreign_tenant, &foreign_admin).await;
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mailbox_policy_versions")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mailbox_allocations")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
        let base = PolicyRow {
            tenant: tenant.clone(),
            role: role.clone(),
            version: 1,
            enabled: false,
            total: json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}),
            attempt: json!({"calls":1,"input_tokens":5,"output_tokens":7,"wall_clock_seconds":1}),
            root: json!({"calls":4,"input_tokens":20,"output_tokens":28,"wall_clock_seconds":4}),
            depth: 0,
            concurrent: 1,
            issued: "2000-01-01T00:00:00Z".into(),
            expires: "2000-01-01T00:01:00Z".into(),
            authz,
        };
        base.insert(&pool).await.unwrap();
        let zero:sqlx::types::Json<MailboxResources>=sqlx::query_scalar(
            "SELECT total_dimensions FROM mailbox_policy_versions WHERE tenant_id=$1 AND policy_version=1",
        ).bind(&tenant).fetch_one(&pool).await.unwrap();
        assert_eq!(zero.0.calls, 0);
        assert_eq!(zero.0.wall_clock_seconds, 0);
        let mut next = base.clone();
        next.version = 2;
        next.enabled = true;
        let maximum = json!({"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX});
        next.total = maximum.clone();
        next.attempt = maximum.clone();
        next.root = maximum;
        next.depth = u32::MAX.into();
        next.concurrent = u32::MAX.into();
        next.insert(&pool).await.unwrap();
        let exact:sqlx::types::Json<MailboxResources>=sqlx::query_scalar(
            "SELECT per_attempt FROM mailbox_policy_versions WHERE tenant_id=$1 AND policy_version=2",
        ).bind(&tenant).fetch_one(&pool).await.unwrap();
        assert_eq!(
            exact.0,
            MailboxResources {
                calls: u64::MAX,
                input_tokens: u64::MAX,
                output_tokens: u64::MAX,
                wall_clock_seconds: u64::MAX
            }
        );
        let too_large=String::from("{\"calls\":18446744073709551616,\"input_tokens\":0,\"output_tokens\":0,\"wall_clock_seconds\":0}");
        let allowed: bool =
            sqlx::query_scalar("SELECT mailbox_resources_finite(($1::TEXT)::JSONB)")
                .bind(too_large)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(
            !allowed,
            "u64MAX+1 must refuse exactly, without client float rounding"
        );

        let mut version = 100;
        for dimension in [
            "calls",
            "input_tokens",
            "output_tokens",
            "wall_clock_seconds",
        ] {
            for invalid in [
                Value::Null,
                json!(-1),
                json!(1.0),
                json!(1.5),
                json!("1"),
                json!(true),
                json!([]),
                json!({}),
            ] {
                let mut bad = base.clone();
                bad.version = version;
                version += 1;
                bad.total[dimension] = invalid;
                refused(bad.insert(&pool).await, "23514");
            }
            let mut bad = base.clone();
            bad.version = version;
            version += 1;
            bad.total.as_object_mut().unwrap().remove(dimension);
            refused(bad.insert(&pool).await, "23514");
            let mut bad = base.clone();
            bad.version = version;
            version += 1;
            bad.root[dimension] = json!(bad.attempt[dimension].as_u64().unwrap() - 1);
            refused(bad.insert(&pool).await, "23514");
        }
        for column in ["total", "attempt", "root"] {
            let mut bad = base.clone();
            bad.version = version;
            version += 1;
            match column {
                "total" => bad.total = Value::Null,
                "attempt" => bad.attempt = Value::Null,
                _ => bad.root = Value::Null,
            }
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.clone();
        bad.version = version;
        version += 1;
        bad.total["unlimited"] = json!(true);
        refused(bad.insert(&pool).await, "23514");
        for dimension in ["calls", "wall_clock_seconds"] {
            let mut bad = base.clone();
            bad.version = version;
            version += 1;
            bad.attempt[dimension] = json!(0);
            refused(bad.insert(&pool).await, "23514");
        }
        for (depth, concurrent) in [
            (-1, 1),
            (u32::MAX as i64 + 1, 1),
            (0, 0),
            (0, -1),
            (0, u32::MAX as i64 + 1),
        ] {
            let mut bad = base.clone();
            bad.version = version;
            version += 1;
            bad.depth = depth;
            bad.concurrent = concurrent;
            refused(bad.insert(&pool).await, "23514");
        }
        for expires in ["2000-01-01T00:00:00Z", "1999-12-31T23:59:59Z", "infinity"] {
            let mut bad = base.clone();
            bad.version = version;
            version += 1;
            bad.expires = expires.into();
            refused(bad.insert(&pool).await, "23514");
        }
        for counter in [0, -1] {
            let mut bad = base.clone();
            bad.version = counter;
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.clone();
        bad.version = version;
        version += 1;
        bad.role = foreign_role;
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.clone();
        bad.version = version;
        bad.authz = foreign_authz;
        refused(bad.insert(&pool).await, "23503");
        refused(sqlx::query("UPDATE mailbox_policy_versions SET enabled=TRUE WHERE tenant_id=$1 AND recipient_role=$2 AND policy_version=1")
            .bind(&tenant).bind(&role).execute(&pool).await,"23514");

        sqlx::query("INSERT INTO mailbox_allocations (tenant_id,recipient_role,policy_version,created_at,updated_at)
                      VALUES ($1,$2,1,'2000-01-01T00:00:00Z','2000-01-01T00:00:00Z')")
            .bind(&tenant).bind(&role).execute(&pool).await.unwrap();
        sqlx::query("UPDATE mailbox_allocations SET policy_version=2 WHERE tenant_id=$1 AND recipient_role=$2")
            .bind(&tenant).bind(&role).execute(&pool).await.unwrap();
        refused(sqlx::query("UPDATE mailbox_allocations SET policy_version=1 WHERE tenant_id=$1 AND recipient_role=$2")
            .bind(&tenant).bind(&role).execute(&pool).await,"23514");
        refused(sqlx::query("UPDATE mailbox_allocations SET recipient_role=$3 WHERE tenant_id=$1 AND recipient_role=$2")
            .bind(&tenant).bind(&role).bind(&other_role).execute(&pool).await,"23514");
        refused(sqlx::query("UPDATE mailbox_allocations SET policy_version=3 WHERE tenant_id=$1 AND recipient_role=$2")
            .bind(&tenant).bind(&role).execute(&pool).await,"23503");
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_policy_versions WHERE tenant_id=$1",
                &tenant
            )
            .await,
            2
        );
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let versions = order
            .iter()
            .position(|name| name == "mailbox_policy_versions")
            .unwrap();
        let allocation = order
            .iter()
            .position(|name| name == "mailbox_allocations")
            .unwrap();
        assert!(
            versions < allocation,
            "actual carried FK graph stays acyclic"
        );
        drop(connection);
        pg_cleanup::delete_tables(
            &pool,
            &[
                "mailbox_allocations",
                "mailbox_local_bindings",
                "mailbox_corrections",
                "mailbox_answers",
                "mailbox_report_receipts",
                "mailbox_command_accounting",
                "mailbox_claim_receipts",
                "mailbox_commands",
                "mailbox_handlings",
                "mailbox_message_lineage",
                "mailbox_roots",
                "mailbox_policy_versions",
            ],
        )
        .await
        .unwrap();
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_policy_versions WHERE tenant_id=$1",
                &tenant
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM agent_roles WHERE tenant_id=$1",
                &tenant
            )
            .await,
            2
        );
    }

    #[derive(Clone)]
    struct RootRow {
        tenant: String,
        message: String,
        founder: String,
        version: i64,
        issued: String,
        expires: String,
        authz: String,
        created: String,
    }

    impl RootRow {
        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_roots
                 (tenant_id,root_message_id,founder_role,policy_version,
                  issued_at,expires_at,authz_ref,created_at)
                 VALUES ($1,$2,$3,$4,($5::TEXT)::TIMESTAMPTZ,
                         ($6::TEXT)::TIMESTAMPTZ,$7,($8::TEXT)::TIMESTAMPTZ)",
            )
            .bind(&self.tenant)
            .bind(&self.message)
            .bind(&self.founder)
            .bind(self.version)
            .bind(&self.issued)
            .bind(&self.expires)
            .bind(&self.authz)
            .bind(&self.created)
            .execute(pool)
            .await
        }
    }

    #[tokio::test]
    async fn roots_keep_original_source_policy_caps_and_window() {
        use sqlx::types::Json;

        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let client = reqwest::Client::new();
        let (tenant, admin, sender, recipient) =
            tenant_with_two_roles(&client, &server.base(), "root-storage").await;
        let (foreign_tenant, foreign_admin, _, _) =
            tenant_with_two_roles(&client, &server.base(), "root-foreign").await;
        let authz = audit_fixture(&pool, &tenant, &admin).await;
        let foreign_authz = audit_fixture(&pool, &foreign_tenant, &foreign_admin).await;
        let (status, receipt) = send(
            &client,
            &server.base(),
            &sender,
            question(&recipient, "root-source"),
        )
        .await;
        assert_eq!(status, 201, "{receipt}");
        let message = receipt["message_id"].as_str().unwrap().to_owned();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mailbox_roots")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0,
            "ordinary enrollment/send creates no root or permission"
        );
        let (source_created, source_expires): (OffsetDateTime, OffsetDateTime) =
            sqlx::query_as("SELECT created_at, expires_at FROM role_messages WHERE message_id=$1")
                .bind(&message)
                .fetch_one(&pool)
                .await
                .unwrap();
        let policy = PolicyRow {
            tenant: tenant.clone(),
            role: recipient.clone(),
            version: 1,
            enabled: false, // A stored root is data, not successful admission.
            total: json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}),
            attempt: json!({"calls":1,"input_tokens":10,"output_tokens":20,"wall_clock_seconds":1}),
            root: json!({"calls":3,"input_tokens":30,"output_tokens":60,"wall_clock_seconds":3}),
            depth: 2,
            concurrent: 1,
            issued: storage_date(source_created + Duration::seconds(1)),
            expires: storage_date(source_expires - Duration::seconds(1)),
            authz: authz.clone(),
        };
        policy.insert(&pool).await.unwrap();
        let base = RootRow {
            tenant: tenant.clone(),
            message: message.clone(),
            founder: recipient.clone(),
            version: 1,
            issued: policy.issued.clone(),
            expires: policy.expires.clone(),
            authz: authz.clone(),
            created: storage_date(source_created),
        };
        // All negative inserts precede the valid root: no duplicate PK can
        // accidentally satisfy a foreign-binding/window refusal assertion.
        for (issued, expires) in [
            (
                storage_date(source_created - Duration::seconds(1)),
                base.expires.clone(),
            ),
            (
                base.issued.clone(),
                storage_date(source_expires + Duration::seconds(1)),
            ),
            (storage_date(source_created), base.expires.clone()),
            (base.issued.clone(), storage_date(source_expires)),
            (base.expires.clone(), base.expires.clone()),
            (base.expires.clone(), base.issued.clone()),
            ("-infinity".into(), base.expires.clone()),
            (base.issued.clone(), "infinity".into()),
        ] {
            let mut bad = base.clone();
            bad.issued = issued;
            bad.expires = expires;
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.clone();
        bad.created = "infinity".into();
        refused(bad.insert(&pool).await, "23514");
        for key in [String::new(), "é".repeat(513)] {
            let mut bad = base.clone();
            bad.message = key;
            refused(bad.insert(&pool).await, "23514");
        }
        for field in ["message", "founder", "tenant", "audit", "version"] {
            let mut bad = base.clone();
            match field {
                "message" => bad.message = "msg_missing".into(),
                "founder" => bad.founder = sender.clone(),
                "tenant" => bad.tenant = foreign_tenant.clone(),
                "audit" => bad.authz = foreign_authz.clone(),
                "version" => bad.version = 2,
                _ => unreachable!(),
            }
            refused(bad.insert(&pool).await, "23503");
        }
        base.insert(&pool).await.unwrap();
        let mut next_policy = policy.clone();
        next_policy.version = 2;
        next_policy.root =
            json!({"calls":9,"input_tokens":90,"output_tokens":180,"wall_clock_seconds":9});
        next_policy.depth = 9;
        next_policy.concurrent = 3;
        next_policy.insert(&pool).await.unwrap();
        sqlx::query("INSERT INTO mailbox_allocations (tenant_id,recipient_role,policy_version,created_at,updated_at)
                     VALUES ($1,$2,1,clock_timestamp(),clock_timestamp())")
            .bind(&tenant).bind(&recipient).execute(&pool).await.unwrap();
        sqlx::query("UPDATE mailbox_allocations SET policy_version=2 WHERE tenant_id=$1 AND recipient_role=$2")
            .bind(&tenant).bind(&recipient).execute(&pool).await.unwrap();
        let (Json(caps), depth, concurrent): (Json<MailboxResources>, i64, i64) = sqlx::query_as(
            "SELECT p.per_root,p.max_reply_depth,p.max_concurrent
               FROM mailbox_roots r JOIN mailbox_policy_versions p
                 ON (p.tenant_id,p.recipient_role,p.policy_version)=
                    (r.tenant_id,r.founder_role,r.policy_version)
              WHERE r.tenant_id=$1 AND r.root_message_id=$2",
        )
        .bind(&tenant)
        .bind(&message)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(serde_json::to_value(caps).unwrap(), policy.root);
        assert_eq!((depth, concurrent), (2, 1));
        refused(sqlx::query("UPDATE mailbox_roots SET policy_version=2 WHERE tenant_id=$1 AND root_message_id=$2")
            .bind(&tenant).bind(&message).execute(&pool).await, "23514");
        refused(sqlx::query("UPDATE mailbox_roots SET expires_at=expires_at + interval '1 second' WHERE tenant_id=$1 AND root_message_id=$2")
            .bind(&tenant).bind(&message).execute(&pool).await, "23514");
        // The legacy message reference is opaque and byte bounded, not a UUID.
        let full_reference = "é".repeat(512);
        sqlx::query(
            "INSERT INTO role_messages
                     (message_id,tenant_id,sender_id,recipient_role,kind,body,
                      reply_to,idempotency_key,created_at,expires_at)
                     SELECT $2,tenant_id,sender_id,recipient_role,kind,body,
                            reply_to,'root-reference-limit',created_at,expires_at
                       FROM role_messages WHERE message_id=$1",
        )
        .bind(&message)
        .bind(&full_reference)
        .execute(&pool)
        .await
        .unwrap();
        let mut second = base.clone();
        second.message = full_reference.clone();
        second.insert(&pool).await.unwrap();
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let root = order
            .iter()
            .position(|name| name == "mailbox_roots")
            .unwrap();
        for parent in [
            "role_messages",
            "mailbox_policy_versions",
            "authorization_records",
        ] {
            assert!(order.iter().position(|name| name == parent).unwrap() < root);
        }
        let carried = reasonbraid_server::tenant_export::read_carried(&mut connection, &tenant)
            .await
            .unwrap();
        let rows = &carried["mailbox_roots"];
        assert_eq!(rows.len(), 2);
        assert!(rows
            .iter()
            .all(|r| r["policy_version"] == 1 && r["founder_role"] == recipient));
        assert!(rows.iter().any(|r| r["root_message_id"] == full_reference));
        drop(connection);
        pg_cleanup::delete_tables(
            &pool,
            &[
                "mailbox_local_bindings",
                "mailbox_corrections",
                "mailbox_answers",
                "mailbox_report_receipts",
                "mailbox_command_accounting",
                "mailbox_claim_receipts",
                "mailbox_commands",
                "mailbox_handlings",
                "mailbox_message_lineage",
                "mailbox_roots",
            ],
        )
        .await
        .unwrap();
        for (table, expected) in [
            ("mailbox_roots", 0),
            ("mailbox_policy_versions", 2),
            ("role_messages", 2),
        ] {
            let sql = format!("SELECT count(*) FROM {table} WHERE tenant_id=$1");
            assert_eq!(count(&pool, &sql, &tenant).await, expected);
        }
    }

    #[derive(Clone)]
    struct LineageRow {
        tenant: String,
        message: String,
        recipient: String,
        root: String,
        depth: Option<i64>,
        created: String,
    }

    impl LineageRow {
        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_message_lineage
                 (tenant_id,message_id,recipient_role,root_message_id,input_depth,created_at)
                 VALUES ($1,$2,$3,$4,$5,($6::TEXT)::TIMESTAMPTZ)",
            )
            .bind(&self.tenant)
            .bind(&self.message)
            .bind(&self.recipient)
            .bind(&self.root)
            .bind(self.depth)
            .bind(&self.created)
            .execute(pool)
            .await
        }

        async fn admit(
            &self,
            pool: &PgPool,
            authz: &str,
            at: &str,
        ) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_handlings
                 (tenant_id,input_message_id,recipient_role,initial_authz_ref,admitted_at)
                 VALUES ($1,$2,$3,$4,($5::TEXT)::TIMESTAMPTZ)",
            )
            .bind(&self.tenant)
            .bind(&self.message)
            .bind(&self.recipient)
            .bind(authz)
            .bind(at)
            .execute(pool)
            .await
        }
    }

    #[tokio::test]
    async fn lineage_and_logical_admission_keep_one_original_identity() {
        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let client = reqwest::Client::new();
        let (tenant, admin, sender, recipient) =
            tenant_with_two_roles(&client, &server.base(), "lineage-storage").await;
        let (foreign_tenant, foreign_admin, _, _) =
            tenant_with_two_roles(&client, &server.base(), "lineage-foreign").await;
        let authz = audit_fixture(&pool, &tenant, &admin).await;
        let foreign_authz = audit_fixture(&pool, &foreign_tenant, &foreign_admin).await;
        let (status, receipt) = send(
            &client,
            &server.base(),
            &sender,
            question(&recipient, "lineage-source"),
        )
        .await;
        assert_eq!(status, 201, "{receipt}");
        let message = receipt["message_id"].as_str().unwrap().to_owned();
        let (source_created, source_expires): (OffsetDateTime, OffsetDateTime) =
            sqlx::query_as("SELECT created_at, expires_at FROM role_messages WHERE message_id=$1")
                .bind(&message)
                .fetch_one(&pool)
                .await
                .unwrap();
        for table in ["mailbox_message_lineage", "mailbox_handlings"] {
            assert_eq!(
                count(
                    &pool,
                    &format!("SELECT count(*) FROM {table} WHERE tenant_id=$1"),
                    &tenant
                )
                .await,
                0
            );
        }
        let policy = PolicyRow {
            tenant: tenant.clone(),
            role: recipient.clone(),
            version: 1,
            enabled: false,
            total: json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}),
            attempt: json!({"calls":1,"input_tokens":10,"output_tokens":20,"wall_clock_seconds":1}),
            root: json!({"calls":3,"input_tokens":30,"output_tokens":60,"wall_clock_seconds":3}),
            depth: 2,
            concurrent: 1,
            issued: storage_date(source_created),
            expires: storage_date(source_expires - Duration::seconds(1)),
            authz: authz.clone(),
        };
        policy.insert(&pool).await.unwrap();
        let root = RootRow {
            tenant: tenant.clone(),
            message: message.clone(),
            founder: recipient.clone(),
            version: 1,
            issued: policy.issued.clone(),
            expires: policy.expires.clone(),
            authz: authz.clone(),
            created: storage_date(source_created),
        };
        root.insert(&pool).await.unwrap();
        // Public send derives a known parent's reply lineage. Prepare these
        // real source messages before publishing parent lineage, so each later
        // schema INSERT tests its intended constraint rather than a duplicate.
        // Their manually selected depths are storage fixtures, not ancestry proof.
        let mut replies = Vec::new();
        for (key, depth, can_admit) in [
            ("lineage-reply", Some(1), true),
            ("lineage-stopped", None, false),
            ("lineage-at-cap", Some(2), false),
        ] {
            let (status, reply) = send(
                &client,
                &server.base(),
                &recipient,
                json!({
                    "recipient_role":sender,"kind":"reply","body":"manual reply",
                    "reply_to":message,"idempotency_key":key,
                }),
            )
            .await;
            assert_eq!(status, 201, "{reply}");
            let reply_id = reply["message_id"].as_str().unwrap().to_owned();
            let created: OffsetDateTime =
                sqlx::query_scalar("SELECT created_at FROM role_messages WHERE message_id=$1")
                    .bind(&reply_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            let lineage = LineageRow {
                tenant: tenant.clone(),
                message: reply_id,
                recipient: sender.clone(),
                root: message.clone(),
                depth,
                created: storage_date(created),
            };
            replies.push((lineage, can_admit));
        }
        assert_eq!(
            count(&pool, "SELECT count(*) FROM mailbox_message_lineage WHERE tenant_id=$1", &tenant).await,
            0,
            "storage fixtures must precede parent lineage so public send does not derive their rows"
        );
        let base = LineageRow {
            tenant: tenant.clone(),
            message: message.clone(),
            recipient: recipient.clone(),
            root: message.clone(),
            depth: Some(0),
            created: storage_date(source_created),
        };
        for depth in [None, Some(-1), Some(1), Some(u32::MAX as i64 + 1)] {
            let mut bad = base.clone();
            bad.depth = depth;
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.clone();
        bad.created = "infinity".into();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.clone();
        bad.recipient = sender.clone();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.clone();
        bad.tenant = foreign_tenant.clone();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.clone();
        bad.message = "msg_missing".into();
        bad.depth = Some(1);
        refused(bad.insert(&pool).await, "23503");
        base.insert(&pool).await.unwrap();
        refused(base.insert(&pool).await, "23505");
        for at in [
            storage_date(source_created - Duration::seconds(1)),
            policy.expires.clone(),
            storage_date(source_expires),
            "infinity".into(),
        ] {
            refused(base.admit(&pool, &authz, &at).await, "23514");
        }
        refused(
            base.admit(&pool, &foreign_authz, &base.created).await,
            "23503",
        );
        let mut bad = base.clone();
        bad.recipient = sender.clone();
        refused(bad.admit(&pool, &authz, &base.created).await, "23503");
        let mut bad = base.clone();
        bad.message = "msg_missing".into();
        refused(bad.admit(&pool, &authz, &base.created).await, "23503");
        base.admit(&pool, &authz, &base.created).await.unwrap();
        refused(base.admit(&pool, &authz, &base.created).await, "23505");
        refused(sqlx::query("UPDATE mailbox_message_lineage SET input_depth=1 WHERE tenant_id=$1 AND message_id=$2")
            .bind(&tenant).bind(&message).execute(&pool).await, "23514");
        refused(sqlx::query("UPDATE mailbox_handlings SET admitted_at=admitted_at + interval '1 second' WHERE tenant_id=$1 AND input_message_id=$2")
            .bind(&tenant).bind(&message).execute(&pool).await, "23514");

        let (_, ordinary) = send(
            &client,
            &server.base(),
            &sender,
            question(&recipient, "lineage-not-reply"),
        )
        .await;
        let mut nonreply = base.clone();
        nonreply.message = ordinary["message_id"].as_str().unwrap().into();
        nonreply.depth = Some(1);
        refused(nonreply.insert(&pool).await, "23514");
        for (lineage, can_admit) in replies {
            if can_admit {
                let mut bad = lineage.clone();
                bad.root = "msg_missing_root".into();
                refused(bad.insert(&pool).await, "23503");
                let mut bad = lineage.clone();
                bad.depth = Some(0);
                refused(bad.insert(&pool).await, "23514");
            }
            lineage.insert(&pool).await.unwrap();
            if can_admit {
                refused(lineage.admit(&pool, &authz, &base.created).await, "23514");
                lineage
                    .admit(&pool, &authz, &lineage.created)
                    .await
                    .unwrap();
            } else {
                refused(
                    lineage.admit(&pool, &authz, &lineage.created).await,
                    "23514",
                );
            }
        }
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let at = |name| order.iter().position(|v| v == name).unwrap();
        assert!(at("role_messages") < at("mailbox_message_lineage"));
        assert!(at("mailbox_roots") < at("mailbox_message_lineage"));
        assert!(at("mailbox_message_lineage") < at("mailbox_handlings"));
        assert!(at("authorization_records") < at("mailbox_handlings"));
        let carried = reasonbraid_server::tenant_export::read_carried(&mut connection, &tenant)
            .await
            .unwrap();
        assert_eq!(carried["mailbox_message_lineage"].len(), 4);
        assert!(carried["mailbox_message_lineage"]
            .iter()
            .all(|r| r["root_message_id"] == message));
        assert_eq!(carried["mailbox_handlings"].len(), 2);
        drop(connection);
        pg_cleanup::delete_tables(
            &pool,
            &[
                "mailbox_local_bindings",
                "mailbox_corrections",
                "mailbox_answers",
                "mailbox_report_receipts",
                "mailbox_command_accounting",
                "mailbox_claim_receipts",
                "mailbox_commands",
                "mailbox_handlings",
                "mailbox_message_lineage",
            ],
        )
        .await
        .unwrap();
        for (table, expected) in [
            ("mailbox_handlings", 0),
            ("mailbox_message_lineage", 0),
            ("mailbox_roots", 1),
            ("role_messages", 5),
        ] {
            assert_eq!(
                count(
                    &pool,
                    &format!("SELECT count(*) FROM {table} WHERE tenant_id=$1"),
                    &tenant
                )
                .await,
                expected
            );
        }
    }

    #[derive(Clone)]
    struct CommandRow {
        id: String,
        tenant: String,
        input: String,
        recipient: String,
        version: i64,
        authz: String,
        node: String,
        epoch: i64,
        reservation: String,
        held: Value,
        digest: Vec<u8>,
        issued: String,
        expires: String,
    }

    impl CommandRow {
        fn fresh(&self) -> Self {
            let mut row = self.clone();
            row.id = reasonbraid_core::MailboxCommandId::new().to_string();
            row.reservation = reasonbraid_core::MailboxReservationId::new().to_string();
            row
        }

        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_commands
                 (command_id,tenant_id,input_message_id,recipient_role,policy_version,
                  authz_ref,node_id,lease_epoch,reservation_id,held,input_body_sha256,
                  issued_at,expires_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,
                         ($12::TEXT)::TIMESTAMPTZ,($13::TEXT)::TIMESTAMPTZ)",
            )
            .bind(&self.id)
            .bind(&self.tenant)
            .bind(&self.input)
            .bind(&self.recipient)
            .bind(self.version)
            .bind(&self.authz)
            .bind(&self.node)
            .bind(self.epoch)
            .bind(&self.reservation)
            .bind(&self.held)
            .bind(&self.digest)
            .bind(&self.issued)
            .bind(&self.expires)
            .execute(pool)
            .await
        }

        async fn bind_local(
            &self,
            pool: &PgPool,
            node: &str,
            epoch: i64,
            at: &str,
        ) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_local_bindings
                 (command_id,tenant_id,node_id,lease_epoch,bound_at)
                 VALUES ($1,$2,$3,$4,($5::TEXT)::TIMESTAMPTZ)",
            )
            .bind(&self.id)
            .bind(&self.tenant)
            .bind(node)
            .bind(epoch)
            .bind(at)
            .execute(pool)
            .await
        }
    }

    #[tokio::test]
    async fn original_commands_and_site_bindings_preserve_scoped_history() {
        use sha2::{Digest, Sha256};
        use sqlx::types::Json;

        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let client = reqwest::Client::new();
        let (tenant, admin, sender, recipient) =
            tenant_with_two_roles(&client, &server.base(), "command-storage").await;
        let (foreign_tenant, foreign_admin, foreign_node, _) =
            tenant_with_two_roles(&client, &server.base(), "command-foreign").await;
        let authz = audit_fixture(&pool, &tenant, &admin).await;
        let foreign_authz = audit_fixture(&pool, &foreign_tenant, &foreign_admin).await;
        let mut draft = question(&recipient, "command-source");
        draft["body"] = json!("  source é🦀\nbody  ");
        let (status, receipt) = send(&client, &server.base(), &sender, draft).await;
        assert_eq!(status, 201, "{receipt}");
        let message = receipt["message_id"].as_str().unwrap().to_owned();
        let (created, expires, body): (OffsetDateTime, OffsetDateTime, String) = sqlx::query_as(
            "SELECT created_at,expires_at,body FROM role_messages WHERE message_id=$1",
        )
        .bind(&message)
        .fetch_one(&pool)
        .await
        .unwrap();
        for table in ["mailbox_commands", "mailbox_local_bindings"] {
            assert_eq!(
                count(
                    &pool,
                    &format!("SELECT count(*) FROM {table} WHERE tenant_id=$1"),
                    &tenant
                )
                .await,
                0
            );
        }
        let founding = PolicyRow {
            tenant: tenant.clone(),
            role: recipient.clone(),
            version: 1,
            enabled: false,
            total: json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}),
            attempt: json!({"calls":1,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":1}),
            root: json!({"calls":3,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":3}),
            depth: 2,
            concurrent: 1,
            issued: storage_date(created),
            expires: storage_date(expires - Duration::seconds(1)),
            authz: authz.clone(),
        };
        founding.insert(&pool).await.unwrap();
        let root = RootRow {
            tenant: tenant.clone(),
            message: message.clone(),
            founder: recipient.clone(),
            version: 1,
            issued: founding.issued.clone(),
            expires: founding.expires.clone(),
            authz: authz.clone(),
            created: storage_date(created),
        };
        root.insert(&pool).await.unwrap();
        let lineage = LineageRow {
            tenant: tenant.clone(),
            message: message.clone(),
            recipient: recipient.clone(),
            root: message.clone(),
            depth: Some(0),
            created: storage_date(created),
        };
        lineage.insert(&pool).await.unwrap();
        lineage
            .admit(&pool, &authz, &lineage.created)
            .await
            .unwrap();
        let mut current = founding.clone();
        current.version = 2;
        current.attempt = json!({"calls":u64::MAX,"input_tokens":u64::MAX,"output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX});
        current.root = current.attempt.clone();
        current.insert(&pool).await.unwrap();
        let mut narrow = current.clone();
        narrow.version = 3;
        narrow.attempt =
            json!({"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1});
        narrow.insert(&pool).await.unwrap();
        let mut short = current.clone();
        short.version = 4;
        short.issued = storage_date(created + Duration::seconds(1));
        short.expires = storage_date(expires - Duration::seconds(2));
        short.insert(&pool).await.unwrap();
        let base = CommandRow {
            id: reasonbraid_core::MailboxCommandId::new().to_string(),
            tenant: tenant.clone(),
            input: message.clone(),
            recipient: recipient.clone(),
            version: 2,
            authz: authz.clone(),
            node: recipient.clone(),
            epoch: 1,
            reservation: reasonbraid_core::MailboxReservationId::new().to_string(),
            held: founding.attempt.clone(),
            digest: Sha256::digest(body.as_bytes()).to_vec(),
            issued: founding.issued.clone(),
            expires: founding.expires.clone(),
        };
        // Fresh IDs ensure data/FK refusals cannot be masked by duplicates.
        for invalid in [
            Value::Null,
            json!({"calls":1}),
            json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1}),
            json!({"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}),
            json!({"calls":1,"input_tokens":-1,"output_tokens":0,"wall_clock_seconds":1}),
            json!({"calls":1,"input_tokens":0.5,"output_tokens":0,"wall_clock_seconds":1}),
            json!({"calls":1,"input_tokens":"0","output_tokens":0,"wall_clock_seconds":1}),
            json!({"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1,"extra":0}),
        ] {
            let mut bad = base.fresh();
            bad.held = invalid;
            refused(bad.insert(&pool).await, "23514");
        }
        for dimension in ["calls", "wall_clock_seconds"] {
            let mut bad = base.fresh();
            bad.held[dimension] = json!(4);
            refused(bad.insert(&pool).await, "23514");
        }
        for digest in [vec![0; 31], vec![0; 32]] {
            let mut bad = base.fresh();
            bad.digest = digest;
            refused(bad.insert(&pool).await, "23514");
        }
        for (issued, until) in [
            (
                storage_date(created - Duration::seconds(1)),
                base.expires.clone(),
            ),
            (base.issued.clone(), storage_date(expires)),
            (base.issued.clone(), base.issued.clone()),
            (base.issued.clone(), "infinity".into()),
        ] {
            let mut bad = base.fresh();
            bad.issued = issued;
            bad.expires = until;
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.fresh();
        bad.epoch = 0;
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.node.clear();
        refused(bad.insert(&pool).await, "23514");
        for policy in [3, 4] {
            let mut bad = base.fresh();
            bad.version = policy;
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.fresh();
        bad.version = 4;
        bad.issued = storage_date(created + Duration::seconds(2));
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.version = 99;
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.authz = foreign_authz;
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.recipient = sender.clone();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.input = "msg_missing".into();
        refused(bad.insert(&pool).await, "23503");
        base.insert(&pool).await.unwrap();
        let (Json(held), digest): (Json<MailboxResources>, Vec<u8>) = sqlx::query_as(
            "SELECT held,input_body_sha256 FROM mailbox_commands WHERE command_id=$1",
        )
        .bind(&base.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(serde_json::to_value(held).unwrap(), base.held);
        assert_eq!(digest, base.digest);
        refused(base.insert(&pool).await, "23505");
        let mut duplicate = base.fresh();
        duplicate.reservation = base.reservation.clone();
        refused(duplicate.insert(&pool).await, "23505");
        refused(
            sqlx::query("UPDATE mailbox_commands SET held=$2 WHERE command_id=$1")
                .bind(&base.id)
                .bind(json!({"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1}))
                .execute(&pool)
                .await,
            "23514",
        );
        // Carried history exists before any site-local node/binding. These SQL
        // node fixtures establish only FK data, not enrollment/lease authority.
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_local_bindings WHERE tenant_id=$1",
                &tenant
            )
            .await,
            0
        );
        for (owner, node) in [
            (&tenant, &recipient),
            (&tenant, &sender),
            (&foreign_tenant, &foreign_node),
        ] {
            let host = format!("host_{}", uuid::Uuid::now_v7().simple());
            sqlx::query("INSERT INTO hosts (host_id,tenant_id) VALUES ($1,$2)")
                .bind(&host)
                .bind(owner)
                .execute(&pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO nodes (node_id,host_id,tenant_id) VALUES ($1,$2,$3)")
                .bind(node)
                .bind(&host)
                .bind(owner)
                .execute(&pool)
                .await
                .unwrap();
        }
        refused(
            base.bind_local(&pool, &sender, 1, &base.issued).await,
            "23514",
        );
        refused(
            base.bind_local(&pool, &recipient, 2, &base.issued).await,
            "23514",
        );
        for at in [
            storage_date(created - Duration::seconds(1)),
            base.expires.clone(),
            "infinity".into(),
        ] {
            refused(base.bind_local(&pool, &recipient, 1, &at).await, "23514");
        }
        let mut foreign = base.clone();
        foreign.tenant = foreign_tenant;
        refused(
            foreign
                .bind_local(&pool, &foreign_node, 1, &base.issued)
                .await,
            "23503",
        );
        let mut no_node = base.fresh();
        no_node.node = "node_history_only".into();
        no_node.held = json!({"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1});
        no_node.insert(&pool).await.unwrap();
        refused(
            no_node
                .bind_local(&pool, &no_node.node, 1, &base.issued)
                .await,
            "23503",
        );
        base.bind_local(&pool, &recipient, 1, &base.issued)
            .await
            .unwrap();
        refused(
            base.bind_local(&pool, &recipient, 1, &base.issued).await,
            "23505",
        );
        refused(
            sqlx::query("UPDATE mailbox_local_bindings SET lease_epoch=2 WHERE command_id=$1")
                .bind(&base.id)
                .execute(&pool)
                .await,
            "23514",
        );
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let at = |name| order.iter().position(|v| v == name).unwrap();
        assert!(at("mailbox_handlings") < at("mailbox_commands"));
        assert!(at("mailbox_policy_versions") < at("mailbox_commands"));
        assert!(!order.iter().any(|v| v == "mailbox_local_bindings"));
        let carried = reasonbraid_server::tenant_export::read_carried(&mut connection, &tenant)
            .await
            .unwrap();
        assert_eq!(carried["mailbox_commands"].len(), 2);
        assert!(!carried.contains_key("mailbox_local_bindings"));
        assert!(carried["mailbox_commands"]
            .iter()
            .any(|r| r["command_id"] == base.id
                && r["reservation_id"] == base.reservation
                && r["lease_epoch"] == 1));
        drop(connection);
        pg_cleanup::delete_tables(
            &pool,
            &[
                "mailbox_local_bindings",
                "mailbox_corrections",
                "mailbox_answers",
                "mailbox_report_receipts",
                "mailbox_command_accounting",
                "mailbox_claim_receipts",
                "mailbox_commands",
            ],
        )
        .await
        .unwrap();
        for (table, expected) in [
            ("mailbox_commands", 0),
            ("mailbox_local_bindings", 0),
            ("mailbox_handlings", 1),
            ("nodes", 2),
        ] {
            assert_eq!(
                count(
                    &pool,
                    &format!("SELECT count(*) FROM {table} WHERE tenant_id=$1"),
                    &tenant
                )
                .await,
                expected
            );
        }
    }

    #[derive(Clone)]
    struct AccountingRow {
        command: String,
        tenant: String,
        recorded: String,
        state: String,
        exposed: Option<String>,
        received: Option<String>,
        closed: Option<String>,
        attempt: Option<String>,
        reason: Option<String>,
        observed: Option<Value>,
        charged: Option<Value>,
    }

    impl AccountingRow {
        fn reserved(command: &CommandRow) -> Self {
            Self {
                command: command.id.clone(),
                tenant: command.tenant.clone(),
                recorded: command.issued.clone(),
                state: "reserved".into(),
                exposed: None,
                received: None,
                closed: None,
                attempt: None,
                reason: None,
                observed: None,
                charged: None,
            }
        }

        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_command_accounting
                 (command_id,tenant_id,recorded_at,state,exposed_at,received_at,
                  closed_at,attempt_id,no_reply_reason,observed_usage,charged_dimensions)
                 VALUES ($1,$2,($3::TEXT)::TIMESTAMPTZ,$4,($5::TEXT)::TIMESTAMPTZ,
                         ($6::TEXT)::TIMESTAMPTZ,($7::TEXT)::TIMESTAMPTZ,$8,$9,$10,$11)",
            )
            .bind(&self.command)
            .bind(&self.tenant)
            .bind(&self.recorded)
            .bind(&self.state)
            .bind(&self.exposed)
            .bind(&self.received)
            .bind(&self.closed)
            .bind(&self.attempt)
            .bind(&self.reason)
            .bind(&self.observed)
            .bind(&self.charged)
            .execute(pool)
            .await
        }

        async fn update(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "UPDATE mailbox_command_accounting SET state=$3,
                     exposed_at=($4::TEXT)::TIMESTAMPTZ,received_at=($5::TEXT)::TIMESTAMPTZ,
                     closed_at=($6::TEXT)::TIMESTAMPTZ,attempt_id=$7,no_reply_reason=$8,
                     observed_usage=$9,charged_dimensions=$10
                 WHERE command_id=$1 AND tenant_id=$2",
            )
            .bind(&self.command)
            .bind(&self.tenant)
            .bind(&self.state)
            .bind(&self.exposed)
            .bind(&self.received)
            .bind(&self.closed)
            .bind(&self.attempt)
            .bind(&self.reason)
            .bind(&self.observed)
            .bind(&self.charged)
            .execute(pool)
            .await
        }
    }

    async fn expired_accounting_command(pool: &PgPool, server: &TestServer) -> CommandRow {
        use sha2::{Digest, Sha256};
        let client = reqwest::Client::new();
        let (tenant, admin, sender, recipient) =
            tenant_with_two_roles(&client, &server.base(), "accounting-storage").await;
        let authz = audit_fixture(pool, &tenant, &admin).await;
        let message = format!("msg_{}", uuid::Uuid::now_v7().simple());
        let body = "accounting é";
        // Historical SQL DATA only. The fixture audit is not an assertion of
        // authorization in 2000; no current issuer/lease/producer is exercised.
        sqlx::query(
            "INSERT INTO role_messages
                     (message_id,tenant_id,sender_id,recipient_role,kind,body,
                      idempotency_key,created_at,expires_at)
                     VALUES ($1,$2,$3,$4,'question',$5,'accounting-history',
                             '2000-01-01T00:00:00Z','2000-01-01T00:01:00Z')",
        )
        .bind(&message)
        .bind(&tenant)
        .bind(&sender)
        .bind(&recipient)
        .bind(body)
        .execute(pool)
        .await
        .unwrap();
        let held =
            json!({"calls":3,"input_tokens":100,"output_tokens":200,"wall_clock_seconds":10});
        let policy = PolicyRow {
            tenant: tenant.clone(),
            role: recipient.clone(),
            version: 1,
            enabled: false,
            total: json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}),
            attempt: held.clone(),
            root: json!({"calls":9,"input_tokens":300,"output_tokens":600,"wall_clock_seconds":30}),
            depth: 2,
            concurrent: 1,
            issued: "2000-01-01T00:00:00Z".into(),
            expires: "2000-01-01T00:01:00Z".into(),
            authz: authz.clone(),
        };
        policy.insert(pool).await.unwrap();
        RootRow {
            tenant: tenant.clone(),
            message: message.clone(),
            founder: recipient.clone(),
            version: 1,
            issued: policy.issued.clone(),
            expires: policy.expires.clone(),
            authz: authz.clone(),
            created: policy.issued.clone(),
        }
        .insert(pool)
        .await
        .unwrap();
        let lineage = LineageRow {
            tenant: tenant.clone(),
            message: message.clone(),
            recipient: recipient.clone(),
            root: message.clone(),
            depth: Some(0),
            created: policy.issued.clone(),
        };
        lineage.insert(pool).await.unwrap();
        lineage.admit(pool, &authz, &policy.issued).await.unwrap();
        CommandRow {
            id: reasonbraid_core::MailboxCommandId::new().to_string(),
            tenant,
            input: message,
            recipient: recipient.clone(),
            version: 1,
            authz,
            node: recipient,
            epoch: 1,
            reservation: reasonbraid_core::MailboxReservationId::new().to_string(),
            held,
            digest: Sha256::digest(body.as_bytes()).to_vec(),
            issued: policy.issued,
            expires: policy.expires,
        }
    }

    async fn effective_accounting(
        pool: &PgPool,
        command: &CommandRow,
    ) -> (bool, bool, Option<String>, Value) {
        use sqlx::types::Json;
        let (present, valid, state, Json(amount)): (
            bool,
            bool,
            Option<String>,
            Json<MailboxResources>,
        ) = sqlx::query_as(
            "SELECT accounting_present,accounting_valid,state,effective_dimensions
                            FROM mailbox_accounting_effective WHERE tenant_id=$1 AND command_id=$2",
        )
        .bind(&command.tenant)
        .bind(&command.id)
        .fetch_one(pool)
        .await
        .unwrap();
        (present, valid, state, serde_json::to_value(amount).unwrap())
    }

    #[tokio::test]
    async fn accounting_retains_unknown_and_missing_holds_beyond_expiry() {
        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let base = expired_accounting_command(&pool, &server).await;
        base.insert(&pool).await.unwrap();
        assert!(
            sqlx::query_scalar::<_, bool>(
                "SELECT clock_timestamp()>expires_at FROM mailbox_commands WHERE command_id=$1"
            )
            .bind(&base.id)
            .fetch_one(&pool)
            .await
            .unwrap(),
            "actual database clock is after the historical window"
        );
        assert_eq!(
            effective_accounting(&pool, &base).await,
            (false, false, None, base.held.clone())
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1",
                &base.tenant
            )
            .await,
            0
        );
        let foreign = enroll(
            &reqwest::Client::new(),
            &server.base(),
            json!({"kind":"human","name":"accounting-foreign"}),
        )
        .await;
        let mut bad = AccountingRow::reserved(&base);
        bad.tenant = foreign["tenant_id"].as_str().unwrap().into();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = AccountingRow::reserved(&base);
        bad.command = "mbc_missing".into();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = AccountingRow::reserved(&base);
        bad.recorded = "infinity".into();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = AccountingRow::reserved(&base);
        bad.recorded = base.expires.clone();
        refused(bad.insert(&pool).await, "23514");
        let second = "2000-01-01T00:00:01Z";
        let third = "2000-01-01T00:00:02Z";
        let late = "2000-01-01T00:01:01Z";
        let zero = json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0});
        let unknown_command = base.fresh();
        unknown_command.insert(&pool).await.unwrap();
        let mut unknown = AccountingRow::reserved(&unknown_command);
        unknown.insert(&pool).await.unwrap();
        assert_eq!(
            effective_accounting(&pool, &unknown_command).await.3,
            base.held
        );
        refused(unknown.update(&pool).await, "23514");
        refused(sqlx::query("UPDATE mailbox_command_accounting SET state='offered',exposed_at=$2::TEXT::TIMESTAMPTZ,recorded_at=$2::TEXT::TIMESTAMPTZ WHERE command_id=$1")
            .bind(&unknown.command).bind(second).execute(&pool).await,"23514");
        unknown.state = "offered".into();
        unknown.exposed = Some(second.into());
        unknown.update(&pool).await.unwrap();
        assert_eq!(
            effective_accounting(&pool, &unknown_command).await.3,
            base.held
        );
        let mut invalid_release = unknown.clone();
        invalid_release.state = "released_unexposed".into();
        invalid_release.closed = Some(late.into());
        refused(invalid_release.update(&pool).await, "23514");
        unknown.state = "received".into();
        unknown.received = Some(third.into());
        let mut changed_exposure = unknown.clone();
        changed_exposure.exposed = Some(third.into());
        refused(changed_exposure.update(&pool).await, "23514");
        unknown.update(&pool).await.unwrap();
        assert_eq!(
            effective_accounting(&pool, &unknown_command).await.3,
            base.held
        );
        unknown.state = "outcome_unknown".into();
        unknown.closed = Some(late.into());
        unknown.observed = Some(zero.clone());
        unknown.attempt = Some(reasonbraid_core::ProviderAttemptId::new().to_string());
        unknown.update(&pool).await.unwrap();
        assert_eq!(
            effective_accounting(&pool, &unknown_command).await,
            (
                true,
                true,
                Some("outcome_unknown".into()),
                base.held.clone()
            )
        );
        let mut reopen = unknown.clone();
        reopen.state = "answered".into();
        reopen.charged = Some(zero.clone());
        refused(reopen.update(&pool).await, "23514");
        let mut reopen = unknown.clone();
        reopen.state = "released_unexposed".into();
        refused(reopen.update(&pool).await, "23514");

        let private_command = base.fresh();
        private_command.insert(&pool).await.unwrap();
        let mut private = AccountingRow::reserved(&private_command);
        private.insert(&pool).await.unwrap();
        private.state = "released_unexposed".into();
        private.closed = Some(late.into());
        private.update(&pool).await.unwrap();
        assert_eq!(effective_accounting(&pool, &private_command).await.3, zero);
        let mut reopened = private.clone();
        reopened.state = "offered".into();
        reopened.exposed = Some(second.into());
        refused(reopened.update(&pool).await, "23514");

        let known_command = base.fresh();
        known_command.insert(&pool).await.unwrap();
        let mut known = AccountingRow::reserved(&known_command);
        known.insert(&pool).await.unwrap();
        known.state = "offered".into();
        known.exposed = Some(second.into());
        known.update(&pool).await.unwrap();
        known.state = "answered".into();
        known.closed = Some(late.into());
        known.attempt = Some(reasonbraid_core::ProviderAttemptId::new().to_string());
        known.observed = Some(json!({"calls":0,"input_tokens":150,"output_tokens":null}));
        known.charged =
            Some(json!({"calls":0,"input_tokens":150,"output_tokens":0,"wall_clock_seconds":10}));
        refused(known.update(&pool).await, "23514");
        assert_eq!(
            effective_accounting(&pool, &known_command)
                .await
                .2
                .as_deref(),
            Some("offered")
        );
        known.charged =
            Some(json!({"calls":0,"input_tokens":150,"output_tokens":200,"wall_clock_seconds":10}));
        known.update(&pool).await.unwrap();
        assert_eq!(
            effective_accounting(&pool, &known_command).await.3,
            known.charged.clone().unwrap()
        );
        refused(known.update(&pool).await, "23514");

        // Valid carried terminal INSERT is permitted as history, not a new
        // transition/issuer claim. No invented reserved-state import backfill.
        let failure_command = base.fresh();
        failure_command.insert(&pool).await.unwrap();
        let mut failure = AccountingRow::reserved(&failure_command);
        failure.state = "closed_no_reply".into();
        failure.exposed = Some(second.into());
        failure.received = Some(third.into());
        failure.closed = Some(late.into());
        failure.attempt = Some(reasonbraid_core::ProviderAttemptId::new().to_string());
        failure.charged = Some(base.held.clone());
        refused(failure.insert(&pool).await, "23514");
        failure.reason = Some("unrecognized_reason".into());
        refused(failure.insert(&pool).await, "23514");
        failure.reason = Some("known_failure".into());
        failure.insert(&pool).await.unwrap();
        assert_eq!(
            effective_accounting(&pool, &failure_command).await.3,
            base.held
        );
        refused(failure.insert(&pool).await, "23505");
        let malformed_command = base.fresh();
        malformed_command.insert(&pool).await.unwrap();
        let mut malformed = AccountingRow::reserved(&malformed_command);
        malformed.state = "outcome_unknown".into();
        malformed.exposed = Some(second.into());
        malformed.closed = Some(late.into());
        for usage in [
            Value::Null,
            json!([]),
            json!({"extra":null}),
            json!({"calls":-1}),
            json!({"input_tokens":0.5}),
            json!({"output_tokens":"1"}),
            json!({"wall_clock_seconds":true}),
            json!({"calls":{}}),
        ] {
            malformed.observed = Some(usage);
            refused(malformed.insert(&pool).await, "23514");
        }
        // Construct invalid typed DATA without bypassing any table trigger.
        let raw: Value = sqlx::query_scalar(
            "SELECT to_jsonb(a) FROM mailbox_command_accounting a WHERE command_id=$1",
        )
        .bind(&unknown.command)
        .fetch_one(&pool)
        .await
        .unwrap();
        for field in ["state", "observed_usage"] {
            let mut invalid = raw.clone();
            invalid[field] = if field == "state" {
                json!("unrecognized_state")
            } else {
                json!({"extra":null})
            };
            assert!(!sqlx::query_scalar::<_,bool>("SELECT mailbox_accounting_row_valid(jsonb_populate_record(NULL::mailbox_command_accounting,$1),c) FROM mailbox_commands c WHERE command_id=$2")
                .bind(invalid).bind(&unknown.command).fetch_one(&pool).await.unwrap());
        }
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let at = |name| order.iter().position(|v| v == name).unwrap();
        assert!(at("mailbox_commands") < at("mailbox_command_accounting"));
        let carried =
            reasonbraid_server::tenant_export::read_carried(&mut connection, &base.tenant)
                .await
                .unwrap();
        assert_eq!(carried["mailbox_command_accounting"].len(), 4);
        assert!(carried["mailbox_command_accounting"]
            .iter()
            .any(|r| r["command_id"] == unknown.command
                && r["state"] == "outcome_unknown"
                && r["observed_usage"] == zero
                && r["charged_dimensions"].is_null()));
        drop(connection);
        pg_cleanup::delete_tables(
            &pool,
            &[
                "mailbox_corrections",
                "mailbox_answers",
                "mailbox_report_receipts",
                "mailbox_command_accounting",
            ],
        )
        .await
        .unwrap();
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1",
                &base.tenant
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1",
                &base.tenant
            )
            .await,
            6
        );
        assert_eq!(
            effective_accounting(&pool, &known_command).await,
            (false, false, None, base.held)
        );
    }

    #[derive(Clone)]
    struct ClaimRow {
        request: String,
        tenant: String,
        recipient: String,
        node: String,
        epoch: i64,
        version: i64,
        fingerprint: Vec<u8>,
        authz: String,
        result: String,
        command: Option<String>,
        decided: String,
    }

    impl ClaimRow {
        fn offered(command: &CommandRow) -> Self {
            let row = Self {
                request: String::new(),
                tenant: command.tenant.clone(),
                recipient: command.recipient.clone(),
                node: command.node.clone(),
                epoch: command.epoch,
                version: 9,
                fingerprint: Vec::new(),
                authz: command.authz.clone(),
                result: "offered".into(),
                command: Some(command.id.clone()),
                decided: command.issued.clone(),
            };
            row.fresh()
        }

        fn fresh(&self) -> Self {
            use sha2::{Digest, Sha256};
            let mut row = self.clone();
            row.request = reasonbraid_core::RequestId::new().to_string();
            // Opaque SQL fingerprint fixture, not the future authenticated
            // request hash contract. The schema establishes storage, not origin.
            row.fingerprint = Sha256::digest(row.request.as_bytes()).to_vec();
            row
        }

        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query("INSERT INTO mailbox_claim_receipts
                         (request_id,tenant_id,recipient_role,node_id,issuing_lease_epoch,
                          channel_version,request_fingerprint,authz_ref,result,command_id,decided_at)
                         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,($11::TEXT)::TIMESTAMPTZ)")
                .bind(&self.request).bind(&self.tenant).bind(&self.recipient).bind(&self.node)
                .bind(self.epoch).bind(self.version).bind(&self.fingerprint).bind(&self.authz)
                .bind(&self.result).bind(&self.command).bind(&self.decided).execute(pool).await
        }
    }

    #[tokio::test]
    async fn claim_receipts_keep_original_request_command_and_empty_result() {
        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let command = expired_accounting_command(&pool, &server).await;
        command.insert(&pool).await.unwrap();
        let base = ClaimRow::offered(&command);
        assert_eq!(
            base.request
                .parse::<reasonbraid_core::RequestId>()
                .unwrap()
                .to_string(),
            base.request
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            0
        );
        let foreign = enroll(
            &reqwest::Client::new(),
            &server.base(),
            json!({"kind":"human","name":"claim-foreign"}),
        )
        .await;
        let foreign_tenant = foreign["tenant_id"].as_str().unwrap();
        let foreign_authz = audit_fixture(
            &pool,
            foreign_tenant,
            foreign["principal_id"].as_str().unwrap(),
        )
        .await;
        for width in [31, 33] {
            let mut bad = base.fresh();
            bad.fingerprint = vec![0; width];
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.fresh();
        bad.epoch = 0;
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.version = 0;
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.request.clear();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.node = "different_node".into();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.epoch = 2;
        refused(bad.insert(&pool).await, "23514");
        let sender: String =
            sqlx::query_scalar("SELECT sender_id FROM role_messages WHERE message_id=$1")
                .bind(&command.input)
                .fetch_one(&pool)
                .await
                .unwrap();
        let mut bad = base.fresh();
        bad.recipient = sender;
        refused(bad.insert(&pool).await, "23514");
        for decided in ["1999-12-31T23:59:59Z", "2000-01-01T00:01:00Z", "infinity"] {
            let mut bad = base.fresh();
            bad.decided = decided.into();
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.fresh();
        bad.command = Some("mbc_missing".into());
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.authz = foreign_authz;
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.tenant = foreign_tenant.into();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.command = None;
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.result = "empty".into();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.result = "other".into();
        refused(bad.insert(&pool).await, "23514");
        let mut empty = base.fresh();
        empty.result = "empty".into();
        empty.command = None;
        let mut bad = empty.fresh();
        bad.decided = "infinity".into();
        refused(bad.insert(&pool).await, "23514");
        empty.insert(&pool).await.unwrap();
        let another_empty = empty.fresh();
        another_empty.insert(&pool).await.unwrap();
        base.insert(&pool).await.unwrap();
        refused(base.insert(&pool).await, "23505");
        let mut conflicting = base.clone();
        conflicting.fingerprint = vec![0; 32];
        refused(conflicting.insert(&pool).await, "23505");
        refused(base.fresh().insert(&pool).await, "23505");
        let stored: (Vec<u8>, String, String, i64, i64) = sqlx::query_as(
            "SELECT request_fingerprint,command_id,node_id,issuing_lease_epoch,channel_version
               FROM mailbox_claim_receipts WHERE request_id=$1",
        )
        .bind(&base.request)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            stored,
            (
                base.fingerprint.clone(),
                command.id.clone(),
                command.node.clone(),
                1,
                9
            )
        );
        refused(
            sqlx::query(
                "UPDATE mailbox_claim_receipts SET request_fingerprint=$2 WHERE request_id=$1",
            )
            .bind(&base.request)
            .bind(vec![0u8; 32])
            .execute(&pool)
            .await,
            "23514",
        );
        refused(sqlx::query("UPDATE mailbox_claim_receipts SET result='offered',command_id=$2 WHERE request_id=$1")
            .bind(&empty.request).bind(&command.id).execute(&pool).await,"23514");
        let stored_empty: (String, Option<String>) = sqlx::query_as(
            "SELECT result,command_id FROM mailbox_claim_receipts WHERE request_id=$1",
        )
        .bind(&empty.request)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(stored_empty, ("empty".into(), None));
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            1
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_local_bindings WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            0
        );
        assert_eq!(
            effective_accounting(&pool, &command).await,
            (false, false, None, command.held.clone())
        );
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let at = |name| order.iter().position(|v| v == name).unwrap();
        for parent in ["agent_roles", "authorization_records", "mailbox_commands"] {
            assert!(at(parent) < at("mailbox_claim_receipts"));
        }
        let carried =
            reasonbraid_server::tenant_export::read_carried(&mut connection, &command.tenant)
                .await
                .unwrap();
        assert_eq!(carried["mailbox_claim_receipts"].len(), 3);
        assert!(carried["mailbox_claim_receipts"]
            .iter()
            .any(|r| r["request_id"] == base.request && r["command_id"] == command.id));
        assert!(carried["mailbox_claim_receipts"]
            .iter()
            .any(|r| r["request_id"] == empty.request
                && r["result"] == "empty"
                && r["command_id"].is_null()));
        drop(connection);
        pg_cleanup::delete_tables(&pool, &["mailbox_claim_receipts"])
            .await
            .unwrap();
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            1
        );
    }

    #[derive(Clone)]
    struct ReportRow {
        event: String,
        command: CommandRow,
        epoch: i64,
        version: i64,
        attempt: String,
        json: String,
        fingerprint: Vec<u8>,
        status: String,
        reply: Option<String>,
        reply_recipient: Option<String>,
        accepted: String,
    }

    fn report_time(second: u8) -> String {
        format!("2000-01-01T00:00:{second:02}Z")
    }

    impl ReportRow {
        fn new(command: &CommandRow, report: &reasonbraid_core::MailboxReport) -> Self {
            let mut row = Self {
                event: reasonbraid_core::EventId::new().to_string(),
                command: command.clone(),
                // A later current lease can convey original report history.
                // Positive stored metadata is not current lease proof/version support.
                epoch: 2,
                version: 9,
                attempt: report.attempt_id.to_string(),
                json: String::new(),
                fingerprint: Vec::new(),
                status: "outcome_unknown".into(),
                reply: None,
                reply_recipient: None,
                accepted: report_time(4),
            };
            row.set_json(serde_json::to_string(report).unwrap());
            row
        }

        fn fresh(&self) -> Self {
            let mut row = self.clone();
            row.event = reasonbraid_core::EventId::new().to_string();
            row
        }

        fn set_json(&mut self, json: String) {
            use sha2::{Digest, Sha256};
            self.fingerprint = Sha256::digest(json.as_bytes()).to_vec();
            self.json = json;
        }

        async fn insert(&self, pool: &PgPool) -> Result<PgQueryResult, sqlx::Error> {
            sqlx::query(
                "INSERT INTO mailbox_report_receipts
                 (event_id,tenant_id,command_id,input_message_id,recipient_role,node_id,
                  accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,
                  completion_status,reply_message_id,reply_recipient_role,authz_ref,accepted_at)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,
                         ($16::TEXT)::TIMESTAMPTZ)",
            )
            .bind(&self.event)
            .bind(&self.command.tenant)
            .bind(&self.command.id)
            .bind(&self.command.input)
            .bind(&self.command.recipient)
            .bind(&self.command.node)
            .bind(self.epoch)
            .bind(self.version)
            .bind(&self.attempt)
            .bind(&self.json)
            .bind(&self.fingerprint)
            .bind(&self.status)
            .bind(&self.reply)
            .bind(&self.reply_recipient)
            .bind(&self.command.authz)
            .bind(&self.accepted)
            .execute(pool)
            .await
        }
    }

    #[derive(Clone)]
    struct ReplyRow {
        id: String,
        tenant: String,
        sender: String,
        recipient: String,
        input: String,
        body: String,
        created: String,
    }

    impl ReplyRow {
        async fn new(pool: &PgPool, command: &CommandRow, body: &str, second: u8) -> Self {
            Self {
                id: format!("msg_{}", uuid::Uuid::now_v7().simple()),
                tenant: command.tenant.clone(),
                sender: command.recipient.clone(),
                recipient: sqlx::query_scalar(
                    "SELECT sender_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
                )
                .bind(&command.tenant)
                .bind(&command.input)
                .fetch_one(pool)
                .await
                .unwrap(),
                input: command.input.clone(),
                body: body.into(),
                created: report_time(second),
            }
        }

        async fn insert(&self, pool: &PgPool) {
            // Historical SQL DATA, no live send, issuer, quota or host proof.
            sqlx::query(
                "INSERT INTO role_messages
                 (message_id,tenant_id,sender_id,recipient_role,kind,body,reply_to,
                  idempotency_key,created_at,expires_at)
                 VALUES ($1,$2,$3,$4,'reply',$5,$6,$1,($7::TEXT)::TIMESTAMPTZ,
                         '2000-01-01T00:02:00Z')",
            )
            .bind(&self.id)
            .bind(&self.tenant)
            .bind(&self.sender)
            .bind(&self.recipient)
            .bind(&self.body)
            .bind(&self.input)
            .bind(&self.created)
            .execute(pool)
            .await
            .unwrap();
        }
    }

    async fn insert_answer(
        pool: &PgPool,
        report: &ReportRow,
        reply: &ReplyRow,
        published: &str,
    ) -> Result<PgQueryResult, sqlx::Error> {
        sqlx::query(
            "INSERT INTO mailbox_answers
             (tenant_id,input_message_id,recipient_role,report_event_id,reply_message_id,
              reply_recipient_role,authz_ref,published_at)
             VALUES ($1,$2,$3,$4,$5,$6,$7,($8::TEXT)::TIMESTAMPTZ)",
        )
        .bind(&report.command.tenant)
        .bind(&report.command.input)
        .bind(&report.command.recipient)
        .bind(&report.event)
        .bind(&reply.id)
        .bind(&reply.recipient)
        .bind(&report.command.authz)
        .bind(published)
        .execute(pool)
        .await
    }

    async fn terminal_report_accounting(
        pool: &PgPool,
        command: &CommandRow,
        report: &reasonbraid_core::MailboxReport,
        state: &str,
        second: u8,
    ) {
        let mut row = AccountingRow::reserved(command);
        row.state = state.into();
        row.exposed = Some(report_time(1));
        row.received = Some(report_time(2));
        row.closed = Some(report_time(second));
        row.attempt = Some(report.attempt_id.to_string());
        row.observed = report
            .usage
            .as_ref()
            .map(|v| serde_json::to_value(v).unwrap());
        if state != "outcome_unknown" {
            let held: MailboxResources = serde_json::from_value(command.held.clone()).unwrap();
            row.charged = Some(
                serde_json::to_value(
                    report
                        .reported_usage()
                        .unknown_charged_at(&held.dimensions()),
                )
                .unwrap(),
            );
        }
        if state == "closed_no_reply" {
            row.reason = Some("known_failure".into());
        }
        row.insert(pool).await.unwrap();
    }

    fn refused_constraint(result: Result<PgQueryResult, sqlx::Error>, constraint: &str) {
        let error = result.expect_err("a distinct physical attempt must not answer twice");
        let db = error.as_database_error().unwrap();
        assert_eq!(db.code().as_deref(), Some("23505"), "{error}");
        assert_eq!(db.constraint(), Some(constraint), "{error}");
    }

    #[tokio::test]
    async fn report_receipts_and_logical_answers_preserve_original_terminal_history() {
        use reasonbraid_core::{MailboxReport, ProviderAttemptId, MAX_MAILBOX_REPORT_JSON_BYTES};
        let _guard = guard().await;
        let Some(pool) = pool().await else { return };
        let server = TestServer::start(&pool).await;
        let command = expired_accounting_command(&pool, &server).await;
        command.insert(&pool).await.unwrap();
        let full: MailboxReport = serde_json::from_value(json!({
            "command_id":command.id,"attempt_id":ProviderAttemptId::new(),
            "outcome":{"status":"answer","body":"\u{1}".repeat(65536)},
            "usage":{"calls":u64::MAX,"input_tokens":u64::MAX,
                     "output_tokens":u64::MAX,"wall_clock_seconds":u64::MAX}
        }))
        .unwrap();
        terminal_report_accounting(&pool, &command, &full, "answered", 3).await;
        let reply = ReplyRow::new(&pool, &command, &"\u{1}".repeat(65536), 3).await;
        reply.insert(&pool).await;
        let mut base = ReportRow::new(&command, &full);
        base.status = "answered".into();
        base.reply = Some(reply.id.clone());
        base.reply_recipient = Some(reply.recipient.clone());
        assert_eq!(base.json.len(), MAX_MAILBOX_REPORT_JSON_BYTES);
        refused(base.insert(&pool).await, "23514"); // input has no ACK yet
        sqlx::query(
            "UPDATE role_messages SET acknowledged_at='2000-01-01T00:00:03Z' WHERE message_id=$1",
        )
        .bind(&command.input)
        .execute(&pool)
        .await
        .unwrap();
        for encoded in [
            format!("{} ", base.json),
            "!".repeat(MAX_MAILBOX_REPORT_JSON_BYTES + 1),
        ] {
            let mut bad = base.fresh();
            bad.set_json(encoded);
            // The invalid JSON arm must hit the byte bound, not JSON parsing.
            refused(bad.insert(&pool).await, "23514");
        }
        for width in [31, 32, 33] {
            let mut bad = base.fresh();
            bad.fingerprint = vec![0; width];
            refused(bad.insert(&pool).await, "23514");
        }
        for (field, value) in [
            (
                "command_id",
                json!(reasonbraid_core::MailboxCommandId::new()),
            ),
            ("attempt_id", json!(ProviderAttemptId::new())),
        ] {
            let mut bad = base.fresh();
            let mut payload = serde_json::to_value(&full).unwrap();
            payload[field] = value;
            bad.set_json(serde_json::to_string(&payload).unwrap());
            refused(bad.insert(&pool).await, "23514");
        }
        let mut changed_attempt = full.clone();
        changed_attempt.attempt_id = ProviderAttemptId::new();
        let mut bad = base.fresh();
        bad.attempt = changed_attempt.attempt_id.to_string();
        bad.set_json(serde_json::to_string(&changed_attempt).unwrap());
        refused(bad.insert(&pool).await, "23514"); // header agrees; original does not
        let mut changed_usage = full.clone();
        changed_usage.usage.as_mut().unwrap().calls = Some(0);
        let mut bad = base.fresh();
        bad.set_json(serde_json::to_string(&changed_usage).unwrap());
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.command.node = "other_node".into();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.command.input = "msg_other_input".into();
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.status = "closed_no_reply".into();
        bad.reply = None;
        bad.reply_recipient = None;
        refused(bad.insert(&pool).await, "23514");
        for at in [report_time(2), "infinity".into()] {
            let mut bad = base.fresh();
            bad.accepted = at;
            refused(bad.insert(&pool).await, "23514");
        }
        let mut bad = base.fresh();
        bad.epoch = 0;
        refused(bad.insert(&pool).await, "23514");
        let mut bad = base.fresh();
        bad.version = 0;
        refused(bad.insert(&pool).await, "23514");
        let missing = command.fresh();
        let mut missing_report = full.clone();
        missing_report.command_id = missing.id.parse().unwrap();
        refused(
            ReportRow::new(&missing, &missing_report)
                .insert(&pool)
                .await,
            "23503",
        );
        let foreign = enroll(
            &reqwest::Client::new(),
            &server.base(),
            json!({"kind":"human","name":"report-foreign"}),
        )
        .await;
        let foreign_tenant = foreign["tenant_id"].as_str().unwrap();
        let foreign_authz = audit_fixture(
            &pool,
            foreign_tenant,
            foreign["principal_id"].as_str().unwrap(),
        )
        .await;
        let mut bad = base.fresh();
        bad.command.authz = foreign_authz;
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.command.tenant = foreign_tenant.into();
        refused(bad.insert(&pool).await, "23503");
        let mut bad = base.fresh();
        bad.reply = Some("msg_missing".into());
        refused(bad.insert(&pool).await, "23503");
        for dimension in ["body", "sender", "recipient", "target", "time"] {
            let mut wrong = ReplyRow::new(&pool, &command, &reply.body, 3).await;
            match dimension {
                "body" => wrong.body = "different".into(),
                "sender" => wrong.sender = reply.recipient.clone(),
                "recipient" => wrong.recipient = command.recipient.clone(),
                "target" => wrong.input = "msg_other_target".into(),
                "time" => wrong.created = report_time(4),
                _ => unreachable!(),
            }
            wrong.insert(&pool).await;
            let mut bad = base.fresh();
            bad.reply = Some(wrong.id);
            bad.reply_recipient = Some(wrong.recipient);
            refused(bad.insert(&pool).await, "23514");
        }
        base.insert(&pool).await.unwrap();
        let stored: (String, Vec<u8>, i64) = sqlx::query_as(
            "SELECT report_json,report_fingerprint,accepted_lease_epoch FROM mailbox_report_receipts WHERE event_id=$1",
        ).bind(&base.event).fetch_one(&pool).await.unwrap();
        assert_eq!(stored, (base.json.clone(), base.fingerprint.clone(), 2));
        assert_eq!(
            MailboxReport::from_json_slice(stored.0.as_bytes()).unwrap(),
            full
        );
        // Ordinary reply can precede receipt acceptance; exact original reply
        // identity remains fixed. No equality-of-separate-clock requirement.
        insert_answer(&pool, &base, &reply, &report_time(4))
            .await
            .unwrap();
        refused(base.insert(&pool).await, "23505");
        refused(base.fresh().insert(&pool).await, "23505");
        for table in ["mailbox_report_receipts", "mailbox_answers"] {
            refused(
                sqlx::query(&format!(
                    "UPDATE {table} SET authz_ref=authz_ref WHERE tenant_id=$1"
                ))
                .bind(&command.tenant)
                .execute(&pool)
                .await,
                "23514",
            );
        }
        let second = command.fresh();
        second.insert(&pool).await.unwrap();
        let mut other = full.clone();
        other.command_id = second.id.parse().unwrap();
        other.attempt_id = ProviderAttemptId::new();
        terminal_report_accounting(&pool, &second, &other, "answered", 4).await;
        let other_reply = ReplyRow::new(&pool, &second, &reply.body, 4).await;
        other_reply.insert(&pool).await;
        let mut second_receipt = ReportRow::new(&second, &other);
        second_receipt.status = "answered".into();
        second_receipt.reply = Some(other_reply.id.clone());
        second_receipt.reply_recipient = Some(other_reply.recipient.clone());
        refused_constraint(
            second_receipt.insert(&pool).await,
            "mailbox_one_answer_per_input",
        );

        let no_reply = command.fresh();
        no_reply.insert(&pool).await.unwrap();
        let failure: MailboxReport = serde_json::from_value(json!({
            "command_id":no_reply.id,"attempt_id":ProviderAttemptId::new(),
            "outcome":{"status":"known_failure","reason":"execution_failed"}
        }))
        .unwrap();
        terminal_report_accounting(&pool, &no_reply, &failure, "closed_no_reply", 3).await;
        let mut failure_receipt = ReportRow::new(&no_reply, &failure);
        failure_receipt.status = "closed_no_reply".into();
        failure_receipt.accepted = "2000-01-01T00:01:01Z".into();
        failure_receipt.insert(&pool).await.unwrap(); // late history, no reply

        let unknown = command.fresh();
        unknown.insert(&pool).await.unwrap();
        let late_answer: MailboxReport = serde_json::from_value(json!({
            "command_id":unknown.id,"attempt_id":ProviderAttemptId::new(),
            "outcome":{"status":"answer","body":"late é🦀"},"usage":{"calls":0}
        }))
        .unwrap();
        terminal_report_accounting(&pool, &unknown, &late_answer, "outcome_unknown", 3).await;
        let unknown_receipt = ReportRow::new(&unknown, &late_answer);
        let original_payload = serde_json::to_value(&late_answer).unwrap();
        for (field, value) in [
            ("reservation_id", Value::Null),
            ("usage", json!({"calls":true})),
            ("usage", json!({"extra":null})),
            (
                "outcome",
                json!({"status":"outcome_unknown","reason":"invented"}),
            ),
            ("outcome", json!({"status":"answer","body":""})),
            (
                "outcome",
                json!({"status":"answer","body":"a".repeat(65537)}),
            ),
        ] {
            let mut payload = original_payload.clone();
            payload[field] = value;
            let mut bad = unknown_receipt.fresh();
            bad.set_json(serde_json::to_string(&payload).unwrap());
            assert!(bad.json.len() < MAX_MAILBOX_REPORT_JSON_BYTES);
            refused(bad.insert(&pool).await, "23514");
        }
        unknown_receipt.insert(&pool).await.unwrap();
        let late_reply = ReplyRow::new(&pool, &unknown, "late é🦀", 5).await;
        late_reply.insert(&pool).await;
        refused_constraint(
            insert_answer(&pool, &unknown_receipt, &late_reply, &report_time(5)).await,
            "mailbox_answers_pkey",
        );
        assert_eq!(
            effective_accounting(&pool, &unknown).await,
            (
                true,
                true,
                Some("outcome_unknown".into()),
                command.held.clone()
            )
        );

        // A different logical input can retain unknown history and later answer
        // history without changing the original unknown accounting or its hold.
        // This SQL insertion is not an adjudication authority/service test.
        let mut separate = command.fresh();
        separate.input = format!("msg_{}", uuid::Uuid::now_v7().simple());
        sqlx::query(
            "INSERT INTO role_messages (message_id,tenant_id,sender_id,recipient_role,kind,body,
              idempotency_key,created_at,expires_at,acknowledged_at)
             SELECT $1,tenant_id,sender_id,recipient_role,kind,body,$1,created_at,expires_at,
                    '2000-01-01T00:00:05Z' FROM role_messages WHERE message_id=$2",
        )
        .bind(&separate.input)
        .bind(&command.input)
        .execute(&pool)
        .await
        .unwrap();
        RootRow {
            tenant: separate.tenant.clone(),
            message: separate.input.clone(),
            founder: separate.recipient.clone(),
            version: 1,
            issued: report_time(0),
            expires: separate.expires.clone(),
            authz: separate.authz.clone(),
            created: report_time(0),
        }
        .insert(&pool)
        .await
        .unwrap();
        let lineage = LineageRow {
            tenant: separate.tenant.clone(),
            message: separate.input.clone(),
            recipient: separate.recipient.clone(),
            root: separate.input.clone(),
            depth: Some(0),
            created: report_time(0),
        };
        lineage.insert(&pool).await.unwrap();
        lineage
            .admit(&pool, &separate.authz, &report_time(0))
            .await
            .unwrap();
        separate.insert(&pool).await.unwrap();
        let mut separate_report = late_answer.clone();
        separate_report.command_id = separate.id.parse().unwrap();
        separate_report.attempt_id = ProviderAttemptId::new();
        terminal_report_accounting(&pool, &separate, &separate_report, "outcome_unknown", 3).await;
        let separate_receipt = ReportRow::new(&separate, &separate_report);
        separate_receipt.insert(&pool).await.unwrap();
        let separate_reply = ReplyRow::new(&pool, &separate, "late é🦀", 5).await;
        separate_reply.insert(&pool).await;
        refused(
            insert_answer(&pool, &separate_receipt, &separate_reply, &report_time(3)).await,
            "23514",
        );
        insert_answer(&pool, &separate_receipt, &separate_reply, &report_time(5))
            .await
            .unwrap();
        assert_eq!(
            effective_accounting(&pool, &separate).await,
            (
                true,
                true,
                Some("outcome_unknown".into()),
                command.held.clone()
            )
        );
        let mut connection = pool.acquire().await.unwrap();
        let order = reasonbraid_server::tenant_import::order(&mut connection)
            .await
            .unwrap();
        let at = |name| order.iter().position(|v| v == name).unwrap();
        for parent in [
            "authorization_records",
            "role_messages",
            "mailbox_handlings",
            "mailbox_command_accounting",
        ] {
            assert!(at(parent) < at("mailbox_report_receipts"));
        }
        assert!(at("mailbox_report_receipts") < at("mailbox_answers"));
        let carried =
            reasonbraid_server::tenant_export::read_carried(&mut connection, &command.tenant)
                .await
                .unwrap();
        assert_eq!(carried["mailbox_report_receipts"].len(), 4);
        assert_eq!(carried["mailbox_answers"].len(), 2);
        assert!(carried["mailbox_report_receipts"]
            .iter()
            .any(|r| r["event_id"] == base.event && r["report_json"] == base.json));
        assert!(carried["mailbox_report_receipts"]
            .iter()
            .any(|r| r["event_id"] == separate_receipt.event
                && r["completion_status"] == "outcome_unknown"
                && r["reply_message_id"].is_null()));
        assert!(carried["mailbox_answers"]
            .iter()
            .any(|r| r["report_event_id"] == separate_receipt.event
                && r["reply_message_id"] == separate_reply.id));
        drop(connection);
        pg_cleanup::delete_tables(
            &pool,
            &[
                "mailbox_corrections",
                "mailbox_answers",
                "mailbox_report_receipts",
            ],
        )
        .await
        .unwrap();
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_report_receipts WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_answers WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            5
        );
        assert_eq!(
            count(
                &pool,
                "SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1",
                &command.tenant
            )
            .await,
            5
        );
    }
}
