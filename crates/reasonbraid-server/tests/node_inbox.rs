//! Integration tests for durable inbox hardening (`PHASE-1.2.3`; backlog 14's
//! remainder): a quarantine status (with reason) that the replay/poll paths skip,
//! and a retention window cleaned by an explicit, MEASURED operator action.
//!
//! The operator surface is the control API (`tenant_admin`-audited, like token
//! issuance); the node surface only behaves differently (the quarantined row
//! never re-delivers). Filtered delivery by eligibility stays with Phase 3's
//! directory. Like the other PostgreSQL suites, these skip without
//! `DATABASE_URL`.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

#[path = "support/prune_window.rs"]
mod prune_window;

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use chrono::Utc;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_server::{
    api_router, ca::ensure_server_ca, node_router, NodeChannelState, CHANNEL_VERSION,
    PRINCIPAL_HEADER,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;

/// The dev secret the seeded nodes share: the `node_keys` row a version-5
/// enrolment leaves, read by nothing (mirrors `node_channel.rs`).
const DEV_SECRET: &str = "dev-secret";

static INBOX_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    INBOX_LOCK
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
    // This suite exclusively owns these tables for its duration (FK order).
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
    // ⚠️ A leaked deliberate fault fails every later test in this suite for a
    // reason unrelated to them; healing it here makes a leak cost one test.
    sqlx::query(
        "ALTER TABLE administrative_effects \
         DROP CONSTRAINT IF EXISTS signoff_repair_3_3_4_10_3_evidence_fault",
    )
    .execute(&pool)
    .await
    .expect("clear any leaked evidence fault");
    // The seed tenant the `seed_node` host rows reference.
    sqlx::query(
        "INSERT INTO tenants (tenant_id, name) \
         VALUES ('ten_00000000-0000-7000-8000-000000000000', 'inbox-seed') \
         ON CONFLICT (tenant_id) DO NOTHING",
    )
    .execute(&pool)
    .await
    .expect("seed tenant");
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

/// Bootstrap a human admin and return (tenant, principal id).
async fn bootstrap_admin(client: &reqwest::Client, base: &str) -> (String, String) {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({ "kind": "human", "name": "alice" }))
        .send()
        .await
        .expect("enroll human");
    assert_eq!(response.status().as_u16(), 200);
    let body: Value = response.json().await.expect("enroll json");
    (
        body["tenant_id"].as_str().unwrap().to_string(),
        body["principal_id"].as_str().unwrap().to_string(),
    )
}

/// Seed an enrolled node (host → node → key → certificate) so the authenticated
/// handshake can read this node.s inbox; the enrollment endpoint.s own semantics
/// are proven by `node_enrollment.rs`. Returns the certificate + key hex.
/// ⚠️ The tenant is a PARAMETER since `SIGNOFF-REPAIR.3.3.4.10.3`, and that is
/// the correction, not a tidy-up. These fixtures used to seed the node into a
/// fixed seed tenant and then administer it as an administrator of a DIFFERENT,
/// freshly bootstrapped tenant — and the routes accepted it, because none of the
/// three inbox verbs used the `tenant_id` column the table has carried since
/// migration 0003. A probe measured quarantine and replay answering 200 on a
/// foreign row and prune reporting `{"deleted":2,"before":2,"after":0}` while
/// destroying another tenant's inbox. The verbs are now tenant-bound, so a
/// fixture that wants to administer a node must own it.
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
    let (cert_der, key_der) = (leaf.cert_der, leaf.key_der);
    let fingerprint = reasonbraid_server::ca::cert_fingerprint(&cert_der);
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
         VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes')",
    )
    .bind(&fingerprint)
    .bind(node_id)
    .bind(&cert_der)
    .bind(&key_der)
    .execute(pool)
    .await
    .expect("seed certificate");
    (
        reasonbraid_server::ca::to_hex(&cert_der),
        reasonbraid_server::ca::to_hex(&key_der),
    )
}

async fn enqueue_in(
    state: &NodeChannelState,
    node_id: &str,
    command_id: &str,
    tenant: &str,
) -> i64 {
    state
        .enqueue(
            node_id,
            command_id,
            tenant,
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": command_id }),
        )
        .await
        .expect("enqueue command")
}

/// The authenticated handshake (raw wire; the proof is computed with the node
/// crate's public canonicalization). Returns the response body.
async fn handshake(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    cert_hex: &str,
    key_hex: &str,
) -> Value {
    let key_der = from_hex(key_hex).expect("key hex");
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
            "cert_der": cert_hex,
            "proof_signature": proof,
            "nonce": nonce,
        }))
        .send()
        .await
        .expect("handshake request");
    assert_eq!(response.status().as_u16(), 200, "handshake succeeds");
    response.json().await.expect("handshake json")
}

/// THE `.1.2.3` quarantine acceptance: a quarantined command is NEVER
/// re-delivered — the handshake replay and the poll tail both skip it, the
/// reason rides the row, and the inspection surface shows the facts.
#[tokio::test]
async fn quarantine_skips_replay_and_poll_and_is_inspectable() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000201";
    // The administrator is bootstrapped FIRST so the node and its inbox rows can
    // be seeded into the tenant that administers them. Before
    // `SIGNOFF-REPAIR.3.3.4.10.3` the order did not matter, because the verbs
    // ignored the tenant entirely.
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let (cert_hex, key_hex) = seed_node_in(&pool, node_id, &tenant).await;
    for i in 1..=3 {
        enqueue_in(&state, node_id, &format!("cmd_quar_{i}"), &tenant).await;
    }

    // The operator quarantines the middle command WITH a reason.
    let response = client
        .post(format!("{base}/v1/nodes/quarantine"))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_quar_2",
            "reason": "poison payload from the adapter",
        }))
        .send()
        .await
        .expect("quarantine request");
    assert_eq!(response.status().as_u16(), 200);
    let quarantined: Value = response.json().await.unwrap();
    assert_eq!(quarantined["command_id"], json!("cmd_quar_2"));
    assert!(quarantined["quarantined_at"].is_string());

    // Replay: the quarantined command is skipped, whatever the reported cursor.
    let hs = handshake(&client, &base, node_id, &cert_hex, &key_hex).await;
    assert_eq!(hs["current_cursor"], json!(3));
    let replay_ids: Vec<&str> = hs["replay"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["command_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        replay_ids,
        vec!["cmd_quar_1", "cmd_quar_3"],
        "the quarantined command is never re-delivered"
    );

    // Poll: same filter on the live tail.
    let fencing_token = hs["fencing_token"].as_str().unwrap();
    let lease_epoch = hs["lease_epoch"].as_i64().unwrap();
    let poll = client
        .post(format!("{base}/v1/nodes/poll"))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "after_cursor": 0,
            "fencing_token": fencing_token,
            "lease_epoch": lease_epoch,
        }))
        .send()
        .await
        .expect("poll request");
    assert_eq!(poll.status().as_u16(), 200);
    let poll_body: Value = poll.json().await.unwrap();
    let poll_ids: Vec<&str> = poll_body["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["command_id"].as_str().unwrap())
        .collect();
    assert_eq!(poll_ids, vec!["cmd_quar_1", "cmd_quar_3"]);
    ack_cursor(&client, &base, node_id, 3, fencing_token, lease_epoch).await;

    // The inspection surface shows the delivery + quarantine facts.
    let inspection = client
        .get(format!("{base}/v1/nodes/inbox"))
        .header(PRINCIPAL_HEADER, &alice)
        .query(&[("tenant_id", tenant.as_str()), ("node_id", node_id)])
        .send()
        .await
        .expect("inspection request");
    assert_eq!(inspection.status().as_u16(), 200);
    let inbox: Value = inspection.json().await.unwrap();
    assert_eq!(inbox["rows"].as_array().unwrap().len(), 3);
    let quarantined_row = inbox["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["command_id"] == "cmd_quar_2")
        .expect("the quarantined row is listed");
    assert!(quarantined_row["acknowledged_at"].is_null());
    assert_eq!(
        quarantined_row["quarantine_reason"],
        json!("poison payload from the adapter"),
        "the reason rides the row"
    );
    assert!(
        inbox["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["command_id"] != "cmd_quar_2")
            .all(|r| r["quarantined_at"].is_null()),
        "only the quarantined row carries a quarantine"
    );
    for (command_id, field, sql) in [
        (
            "cmd_quar_1",
            "acknowledged_at",
            "SELECT acknowledged_at FROM node_inbox WHERE node_id = $1 AND command_id = $2",
        ),
        (
            "cmd_quar_2",
            "quarantined_at",
            "SELECT quarantined_at FROM node_inbox WHERE node_id = $1 AND command_id = $2",
        ),
    ] {
        let row = inbox["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["command_id"] == command_id)
            .expect("the inspected command");
        let stored: time::OffsetDateTime = sqlx::query_scalar(sql)
            .bind(node_id)
            .bind(command_id)
            .fetch_one(&pool)
            .await
            .expect("the stored inspection date");
        let wire = row[field].as_str().expect("the reported inspection date");
        assert!(wire.ends_with('Z'), "{wire}");
        let checked: UtcTimestamp = wire.parse().unwrap();
        assert_eq!(checked.unix_nanoseconds(), stored.unix_timestamp_nanos());
    }

    let principal = reasonbraid_core::GrantSubject::Human(alice.parse().unwrap());
    let mcp = reasonbraid_server::mcp_read_internal::inbox(&pool, &principal, &tenant, node_id)
        .await
        .expect("MCP inbox inspection");
    assert_eq!(mcp, inbox, "both readers expose the same stored dates");
}

/// The operator-action refusals are typed: `tenant_admin` only (a role is 403),
/// an unknown command is a 400, a re-quarantine is a 409, an empty reason is a
/// 400, and a negative prune window is a 400. Every refusal leaves the inbox
/// untouched.
#[tokio::test]
async fn quarantine_and_prune_refusals_are_typed() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000202";
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let _ = seed_node_in(&pool, node_id, &tenant).await;
    enqueue_in(&state, node_id, "cmd_typed", &tenant).await;

    // A role (default thread_contribute grant) is NOT tenant_admin.
    let role = client
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({ "kind": "role", "name": "reviewer", "tenant_id": tenant }))
        .send()
        .await
        .expect("enroll role");
    let role_body: Value = role.json().await.unwrap();
    let role_id = role_body["principal_id"].as_str().unwrap().to_string();

    let quarantine = |principal: String, body: Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            client
                .post(format!("{base}/v1/nodes/quarantine"))
                .header(PRINCIPAL_HEADER, principal)
                .json(&body)
                .send()
                .await
                .unwrap()
        }
    };

    // Role denied (403, audited).
    let denied = quarantine(
        role_id.clone(),
        json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_typed",
            "reason": "because",
        }),
    )
    .await;
    assert_eq!(denied.status().as_u16(), 403);
    let body: Value = denied.json().await.unwrap();
    assert_eq!(body["code"], json!("unauthorized"));

    // Unknown command (400, no row touched).
    let unknown = quarantine(
        alice.clone(),
        json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_no_such",
            "reason": "because",
        }),
    )
    .await;
    assert_eq!(unknown.status().as_u16(), 400);
    let body: Value = unknown.json().await.unwrap();
    assert_eq!(body["code"], json!("invalid_command"));

    // Empty reason (400).
    let empty = quarantine(
        alice.clone(),
        json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_typed",
            "reason": "   ",
        }),
    )
    .await;
    assert_eq!(empty.status().as_u16(), 400);

    // The real quarantine succeeds, and a re-quarantine is a typed 409.
    let ok = quarantine(
        alice.clone(),
        json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_typed",
            "reason": "bad content",
        }),
    )
    .await;
    assert_eq!(ok.status().as_u16(), 200);
    let again = quarantine(
        alice.clone(),
        json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_typed",
            "reason": "another reason",
        }),
    )
    .await;
    assert_eq!(again.status().as_u16(), 409);
    let body: Value = again.json().await.unwrap();
    assert_eq!(body["code"], json!("invalid_transition"));

    // Prune: role denied; negative window refused.
    let prune = |principal: String, body: Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            client
                .post(format!("{base}/v1/nodes/inbox/prune"))
                .header(PRINCIPAL_HEADER, principal)
                .json(&body)
                .send()
                .await
                .unwrap()
        }
    };
    let denied_prune = prune(
        role_id.clone(),
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": 0 }),
    )
    .await;
    assert_eq!(denied_prune.status().as_u16(), 403);
    let negative = prune(
        alice.clone(),
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": -1 }),
    )
    .await;
    assert_eq!(negative.status().as_u16(), 400);

    // Nothing was deleted by any refusal.
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM node_inbox WHERE node_id = $1")
        .bind(node_id)
        .fetch_one(&pool)
        .await
        .expect("count rows");
    assert_eq!(count, 1, "every refusal left the inbox untouched");
}

/// THE `.1.2.3` retention acceptance: pruning deletes ONLY delivered rows older
/// than the window, and the response is a measured before/after — an explicit
/// operator action, never a background sweep.
#[tokio::test]
async fn prune_deletes_only_delivered_rows_older_than_the_window() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000203";
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let _ = seed_node_in(&pool, node_id, &tenant).await;
    for i in 1..=5 {
        enqueue_in(&state, node_id, &format!("cmd_prune_{i}"), &tenant).await;
    }
    let observed =
        UtcTimestamp::from_unix_parts(UtcTimestamp::now().unix_seconds(), 123_456_789).unwrap();
    assert_eq!(
        state.acknowledge(node_id, 3, observed).await.unwrap(),
        0,
        "unoffered rows have no transport receipt"
    );
    assert_eq!(state.replay(node_id, 0).await.unwrap().len(), 5);
    assert_eq!(state.acknowledge(node_id, 3, observed).await.unwrap(), 3);
    let later = UtcTimestamp::from_unix_parts(observed.unix_seconds() + 1, 0).unwrap();
    assert_eq!(state.acknowledge(node_id, 3, later).await.unwrap(), 0);
    let (fresh_receipt, delivery_state) = row_facts(&pool, "cmd_prune_3").await;
    let fresh_receipt = fresh_receipt.expect("the first acknowledgement remains on the row");
    assert_eq!(fresh_receipt.unix_timestamp(), observed.unix_seconds());
    assert_eq!(fresh_receipt.nanosecond(), 123_456_000);
    assert_eq!(delivery_state, "transport_received");
    // Fast-forward rows 1 and 2 ten days; row 3's acknowledgement is fresh.
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = now() - interval '10 days' \
         WHERE node_id = $1 AND cursor <= 2",
    )
    .bind(node_id)
    .execute(&pool)
    .await
    .expect("backdate the old acknowledgements");

    let prune = client
        .post(format!("{base}/v1/nodes/inbox/prune"))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "min_age_seconds": 7 * 24 * 3600,
        }))
        .send()
        .await
        .expect("prune request");
    assert_eq!(prune.status().as_u16(), 200);
    let measured: Value = prune.json().await.unwrap();
    assert_eq!(measured["before"], json!(5));
    assert_eq!(measured["deleted"], json!(2));
    assert_eq!(measured["after"], json!(3));
    assert!(measured["cutoff_at"].is_string());

    // Only the two old DELIVERED rows are gone; the fresh delivery and the two
    // undelivered rows survive.
    let survivors: Vec<String> =
        sqlx::query_scalar("SELECT command_id FROM node_inbox WHERE node_id = $1 ORDER BY cursor")
            .bind(node_id)
            .fetch_all(&pool)
            .await
            .expect("survivors");
    assert_eq!(survivors, vec!["cmd_prune_3", "cmd_prune_4", "cmd_prune_5"]);

    // A second prune (nothing new is old enough) measures a no-op.
    let again = client
        .post(format!("{base}/v1/nodes/inbox/prune"))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "min_age_seconds": 7 * 24 * 3600,
        }))
        .send()
        .await
        .expect("second prune");
    let measured: Value = again.json().await.unwrap();
    assert_eq!(measured["before"], json!(3));
    assert_eq!(measured["deleted"], json!(0));
    assert_eq!(measured["after"], json!(3));
}

/// Lowercase-hex decode (the wire ships DER as hex).
fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd-length hex".to_string());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

// ── Inbox administration as one guarded transaction (`SIGNOFF-REPAIR.3.3.4.10.3`) ──
//
// The THIRD and last of this parent's children. The repair these controls cover
// is a cross-tenant one: `node_inbox` has carried a `tenant_id` column since
// migration 0003 and none of the three verbs used it. Measured on the superseded
// routes, with an administrator of tenant A acting on tenant B's node:
//
//   quarantine a foreign row -> 200
//   replay a foreign row     -> 200
//   prune a foreign inbox    -> 200  {"deleted":2,"before":2,"after":0}
//
// The prune DESTROYED both of the other tenant's rows. The three fixtures above
// depended on that defect — they seeded into one tenant and administered from
// another — and are corrected rather than deleted.
//
// ⚠️ The guard mode does not change here (shared before, shared after), so no
// lock-holding fixture can discriminate this repair. What discriminates is the
// TENANT BINDING and atomicity, which is what these controls assert.

use reasonbraid_core::{
    AdministrativeOperation, AdministrativeOutcome, AdministrativeRefusal, AdministrativeTargetId,
    TenantId,
};
use reasonbraid_server::load_tenant_administrative_effect;

/// Any of the three inbox POSTs, returning status, the receipt and the body.
async fn inbox_post(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    body: Value,
) -> (u16, Option<String>, Value) {
    let response = client
        .post(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .json(&body)
        .send()
        .await
        .expect("inbox request");
    let status = response.status().as_u16();
    let receipt = response
        .headers()
        .get("x-reasonbraid-authorization")
        .map(|v| v.to_str().expect("an ASCII receipt").to_owned());
    let text = response.text().await.unwrap_or_default();
    let body = serde_json::from_str(&text).unwrap_or(Value::Null);
    (status, receipt, body)
}

async fn inbox_effect(
    pool: &PgPool,
    tenant: &str,
    receipt: Option<String>,
) -> Option<reasonbraid_core::AdministrativeEffectRecord> {
    let tenant: TenantId = tenant.parse().expect("a tenant id");
    load_tenant_administrative_effect(
        pool,
        tenant,
        receipt
            .expect("every admitted answer carries its receipt")
            .parse()
            .expect("the receipt is a record id"),
    )
    .await
    .expect("read the effect back")
}

async fn inbox_rows(pool: &PgPool, node_id: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM node_inbox WHERE node_id = $1")
        .bind(node_id)
        .fetch_one(pool)
        .await
        .expect("count inbox rows")
}

async fn quarantined_at(pool: &PgPool, command_id: &str) -> Option<OffsetDateTime> {
    sqlx::query_scalar("SELECT quarantined_at FROM node_inbox WHERE command_id = $1")
        .bind(command_id)
        .fetch_one(pool)
        .await
        .expect("read the quarantine state")
}

/// ⛔ THE control this child exists for. An administrator of one tenant must not
/// be able to move or destroy another tenant's inbox — and before this repair it
/// could do both, with a 200 each time.
///
/// ⚠️ This comment used to say "read, move or destroy … all three", and it
/// asserted two of the three. The READ was never covered here, and it stayed
/// broken for that reason; it is now
/// `a_foreign_administrator_cannot_read_another_tenants_inbox`
/// (`SIGNOFF-REPAIR.3.5.3`). A control's prose is not its coverage.
#[tokio::test]
async fn a_foreign_administrator_cannot_quarantine_replay_or_prune_another_tenants_inbox() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    // The victim: its own administrator, its own node, its own inbox rows.
    let (victim_tenant, _victim_admin) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000211";
    let _ = seed_node_in(&pool, node_id, &victim_tenant).await;
    for i in 1..=2 {
        enqueue_in(&state, node_id, &format!("cmd_victim_{i}"), &victim_tenant).await;
    }
    // Both rows delivered long ago, so an unbound prune would delete them.
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = now() - interval '10 days' WHERE node_id = $1",
    )
    .bind(node_id)
    .execute(&pool)
    .await
    .expect("age the rows");
    let before = inbox_rows(&pool, node_id).await;
    assert_eq!(before, 2);

    // The outsider: a legitimate administrator of a DIFFERENT tenant.
    let (outsider_tenant, outsider) = bootstrap_admin(&client, &base).await;
    assert_ne!(outsider_tenant, victim_tenant);

    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &outsider,
        json!({ "tenant_id": outsider_tenant, "node_id": node_id,
                "command_id": "cmd_victim_1", "reason": "probing" }),
    )
    .await;
    assert_eq!(status, 400, "a foreign quarantine is refused: {body}");
    assert_eq!(
        quarantined_at(&pool, "cmd_victim_1").await,
        None,
        "the foreign row is not quarantined"
    );
    let effect = inbox_effect(&pool, &outsider_tenant, receipt)
        .await
        .expect("the refusal is recorded in the CALLER's tenant");
    let AdministrativeOutcome::Refused { code, .. } = &effect.outcome else {
        panic!("expected a recorded refusal, got {:?}", effect.outcome)
    };
    assert_eq!(*code, AdministrativeRefusal::InvalidCommand);

    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/replay",
        &outsider,
        json!({ "tenant_id": outsider_tenant, "node_id": node_id,
                "command_id": "cmd_victim_1" }),
    )
    .await;
    assert_eq!(status, 404, "a foreign replay is refused: {body}");
    let effect = inbox_effect(&pool, &outsider_tenant, receipt)
        .await
        .expect("recorded");
    let AdministrativeOutcome::Refused { code, .. } = &effect.outcome else {
        panic!("expected a recorded refusal, got {:?}", effect.outcome)
    };
    assert_eq!(*code, AdministrativeRefusal::NotFound);

    // ⛔ The destructive one. It answers 200 because zeros are an honest answer
    // for an inbox the caller has none of — and it must delete NOTHING.
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/inbox/prune",
        &outsider,
        json!({ "tenant_id": outsider_tenant, "node_id": node_id, "min_age_seconds": 0 }),
    )
    .await;
    assert_eq!(
        status, 200,
        "a foreign prune reports its own empty inbox: {body}"
    );
    assert_eq!(
        body["deleted"],
        json!(0),
        "a foreign prune deletes nothing — it used to report deleting the victim's rows"
    );
    assert_eq!(
        body["before"],
        json!(0),
        "the counts describe the caller's own inbox, not the node's other tenant"
    );
    assert_eq!(
        inbox_rows(&pool, node_id).await,
        before,
        "the victim's rows survive"
    );
    let effect = inbox_effect(&pool, &outsider_tenant, receipt)
        .await
        .expect("recorded");
    assert!(
        !effect.outcome.changed_protected_state(),
        "a prune that deleted nothing records no protected change"
    );

    // Nothing at all was recorded in the victim's tenant.
    let victim_admissions: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM authorization_records WHERE tenant_id = $1")
            .bind(&victim_tenant)
            .fetch_one(&pool)
            .await
            .expect("count victim admissions");
    assert_eq!(
        victim_admissions, 0,
        "a foreign attempt leaves no trace in the victim's tenant"
    );
}

#[tokio::test]
async fn the_three_inbox_verbs_record_what_they_did() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000212";
    let _ = seed_node_in(&pool, node_id, &tenant).await;
    for i in 1..=2 {
        enqueue_in(&state, node_id, &format!("cmd_rec_{i}"), &tenant).await;
    }
    let target = AdministrativeTargetId::new(node_id).unwrap();

    // Quarantine: `applied`, with the reason persisted alongside the row's copy.
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id,
                "command_id": "cmd_rec_1", "reason": "poison payload" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let admission = reasonbraid_server::load_authorization_record(
        &pool,
        receipt.as_deref().expect("the first quarantine receipt"),
    )
    .await
    .expect("read the quarantine admission")
    .expect("the quarantine admission commits");
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    assert_eq!(
        effect.operation,
        AdministrativeOperation::NodeCommandQuarantine {
            node_id: target.clone(),
            command_id: AdministrativeTargetId::new("cmd_rec_1").unwrap(),
        }
    );
    assert!(effect.outcome.changed_protected_state());
    assert_eq!(
        effect.submitted_reason.as_ref().map(|r| r.as_str()),
        Some("poison payload")
    );
    let stored_at = quarantined_at(&pool, "cmd_rec_1")
        .await
        .expect("the quarantine date");
    assert_eq!(effect.effected_at, admission.decided_at);
    assert_eq!(
        effect.effected_at.unix_nanoseconds(),
        stored_at.unix_timestamp_nanos()
    );
    assert_eq!(
        body["quarantined_at"].as_str().unwrap(),
        effect.effected_at.to_rfc3339(),
        "the response and the record share the transaction's own instant"
    );

    // A repeat is already satisfied: the same 409, recorded `no_op`.
    let (status, receipt, repeat) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id,
                "command_id": "cmd_rec_1", "reason": "again" }),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(repeat["code"], "invalid_transition");
    let original_date =
        UtcTimestamp::from_unix_parts(stored_at.unix_timestamp(), stored_at.nanosecond())
            .expect("stored quarantine date is in range")
            .to_rfc3339()
            .replace('T', " ")
            .replace("+00:00", " UTC");
    assert_eq!(
        repeat["message"],
        format!("the command is already quarantined ({original_date})")
    );
    let admission = reasonbraid_server::load_authorization_record(
        &pool,
        receipt.as_deref().expect("the repeated quarantine receipt"),
    )
    .await
    .expect("read the repeat admission")
    .expect("the repeat admission commits");
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    assert!(matches!(effect.outcome, AdministrativeOutcome::NoOp { .. }));
    assert_eq!(effect.effected_at, admission.decided_at);
    assert_eq!(quarantined_at(&pool, "cmd_rec_1").await, Some(stored_at));

    sqlx::query(
        "UPDATE node_inbox SET quarantined_at = '270000-01-01 00:00:00+00'::timestamptz \
         WHERE tenant_id = $1 AND node_id = $2 AND command_id = 'cmd_rec_1'",
    )
    .bind(&tenant)
    .bind(node_id)
    .execute(&pool)
    .await
    .expect("make only the original quarantine date unreadable");
    let admission_count = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM authorization_records WHERE tenant_id = $1",
        )
        .bind(&tenant)
        .fetch_one(&pool)
        .await
        .expect("count the tenant's admissions")
    };
    let before = admission_count().await;
    let (status, receipt, unreadable) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id,
                "command_id": "cmd_rec_1", "reason": "check the stored date" }),
    )
    .await;
    assert_eq!(status, 500, "{unreadable}");
    assert_eq!(unreadable["code"], "dependency_unavailable");
    assert!(receipt.is_none(), "the storage error carries no receipt");
    assert_eq!(admission_count().await, before, "the admission rolls back");

    let (status, receipt, unreadable) = inbox_post(
        &client,
        &base,
        "/v1/nodes/replay",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "command_id": "cmd_rec_1" }),
    )
    .await;
    sqlx::query(
        "UPDATE node_inbox SET quarantined_at = $3 \
         WHERE tenant_id = $1 AND node_id = $2 AND command_id = 'cmd_rec_1'",
    )
    .bind(&tenant)
    .bind(node_id)
    .bind(stored_at)
    .execute(&pool)
    .await
    .expect("restore the original quarantine date");
    assert_eq!(status, 500, "{unreadable}");
    assert_eq!(unreadable["code"], "dependency_unavailable");
    assert!(receipt.is_none(), "the storage error carries no receipt");
    assert_eq!(admission_count().await, before, "the admission rolls back");

    // Replay: `applied`, and the quarantine is reversed.
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/replay",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "command_id": "cmd_rec_1" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(quarantined_at(&pool, "cmd_rec_1").await, None);
    let admission = reasonbraid_server::load_authorization_record(
        &pool,
        receipt.as_deref().expect("the replay receipt"),
    )
    .await
    .unwrap()
    .expect("the replay admission");
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    assert_eq!(
        effect.operation,
        AdministrativeOperation::NodeCommandReplay {
            node_id: target.clone(),
            command_id: AdministrativeTargetId::new("cmd_rec_1").unwrap(),
        }
    );
    assert!(effect.outcome.changed_protected_state());
    assert_eq!(
        effect.submitted_reason, None,
        "replay takes no caller reason, so none is invented"
    );
    let decided_at: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT decided_at FROM node_inbox \
         WHERE tenant_id = $1 AND node_id = $2 AND command_id = 'cmd_rec_1'",
    )
    .bind(&tenant)
    .bind(node_id)
    .fetch_one(&pool)
    .await
    .expect("the replayed command");
    assert_eq!(effect.effected_at, admission.decided_at);
    assert_eq!(
        decided_at.unix_timestamp_nanos(),
        effect.effected_at.unix_nanoseconds()
    );
    assert_eq!(body["replayed_at"], effect.effected_at.to_rfc3339());

    // Replaying a live command is refused, and recorded as such.
    let (status, receipt, _) = inbox_post(
        &client,
        &base,
        "/v1/nodes/replay",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "command_id": "cmd_rec_2" }),
    )
    .await;
    assert_eq!(status, 409);
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    let AdministrativeOutcome::Refused { code, .. } = &effect.outcome else {
        panic!("expected a recorded refusal, got {:?}", effect.outcome)
    };
    assert_eq!(*code, AdministrativeRefusal::InvalidTransition);

    // Prune with nothing old enough: 200 with its measured counts, `no_op`.
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/inbox/prune",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": 604800 }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["deleted"], json!(0));
    assert_eq!(body["before"], json!(2));
    assert_eq!(body["after"], json!(2));
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    assert_eq!(
        effect.operation,
        AdministrativeOperation::NodeInboxPrune {
            node_id: target.clone()
        }
    );
    assert!(matches!(effect.outcome, AdministrativeOutcome::NoOp { .. }));
    let expected_cutoff = effect
        .effected_at
        .checked_sub_duration(std::time::Duration::from_secs(604800))
        .unwrap();
    assert_eq!(body["cutoff_at"], expected_cutoff.to_rfc3339());

    // Seed old receipts to exercise the applied prune and its counts.
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = now() - interval '10 days' WHERE node_id = $1",
    )
    .bind(node_id)
    .execute(&pool)
    .await
    .expect("age the rows");
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/inbox/prune",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": 0 }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert!(body["deleted"].as_i64().unwrap() >= 1);
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    assert!(effect.outcome.changed_protected_state());
}

#[tokio::test]
async fn the_quarantine_reason_bounds_are_a_wire_contract_and_refuse_before_any_effect() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000213";
    let _ = seed_node_in(&pool, node_id, &tenant).await;
    enqueue_in(&state, node_id, "cmd_reason", &tenant).await;

    // ⚠️ The documented wire change: blankness was already refused; the byte
    // ceiling and the control-character rule are new.
    for (label, reason) in [
        ("blank", "   ".to_owned()),
        ("a control character", "poison\npayload".to_owned()),
        ("one byte over the ceiling", "x".repeat(1025)),
    ] {
        let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM administrative_effects")
            .fetch_one(&pool)
            .await
            .expect("count effects");
        let (status, receipt, body) = inbox_post(
            &client,
            &base,
            "/v1/nodes/quarantine",
            &alice,
            json!({ "tenant_id": tenant, "node_id": node_id,
                    "command_id": "cmd_reason", "reason": reason }),
        )
        .await;
        assert_eq!(status, 400, "{label} is refused: {body}");
        let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM administrative_effects")
            .fetch_one(&pool)
            .await
            .expect("count effects");
        assert_eq!(
            after, before,
            "{label} never became an operation, so it records no effect"
        );
        assert!(inbox_effect(&pool, &tenant, receipt).await.is_none());
        assert_eq!(quarantined_at(&pool, "cmd_reason").await, None);
    }

    // Exactly at the ceiling succeeds.
    let (status, _, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id,
                "command_id": "cmd_reason", "reason": "x".repeat(1024) }),
    )
    .await;
    assert_eq!(status, 200, "a reason at the ceiling is usable: {body}");
}

#[tokio::test]
async fn an_evidence_failure_rolls_a_prune_back_and_the_route_recovers() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000214";
    let _ = seed_node_in(&pool, node_id, &tenant).await;
    for i in 1..=2 {
        enqueue_in(&state, node_id, &format!("cmd_roll_{i}"), &tenant).await;
    }
    // Seed old receipts so the evidence failure exercises a real deletion.
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = now() - interval '10 days' WHERE node_id = $1",
    )
    .bind(node_id)
    .execute(&pool)
    .await
    .expect("age the rows");

    // ⛔ The guard mode did not change in this repair, so no lock fixture can
    // discriminate it. THIS is the discriminating control: a prune is the most
    // destructive of the three, and its deletion must not survive evidence it
    // could not write. NOT VALID applies to new rows only.
    sqlx::query(
        "ALTER TABLE administrative_effects \
         ADD CONSTRAINT signoff_repair_3_3_4_10_3_evidence_fault CHECK (false) NOT VALID",
    )
    .execute(&pool)
    .await
    .expect("install the evidence fault");

    // Observe, REMOVE THE FAULT, then assert.
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/inbox/prune",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": 0 }),
    )
    .await;
    let rows_after_fault = inbox_rows(&pool, node_id).await;

    sqlx::query(
        "ALTER TABLE administrative_effects \
         DROP CONSTRAINT signoff_repair_3_3_4_10_3_evidence_fault",
    )
    .execute(&pool)
    .await
    .expect("remove the evidence fault");

    assert_eq!(
        status, 500,
        "an evidence failure is not reported as success: {body}"
    );
    assert!(
        receipt.is_none(),
        "a transaction that did not commit advertises no receipt"
    );
    assert_eq!(
        rows_after_fault, 2,
        "the deletion did not survive its evidence"
    );

    // Exact recovery.
    let (status, receipt, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/inbox/prune",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": 0 }),
    )
    .await;
    assert_eq!(status, 200, "the route recovers: {body}");
    assert_eq!(body["deleted"], json!(2));
    assert_eq!(inbox_rows(&pool, node_id).await, 0);
    let effect = inbox_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    assert!(effect.outcome.changed_protected_state());
}

/// ⛔ THE FOURTH VERB, and the one the sibling control above does not reach.
///
/// `SIGNOFF-REPAIR.3.5.3`. The record that opened this family named FOUR verbs —
/// replay, quarantine, prune and INSPECT. `.3.3.4.10`'s census scoped itself to
/// the node administrative MUTATIONS and repaired the three, correctly and
/// silently about the read. ⚠️ The control above even says in its own comment
/// that an outsider "could read, move or destroy" the inbox; it asserts the move
/// and the destroy. This is the read.
///
/// The inspection admits on the tenant the CALLER names — which proves only that
/// they administer it — and then selected by `node_id` alone, so it answered with
/// whatever rows that node happens to hold.
#[tokio::test]
async fn a_foreign_administrator_cannot_read_another_tenants_inbox() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    // The victim: its own administrator, its own node, its own two inbox rows.
    let (victim_tenant, victim_admin) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000311";
    let _ = seed_node_in(&pool, node_id, &victim_tenant).await;
    for i in 1..=2 {
        enqueue_in(
            &state,
            node_id,
            &format!("cmd_read_victim_{i}"),
            &victim_tenant,
        )
        .await;
    }
    assert_eq!(inbox_rows(&pool, node_id).await, 2);

    // The outsider: a legitimate administrator of a DIFFERENT tenant, naming its
    // OWN tenant (so admission succeeds) and the victim's node.
    let (outsider_tenant, outsider) = bootstrap_admin(&client, &base).await;
    assert_ne!(outsider_tenant, victim_tenant);

    let (status, seen) = inspect_inbox(&client, &base, &outsider, &outsider_tenant, node_id).await;
    assert_eq!(status, 200, "the inspection is admitted: {seen}");
    // ⛔ The whole property, asserted as an ABSENCE: not "some rows are hidden"
    // but "none of the other tenant's rows are visible", and not one of their
    // command ids either — the ids are as disclosing as the payloads.
    let rows = seen["rows"].as_array().expect("a rows array");
    assert!(
        rows.is_empty(),
        "a foreign administrator sees NO rows of another tenant's inbox: {seen}"
    );
    let text = seen.to_string();
    for i in 1..=2 {
        assert!(
            !text.contains(&format!("cmd_read_victim_{i}")),
            "no command id of the other tenant leaks: {seen}"
        );
    }

    // …and the rightful administrator still sees both, so the repair narrowed the
    // answer rather than emptying it.
    let (status, mine) =
        inspect_inbox(&client, &base, &victim_admin, &victim_tenant, node_id).await;
    assert_eq!(status, 200, "the owner's inspection is admitted: {mine}");
    assert_eq!(
        mine["rows"].as_array().expect("a rows array").len(),
        2,
        "the owning tenant still reads its own inbox in full: {mine}"
    );

    // The rows themselves are untouched: a read is a read.
    assert_eq!(inbox_rows(&pool, node_id).await, 2);
}

/// `GET /v1/nodes/inbox` as an administrator of `tenant`.
async fn inspect_inbox(
    client: &reqwest::Client,
    base: &str,
    principal: &str,
    tenant: &str,
    node_id: &str,
) -> (u16, Value) {
    let response = client
        .get(format!(
            "{base}/v1/nodes/inbox?tenant_id={tenant}&node_id={node_id}"
        ))
        .header(PRINCIPAL_HEADER, principal)
        .send()
        .await
        .expect("inbox inspection");
    let status = response.status().as_u16();
    let text = response.text().await.unwrap_or_default();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// One row's `offered_at` and derived state (`SIGNOFF-REPAIR.11.24.1.1.1`).
///
/// Assertion-only SQL, which this suite permits: the fact under test IS the
/// derivation and the column it derives from, so reading both at their source
/// is the honest measurement.
async fn offer_facts(pool: &PgPool, command_id: &str) -> (Option<OffsetDateTime>, String) {
    sqlx::query_as("SELECT offered_at, delivery_state FROM node_inbox_state WHERE command_id = $1")
        .bind(command_id)
        .fetch_one(pool)
        .await
        .expect("read the row's offer facts")
}

/// A real poll of the live tail, returning the command ids it carried.
async fn poll_ids(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    fencing_token: &str,
    lease_epoch: i64,
) -> Vec<String> {
    let response = client
        .post(format!("{base}/v1/nodes/poll"))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "after_cursor": 0,
            "fencing_token": fencing_token,
            "lease_epoch": lease_epoch,
        }))
        .send()
        .await
        .expect("poll request");
    assert_eq!(response.status().as_u16(), 200, "the poll succeeds");
    let body: Value = response.json().await.expect("poll json");
    body["commands"]
        .as_array()
        .expect("the poll carries a command array")
        .iter()
        .map(|c| c["command_id"].as_str().expect("a command id").to_string())
        .collect()
}

/// One ack of a cursor, as the node channel's public surface takes it.
async fn ack_cursor(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    cursor: i64,
    fencing_token: &str,
    lease_epoch: i64,
) {
    let response = client
        .post(format!("{base}/v1/nodes/ack"))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "ack_cursor": cursor,
            "fencing_token": fencing_token,
            "lease_epoch": lease_epoch,
        }))
        .send()
        .await
        .expect("ack request");
    assert_eq!(response.status().as_u16(), 200, "the ack is accepted");
}

/// `SIGNOFF-REPAIR.11.24.1.1.1.1` — the acknowledgement keys on the RECORDED
/// OFFER, not on what the tail happens to withhold at ack time.
///
/// 🔴 **The superseded predicate was a proxy, and it was wrong in BOTH
/// directions.** `.11.24.1.1.2.1` excluded rows the tail withholds *for a
/// reason about that row* — quarantined, or past their authority — which is an
/// ack-time guess at *was this row carried*. `migrations/0078` records the fact
/// it stood in for.
///
///   * **OVER-recording, the dangerous direction, and unnoticed until now.** A
///     cursor ack is a wire input bounded only by `current_cursor`, so a node
///     can ack past a row this tail never offered it — one enqueued after its
///     last poll. Such a row is neither quarantined nor authority-ended, so the
///     proxy admitted it, and `acknowledged_at` is the retention prune's DELETE
///     predicate: **undelivered work became eligible for deletion on a number
///     the node supplied.** That is `.4.2.4`'s harm model by a second route.
///   * **UNDER-recording, the residual `.11.24.1.1.2.1` named.** A row offered
///     and THEN quarantined was excluded although the node demonstrably held
///     it, so the receipt was suppressed and the row re-delivered.
///
/// Both arms run here, and the second one also pins the interaction the
/// narrowing creates: a row that earns a true receipt after its authority ended
/// still READS `revoked`, because `migrations/0076` ranks the act above the
/// receipt deliberately.
#[tokio::test]
async fn an_acknowledgement_receipts_what_was_offered_and_nothing_else() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000212";
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let (cert_hex, key_hex) = seed_node_in(&pool, node_id, &tenant).await;

    // Cursor 1 exists when the node polls; cursor 2 is enqueued afterwards.
    enqueue_in(&state, node_id, "cmd_ahead_polled", &tenant).await;
    let hs = handshake(&client, &base, node_id, &cert_hex, &key_hex).await;
    let fencing_token = hs["fencing_token"]
        .as_str()
        .expect("a fencing token")
        .to_string();
    let lease_epoch = hs["lease_epoch"].as_i64().expect("a lease epoch");
    assert_eq!(
        poll_ids(&client, &base, node_id, &fencing_token, lease_epoch).await,
        vec!["cmd_ahead_polled".to_string()],
        "the poll carries the only row that exists yet"
    );
    enqueue_in(&state, node_id, "cmd_ahead_unpolled", &tenant).await;

    // ── ARM 1: the node acks PAST a row it was never offered.
    ack_cursor(&client, &base, node_id, 2, &fencing_token, lease_epoch).await;
    let (polled_ack, polled_state) = row_facts(&pool, "cmd_ahead_polled").await;
    assert!(
        polled_ack.is_some(),
        "the row the node was offered carries its receipt"
    );
    assert_eq!(polled_state, "transport_received");
    let (unpolled_ack, unpolled_state) = row_facts(&pool, "cmd_ahead_unpolled").await;
    assert_eq!(
        (unpolled_ack, unpolled_state),
        (None, "queued".to_string()),
        "a row this tail never offered earns no receipt, whatever cursor the node acks — \
         `acknowledged_at` is the prune's DELETE predicate, so a false one destroys work"
    );

    // ── ARM 2: a row offered and THEN quarantined keeps the receipt it earned.
    enqueue_in(&state, node_id, "cmd_offer_then_quarantine", &tenant).await;
    // The tail is keyed on the reported cursor, not on the receipt, so a poll
    // from 0 re-offers the row already acknowledged too. That is harmless and
    // the arms below depend on it being understood: `offered_at` is write-once
    // and the ack's own `acknowledged_at IS NULL` guard refuses a second mark.
    assert_eq!(
        poll_ids(&client, &base, node_id, &fencing_token, lease_epoch).await,
        vec![
            "cmd_ahead_polled".to_string(),
            "cmd_ahead_unpolled".to_string(),
            "cmd_offer_then_quarantine".to_string()
        ],
        "polling from cursor 0 offers every row the filters allow"
    );
    let response = client
        .post(format!("{base}/v1/nodes/quarantine"))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_offer_then_quarantine",
            "reason": "quarantined after the node already held it",
        }))
        .send()
        .await
        .expect("quarantine request");
    assert_eq!(response.status().as_u16(), 200, "the quarantine succeeds");
    ack_cursor(&client, &base, node_id, 3, &fencing_token, lease_epoch).await;
    let (quarantined_ack, quarantined_state) = row_facts(&pool, "cmd_offer_then_quarantine").await;
    assert!(
        quarantined_ack.is_some(),
        "a row quarantined AFTER it was offered keeps the receipt it earned — the \
         superseded predicate suppressed it and the row was re-delivered"
    );
    assert_eq!(
        quarantined_state, "dead_lettered",
        "the quarantine still outranks the receipt in the published state"
    );
    // The row offered in the same poll and never withheld is receipted too.
    let (now_delivered, _) = row_facts(&pool, "cmd_ahead_unpolled").await;
    assert!(
        now_delivered.is_some(),
        "the previously unoffered row earns its receipt once it IS offered — which is \
         why the pre-0078 cohort costs nothing: an unacknowledged row stays in the tail"
    );
}

/// `SIGNOFF-REPAIR.11.24.1.1.1` — §10.6's `offered`: the rung between *the row
/// exists* and *the node holds it*.
///
/// 🔴 **THE GAP.** `ROADMAP.md` §10.6 states the ladder as `queued → offered →
/// transport_received → acknowledged → consumed`, and `migrations/0076` derived
/// every rung of it but two. Without `offered`, a row the server had handed to a
/// transport read `queued` — the same answer as a row it had never tried to
/// deliver. **That is the difference between a QUIET node and one LOSING ITS
/// RESPONSES**, and the surface an operator reads could not tell them apart.
///
/// ⭐ **The producer is the tail read itself**, because that is where the fact
/// exists: `replay` is the one function the handshake and the poll both read
/// through, and the rows it returns are the rows a response carries. The mark
/// rides the SAME statement as the read, so a row cannot enter the tail between
/// a select and an update and be delivered unmarked.
///
/// The three arms, and what each would miss alone:
///
///   * a real **poll** moves a row `queued → offered` — the rung exists and the
///     poll path is what writes it;
///   * a **withheld** row is NOT marked, so the mark follows the tail's filter
///     rather than the arrival of a poll. Without this arm a statement that
///     marked the whole inbox would pass;
///   * a **re-poll** leaves the instant untouched. `offered_at` records when the
///     row ENTERED the state (`.11.24.1.1.2.1.1`: a window measures time in the
///     state being retained), so a node polling in a loop must not keep its
///     oldest outstanding work looking new.
#[tokio::test]
async fn a_polled_row_reads_offered_and_the_instant_is_written_once() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000211";
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let (cert_hex, key_hex) = seed_node_in(&pool, node_id, &tenant).await;
    for id in ["cmd_offer_1", "cmd_offer_2"] {
        enqueue_in(&state, node_id, id, &tenant).await;
    }

    // Both start on the bottom rung with nothing recorded.
    for id in ["cmd_offer_1", "cmd_offer_2"] {
        assert_eq!(
            offer_facts(&pool, id).await,
            (None, "queued".to_string()),
            "{id} starts queued with no offer recorded"
        );
    }

    // The second row is withheld from every tail — the arm that proves the mark
    // follows the FILTER and not the poll.
    let response = client
        .post(format!("{base}/v1/nodes/quarantine"))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_offer_2",
            "reason": "withheld so the offer mark can be attributed",
        }))
        .send()
        .await
        .expect("quarantine request");
    assert_eq!(response.status().as_u16(), 200, "the quarantine succeeds");

    let hs = handshake(&client, &base, node_id, &cert_hex, &key_hex).await;
    let fencing_token = hs["fencing_token"].as_str().expect("a fencing token");
    let lease_epoch = hs["lease_epoch"].as_i64().expect("a lease epoch");

    // ── ARM 1: a real poll carries the live row and marks it offered.
    assert_eq!(
        poll_ids(&client, &base, node_id, fencing_token, lease_epoch).await,
        vec!["cmd_offer_1".to_string()],
        "the poll carries the live row and withholds the quarantined one"
    );
    let (first_offer, offered_state) = offer_facts(&pool, "cmd_offer_1").await;
    assert_eq!(
        offered_state, "offered",
        "a polled row reads §10.6's `offered`"
    );
    let first_offer = first_offer.expect("the polled row carries its offer instant");

    // ── ARM 2: the withheld row was not marked by a poll that skipped it.
    assert_eq!(
        offer_facts(&pool, "cmd_offer_2").await,
        (None, "dead_lettered".to_string()),
        "a row the tail withheld was never offered"
    );

    // ── ARM 3: a re-poll re-offers the row and does NOT move the instant.
    assert_eq!(
        poll_ids(&client, &base, node_id, fencing_token, lease_epoch).await,
        vec!["cmd_offer_1".to_string()],
        "the same row is offered again — the cursor did not move"
    );
    let (second_offer, state_after) = offer_facts(&pool, "cmd_offer_1").await;
    assert_eq!(
        state_after, "offered",
        "a re-offer does not change the rung"
    );
    assert_eq!(
        second_offer,
        Some(first_offer),
        "`offered_at` records when the row ENTERED the state; a re-offer must not \
         reset every age measured from it"
    );

    // ── The rung below is not erased by the rung above: an acknowledgement
    // moves the state to `transport_received` and leaves the offer instant.
    sqlx::query("UPDATE node_inbox SET acknowledged_at = now() WHERE command_id = $1")
        .bind("cmd_offer_1")
        .execute(&pool)
        .await
        .expect("record the transport receipt");
    assert_eq!(
        offer_facts(&pool, "cmd_offer_1").await,
        (Some(first_offer), "transport_received".to_string()),
        "`transport_received` outranks `offered` and the offer instant survives it"
    );
}

/// One inbox row's raw columns, read as the operator's inspection surface
/// returns them plus the derived state (`SIGNOFF-REPAIR.11.24.1.1.2.1`).
async fn row_facts(pool: &PgPool, command_id: &str) -> (Option<OffsetDateTime>, String) {
    sqlx::query_as(
        "SELECT acknowledged_at, delivery_state FROM node_inbox_state WHERE command_id = $1",
    )
    .bind(command_id)
    .fetch_one(pool)
    .await
    .expect("read the row's facts")
}

/// 🔴 THE DEFECT (`SIGNOFF-REPAIR.11.24.1.1.2.1`): a cursor acknowledgement
/// records a transport receipt for a row the transport never carried.
///
/// `acknowledge` marks EVERY row up to the acked cursor — `WHERE cursor <= $2`
/// — and `replay` withholds rows the node must not receive. The two predicates
/// disagree, so a withheld row gains an `acknowledged_at` the moment the node
/// acks a LATER row it really did receive. `migrations/0075` defines that
/// column as *the node process durably holds this command*, and for a withheld
/// row that is false.
///
/// ⛔ It is not merely a wrong column. `a_fenced_acknowledgement_cannot_mark_
/// another_sessions_delivery` already established the harm model for this exact
/// shape: `acknowledged_at` is the retention prune's DELETE predicate, so a
/// false receipt makes work that was never delivered eligible for deletion. The
/// quarantine case is shielded by `quarantined_at IS NULL` in that predicate —
/// but the operator replay clears the quarantine and leaves the false receipt
/// behind, and the shield goes with it.
#[tokio::test]
async fn a_cursor_ack_does_not_receipt_a_row_the_tail_withheld() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000207";
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let (cert_hex, key_hex) = seed_node_in(&pool, node_id, &tenant).await;
    for i in 1..=3 {
        enqueue_in(&state, node_id, &format!("cmd_ack_{i}"), &tenant).await;
    }

    let (status, _, _) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &alice,
        json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "command_id": "cmd_ack_2",
            "reason": "poison payload from the adapter",
        }),
    )
    .await;
    assert_eq!(status, 200, "the middle command is quarantined");

    // THE POSITIVE CONTROL: the tail really does withhold it, so what follows
    // is about a row the node was never offered — not about a delivery failure.
    let hs = handshake(&client, &base, node_id, &cert_hex, &key_hex).await;
    let replayed: Vec<&str> = hs["replay"]
        .as_array()
        .expect("a replay array")
        .iter()
        .map(|c| c["command_id"].as_str().expect("a command id"))
        .collect();
    assert_eq!(
        replayed,
        vec!["cmd_ack_1", "cmd_ack_3"],
        "the tail carries 1 and 3 and withholds 2"
    );

    // The node acknowledges what it holds. Its cursor is 3, because 3 is the
    // last row it was actually given — the node cannot ack around the hole.
    let response = client
        .post(format!("{base}/v1/nodes/ack"))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "ack_cursor": 3,
            "fencing_token": hs["fencing_token"].as_str().expect("a fencing token"),
            "lease_epoch": hs["lease_epoch"].as_i64().expect("a lease epoch"),
        }))
        .send()
        .await
        .expect("ack request");
    assert_eq!(response.status().as_u16(), 200, "the ack is accepted");

    let (delivered_ack, _) = row_facts(&pool, "cmd_ack_3").await;
    assert!(
        delivered_ack.is_some(),
        "the row the node DID receive carries its receipt"
    );

    let (withheld_ack, withheld_state) = row_facts(&pool, "cmd_ack_2").await;
    assert_eq!(
        withheld_state, "dead_lettered",
        "the withheld row is still dead-lettered"
    );
    assert!(
        withheld_ack.is_none(),
        "a row the tail withheld carries NO transport receipt: the node never \
         held it, and `acknowledged_at` means that it did (migrations/0075)"
    );

    // ⛔ THE CONSEQUENCE, and the reason this is not a cosmetic column. The
    // operator replays the dead-lettered command: the quarantine clears, and
    // with it the `quarantined_at IS NULL` shield that kept the prune off the
    // row. A false receipt left behind here makes a command that was NEVER
    // delivered read as received and eligible for deletion.
    let (status, _, _) = inbox_post(
        &client,
        &base,
        "/v1/nodes/replay",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "command_id": "cmd_ack_2" }),
    )
    .await;
    assert_eq!(status, 200, "the dead-lettered command replays");

    let (after_replay_ack, after_replay_state) = row_facts(&pool, "cmd_ack_2").await;
    assert_eq!(
        after_replay_state, "queued",
        "a replayed command is QUEUED — it is waiting to be delivered, not held \
         by a node that has never seen it"
    );
    assert!(
        after_replay_ack.is_none(),
        "and it carries no receipt, so the retention prune cannot delete work \
         that was never delivered"
    );
}

/// The authenticated handshake at a REPORTED cursor, returning the status and
/// the body rather than asserting success — the cursor-ahead refusal is one of
/// the answers a control here has to be able to see.
async fn handshake_at(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    cert_hex: &str,
    key_hex: &str,
    last_acked_cursor: i64,
) -> (u16, Value) {
    let key_der = from_hex(key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let nonce = reasonbraid_node::fresh_proof_nonce();
    let proof = reasonbraid_node::compute_cert_proof(
        &key,
        CHANNEL_VERSION,
        node_id,
        last_acked_cursor,
        &[],
        &[],
        &nonce,
    );
    let response = client
        .post(format!("{base}/v1/nodes/handshake"))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "last_acked_cursor": last_acked_cursor,
            "pending_operations": [],
            "ambiguous_attempts": [],
            "cert_der": cert_hex,
            "proof_signature": proof,
            "nonce": nonce,
        }))
        .send()
        .await
        .expect("handshake request");
    let status = response.status().as_u16();
    let text = response.text().await.unwrap_or_default();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// `SIGNOFF-REPAIR.4.3.2` — a node's cursor survives its inbox being pruned.
/// This is `.4.3`'s attached clause: the retention control above keeps a
/// partial prefix (`cmd_prune_3..5` survive), so `MAX(cursor)` never had to
/// answer for an inbox the prune emptied of delivered rows.
///
/// 🔴 Every cursor writer allocated `COALESCE(MAX(cursor), 0) + 1` over the
/// rows that HAPPENED to remain, and the three refusals compared the node's
/// reported cursor with that same maximum. After a node acknowledged up to N
/// and the operator pruned its delivered rows, the ledger forgot N: the node
/// was refused `cursor_ahead` at every handshake, poll and ack, and each row
/// enqueued or replayed afterwards took a cursor ≤ N that the node's
/// `cursor > N` replay never offered — hidden work, counted toward the backlog
/// cap for ever.
///
/// Three arms, one node. (1) After everything delivered is pruned, a reconnect
/// at N is admitted, not refused, and the ledger still answers N. (2) A
/// quarantined row replayed after the prune is numbered above N. (3) A fresh
/// enqueue after that is numbered above the replayed row — and the reconnect
/// at N is offered exactly those two.
#[tokio::test]
async fn a_nodes_cursor_survives_its_inbox_being_pruned() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000004320";
    let (tenant, alice) = bootstrap_admin(&client, &base).await;
    let (cert_hex, key_hex) = seed_node_in(&pool, node_id, &tenant).await;
    for i in 1..=3 {
        enqueue_in(&state, node_id, &format!("cmd_floor_{i}"), &tenant).await;
    }
    // The middle row is quarantined before delivery: never offered, never
    // acknowledged, so the prune leaves it — the one row that will remain.
    let (status, _, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/quarantine",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "command_id": "cmd_floor_2",
                "reason": "held back across the prune" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");

    // The node takes rows 1 and 3 and acknowledges up to 3.
    let hs = handshake(&client, &base, node_id, &cert_hex, &key_hex).await;
    assert_eq!(hs["current_cursor"], json!(3));
    let token = hs["fencing_token"].as_str().unwrap();
    let epoch = hs["lease_epoch"].as_i64().unwrap();
    ack_cursor(&client, &base, node_id, 3, token, epoch).await;

    // The delivered rows age past the window; the operator prunes them.
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = now() - interval '10 days' \
         WHERE node_id = $1 AND acknowledged_at IS NOT NULL",
    )
    .bind(node_id)
    .execute(&pool)
    .await
    .expect("backdate the acknowledgements");
    let (status, _, measured) = inbox_post(
        &client,
        &base,
        "/v1/nodes/inbox/prune",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "min_age_seconds": 7 * 24 * 3600 }),
    )
    .await;
    assert_eq!(status, 200, "{measured}");
    assert_eq!(measured["deleted"], json!(2), "{measured}");
    assert_eq!(
        measured["after"],
        json!(1),
        "only the quarantined row remains"
    );

    // (1) The reconnect at the cursor the node durably holds is ADMITTED, and
    // the ledger still answers the high-water mark it acknowledged.
    let (status, body) = handshake_at(&client, &base, node_id, &cert_hex, &key_hex, 3).await;
    assert_eq!(
        status, 200,
        "a node whose delivered rows were pruned is not `cursor_ahead`: {body}"
    );
    assert_eq!(
        body["current_cursor"],
        json!(3),
        "the ledger remembers what the node acknowledged: {body}"
    );
    assert_eq!(body["replay"], json!([]), "{body}");

    // (2) Replaying the quarantined row numbers it ABOVE the high-water mark.
    let (status, _, body) = inbox_post(
        &client,
        &base,
        "/v1/nodes/replay",
        &alice,
        json!({ "tenant_id": tenant, "node_id": node_id, "command_id": "cmd_floor_2" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let replayed: i64 =
        sqlx::query_scalar("SELECT cursor FROM node_inbox WHERE node_id = $1 AND command_id = $2")
            .bind(node_id)
            .bind("cmd_floor_2")
            .fetch_one(&pool)
            .await
            .expect("the replayed row");
    assert_eq!(
        replayed, 4,
        "a replayed row is numbered above what the node acknowledged"
    );

    // (3) A fresh enqueue is numbered above the replayed row — and the
    // reconnect at 3 is offered exactly those two, in cursor order.
    let fresh = enqueue_in(&state, node_id, "cmd_floor_4", &tenant).await;
    assert_eq!(fresh, 5, "a fresh row is numbered above the replayed one");
    let (status, body) = handshake_at(&client, &base, node_id, &cert_hex, &key_hex, 3).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["current_cursor"], json!(5), "{body}");
    let offered: Vec<&str> = body["replay"]
        .as_array()
        .expect("a replay array")
        .iter()
        .map(|c| c["command_id"].as_str().unwrap())
        .collect();
    assert_eq!(offered, vec!["cmd_floor_2", "cmd_floor_4"], "{body}");
}
