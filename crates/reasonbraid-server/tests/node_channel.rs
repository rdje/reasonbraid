//! WP3 node channel integration tests (`PHASE-0.3.2`; the `.1.2.2` authenticated
//! contract): the REAL outbound channel — the axum server in this crate and the
//! node client from `reasonbraid-node` talk over actual `127.0.0.1` sockets, with
//! the durable PostgreSQL inbox + lease store behind the server.
//!
//! Run with `scripts/run_pg_tests.sh` locally or the `pg-tests` CI job. Without
//! `DATABASE_URL` these skip, so `make check` stays green offline. The node side
//! needs no service: its SQLite journal is a file.
//!
//! The acceptance: reconnect exchanges the last acknowledged server cursor and the
//! pending local operation ids; a duplicated command never creates a second local
//! operation; the node is not schedulable until reconciliation completes. Plus the WP3
//! exercises: network loss, server restart, duplicate delivery, cursor rewind
//! (the node reporting a cursor this server cannot reproduce) — and the `.1.2.2`
//! authentication: a handshake without a valid key-proof is refused, heartbeats
//! renew the lease, a newer handshake fences the old token, and expiry flips
//! presence to `offline` and refuses channel traffic.

// Preserved8 uses only these old envelope/work-item declarations. Retain the
// whole immutable source without altering unused historical report helpers.
#[expect(
    dead_code,
    reason = "only the preserved8 envelope/work-item recipe is needed here"
)]
#[path = "../src/node_channel/schema_history/v7.rs"]
mod channel_7_schema_source;
use channel_7_schema_source as v7;
#[path = "../src/node_channel/schema_history/v8.rs"]
mod channel_8_schema_source;

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

#[path = "support/lease_row_wait.rs"]
mod lease_row_wait;

#[path = "support/mailbox_caller.rs"]
mod mailbox_caller;

#[path = "support/handshake_protocol.rs"]
mod handshake_protocol;

#[path = "support/startup_declaration.rs"]
mod startup_declaration;

#[path = "support/thread_context.rs"]
mod thread_context;

#[path = "support/task_cli_startup.rs"]
mod task_cli_startup;

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use chrono::{DateTime, Utc};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{Journal, Node, NodeState};
use reasonbraid_server::{
    api_router, ca::ensure_server_ca, node_router, NodeChannelState, CHANNEL_VERSION, LEASE_TTL,
    PREVIOUS_CHANNEL_VERSION, PRINCIPAL_HEADER,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;

/// Synthetic ladder fixtures represent the finalized physical result as well as
/// its raw event. An event alone can be a refused malformed report (R0777).
async fn seed_final_work_result(pool: &PgPool, tenant: &str, node: &str, command: &str) {
    sqlx::query(
        "INSERT INTO idempotency (tenant_id,idempotency_key,request_hash,response_result) \
         VALUES ($1,$2,'synthetic-ladder-fixture','{\"ok\":true}'::jsonb)",
    )
    .bind(tenant)
    .bind(format!("{node}:{command}"))
    .execute(pool)
    .await
    .expect("seed finalized physical result");
}

/// The dev secret every seeded node in this suite shares: the `node_keys` row a
/// version-5 enrolment leaves (`PHASE-8.6.4.5.1`). Nothing reads it back; the
/// channel identity is the seeded workload certificate.
const DEV_SECRET: &str = "dev-secret";

/// The channel tests own the inbox/event/lease/identity tables (like the outbox
/// tests own the queue): tests never run concurrently against the same PG database.
static CHANNEL_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn channel_guard() -> tokio::sync::MutexGuard<'static, ()> {
    CHANNEL_LOCK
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
    // These tests exclusively own the channel + identity + lease tables for their
    // duration (FK order: leases and keys before nodes, nodes before hosts, every
    // tenant-referencing table before tenants).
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
    // The seed tenant the `seed_node` host rows reference.
    sqlx::query(
        "INSERT INTO tenants (tenant_id, name) \
         VALUES ('ten_00000000-0000-7000-8000-000000000000', 'channel-seed') \
         ON CONFLICT (tenant_id) DO NOTHING",
    )
    .execute(&pool)
    .await
    .expect("seed tenant");
    // `SIGNOFF-REPAIR.3.5.5`: the one-node presence read is bound to the
    // caller's own tenant, so every presence assertion needs a principal in the
    // tenant its node lives in. Seeded directly, like the node rows beside it.
    sqlx::query(
        "INSERT INTO human_principals (principal_id, tenant_id, name) \
         VALUES ($1, 'ten_00000000-0000-7000-8000-000000000000', 'channel-seed-reader') \
         ON CONFLICT (principal_id) DO NOTHING",
    )
    .bind(SEED_READER)
    .execute(&pool)
    .await
    .expect("seed reader principal");
    Some(pool)
}

/// The seed tenant's reader (`SIGNOFF-REPAIR.3.5.5`). A presence read now asks
/// who is calling; this is the suite's answer for nodes in the seed tenant.
const SEED_READER: &str = "hpr_00000000-0000-7000-8000-0000000000e1";

/// Seed an enrolled node the `.1.2.1` way (host → node → key rows) — the
/// Seed an enrolled node the `.1.2.1`/`.1.2.2` way (host → node → key → cert
/// rows): the `.1.2.2` handshake chains the presented leaf to the server CA and
/// checks the node-id → fingerprint binding. Returns the leaf + its key so each
/// test signs proofs exactly as the real node does. The enrollment ENDPOINT's
/// own semantics are proven by `node_enrollment.rs`; here the suite owns its
/// identity rows directly so each channel test starts from a known enrolled
/// state.
async fn seed_node(pool: &PgPool, node_id: &str) -> (Vec<u8>, Vec<u8>) {
    seed_node_in_tenant(pool, "ten_00000000-0000-7000-8000-000000000000", node_id).await
}

/// Seed an enrolled node into a SPECIFIC tenant (the revocation tests enroll
/// their admin first, so the node must live in the admin's tenant).
async fn seed_node_in_tenant(pool: &PgPool, tenant: &str, node_id: &str) -> (Vec<u8>, Vec<u8>) {
    let host_id = format!("hst_seed_{}", &node_id[4..]);
    let host_name = format!("seed-{node_id}");
    sqlx::query("INSERT INTO hosts (host_id, tenant_id, name) VALUES ($1, $2, $3)")
        .bind(&host_id)
        .bind("ten_00000000-0000-7000-8000-000000000000")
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
    // The workload certificate (the `.1.2.2` identity): issued by the server's
    // own CA and stored like the enrollment transaction stores it.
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
    (cert_der, key_der)
}

/// Rebuild the leaf key from its DER (tests open the Node multiple times //
/// across server generations; rcgen::KeyPair is not Clone).
fn key_from_der(key_der: &[u8]) -> rcgen::KeyPair {
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der.to_vec()).expect("leaf key DER");
    rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("leaf key parses")
}

/// The running server half: an axum listener on an ephemeral loopback port backed by the
/// shared pool. Dropping/aborting it is the "server crash" kill point.
struct TestServer {
    addr: SocketAddr,
    handle: tokio::task::JoinHandle<()>,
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
        Self { addr, handle }
    }

    fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Crash the server (ungraceful abort — a kill point).
    fn crash(self) {
        self.handle.abort();
    }
}

/// A unique node journal path under the build dir (same volume as the repo).
/// A fixture directory for one control, created exclusively on the repository's
/// own volume and REMOVED when the control passes (`SIGNOFF-REPAIR.11.2.1.3.2.3`).
/// A failing control keeps its fixture, and its WAL, as the diagnostic.
///
/// ⚠️ The guard must be BOUND to a local: as a temporary it would be dropped at
/// the end of its statement, taking the journal out from under the node. Every
/// call site below binds it and reads the journal as `fixture.join("node.db")`.
fn journal_fixture(name: &str) -> Fixture {
    Fixture::create("journal-tests", name).expect("the fixture directory is new")
}

async fn enqueue(state: &NodeChannelState, node_id: &str, command_id: &str) -> i64 {
    state
        .enqueue(
            node_id,
            command_id,
            "ten_00000000-0000-7000-8000-000000000000",
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": command_id }),
        )
        .await
        .expect("enqueue command")
}

async fn acked_rows(pool: &PgPool, node_id: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM node_inbox WHERE node_id = $1 AND acknowledged_at IS NOT NULL",
    )
    .bind(node_id)
    .fetch_one(pool)
    .await
    .expect("count acknowledged rows")
}

/// A fresh node plays the whole inbox from cursor zero, journals every command exactly
/// once, acknowledges, and becomes schedulable.
#[tokio::test]
async fn fresh_node_handshake_plays_the_whole_inbox_and_becomes_schedulable() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000001".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    for i in 1..=3 {
        enqueue(&state, &node_id, &format!("cmd_fresh_{i}")).await;
    }

    let fixture = journal_fixture("fresh");
    let node = Node::open(
        fixture.join("node.db"),
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    assert_eq!(node.state().await, NodeState::Offline);

    node.reconcile().await.expect("first reconcile");
    assert_eq!(node.state().await, NodeState::Schedulable);

    let counts = node.journal().counts().await.unwrap();
    assert_eq!(counts.commands, 3, "the whole inbox is journaled");
    assert_eq!(counts.operations, 3, "one local operation per command");
    assert_eq!(node.journal().last_acked_cursor().await.unwrap(), 3);
    assert_eq!(
        acked_rows(&pool, &node_id).await,
        3,
        "server-side delivery state"
    );
    server.crash();
}

/// `SIGNOFF-REPAIR.5.3.5.1.1` — an online node is told how many open offers
/// await its role: the handshake carries `offers_pending`, counting the
/// role's open, in-window, unanswered offers, so a node learns promptly that a
/// call wants it without an offer ever riding the inbox as work. Until this
/// field a role learned of an offer only by asking.
#[tokio::test]
async fn an_online_node_is_told_how_many_offers_await_its_role() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let tenant = "ten_00000000-0000-7000-8000-000000000000";
    let node_id = "rol_00000000-0000-7000-8000-00000000000f".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;
    // The dev rule: the node IS the role, so the offer names the node id.
    sqlx::query(
        "INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, 'offered-role')",
    )
    .bind(&node_id)
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("seed the role");
    let seed_call = |call_id: &'static str, status: &'static str, deadline_hours: i64| {
        let pool = pool.clone();
        let node_id = node_id.clone();
        async move {
            sqlx::query(
                "INSERT INTO recruitment_calls \
                 (call_id, tenant_id, thread_id, initiator, expression, join_deadline, expires_at, status) \
                 VALUES ($1, $2, 'thr_00000000-0000-7000-8000-000000000000', 'agt_seed', '{}'::jsonb, \
                         now() + ($3 || ' hours')::interval, now() + ($3 || ' hours')::interval + interval '1 hour', $4)",
            )
            .bind(call_id)
            .bind(tenant)
            .bind(deadline_hours.to_string())
            .bind(status)
            .execute(&pool)
            .await
            .expect("seed the call");
            sqlx::query(
                "INSERT INTO recruitment_offers (offer_id, call_id, role_id) VALUES ('ofr_' || $1, $1, $2)",
            )
            .bind(call_id)
            .bind(&node_id)
            .execute(&pool)
            .await
            .expect("seed the offer");
        }
    };
    seed_call("cal_offered_open", "open", 1).await;
    assert_eq!(
        state.offers_pending(&node_id).await.unwrap(),
        1,
        "one open, in-window, unanswered offer"
    );

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let handshake = || {
        let channel = &channel;
        let node_id = node_id.clone();
        async move {
            channel
                .handshake(&reasonbraid_node::HandshakeRequest {
                    channel_version: reasonbraid_node::CHANNEL_VERSION,
                    node_id,
                    last_acked_cursor: 0,
                    pending_operations: vec![],
                    ambiguous_attempts: vec![],
                    cert_der: String::new(),
                    proof_signature: String::new(),
                    nonce: String::new(),
                    extensions: None,
                })
                .await
                .expect("handshake")
        }
    };
    assert_eq!(
        handshake().await.offers_pending,
        1,
        "the handshake carries the count"
    );

    // Answered: no longer pending. A closed call and a lapsed window never count.
    sqlx::query(
        "INSERT INTO recruitment_responses (response_id, call_id, respondent, response_kind) \
         VALUES ('rsp_offered_1', 'cal_offered_open', $1, 'join')",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("answer");
    seed_call("cal_offered_closed", "closed", 1).await;
    seed_call("cal_offered_lapsed", "open", -1).await;
    assert_eq!(
        handshake().await.offers_pending,
        0,
        "an answered, a closed and a lapsed offer are not pending"
    );
    server.crash();
}

/// THE cursor-resume acceptance: a reconnect reports the last acknowledged cursor and
/// the server replays ONLY the tail — the node never re-journals what it already holds.
#[tokio::test]
async fn reconnect_replays_only_the_tail_after_the_reported_cursor() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000002".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    for i in 1..=3 {
        enqueue(&state, &node_id, &format!("cmd_tail_{i}")).await;
    }
    let fixture = journal_fixture("tail");
    let node = Node::open(
        fixture.join("node.db"),
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.unwrap();

    // Two more commands arrive server-side while the node is away (the "crash").
    for i in 4..=5 {
        enqueue(&state, &node_id, &format!("cmd_tail_{i}")).await;
    }
    node.reconcile().await.expect("reconnect");

    let counts = node.journal().counts().await.unwrap();
    assert_eq!(
        counts.commands, 5,
        "only the two new commands were journaled"
    );
    assert_eq!(counts.operations, 5);
    assert_eq!(node.journal().last_acked_cursor().await.unwrap(), 5);
    assert_eq!(acked_rows(&pool, &node_id).await, 5);
    server.crash();
}

/// THE duplicate-command acceptance: the crash window between journaling the replay and
/// recording the acknowledgement cursor makes the node report an OLD cursor, the server
/// replays commands the node already holds, and the journal's dedupe keeps one local
/// operation per command — exactly the same operation ids as before.
#[tokio::test]
async fn duplicate_command_delivery_never_creates_a_second_local_operation() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000003".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    for i in 1..=3 {
        enqueue(&state, &node_id, &format!("cmd_dup_{i}")).await;
    }
    let fixture = journal_fixture("duplicate");
    let node = Node::open(
        fixture.join("node.db"),
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.unwrap();
    let operations_before = node.journal().operation_ids().await.unwrap();
    assert_eq!(operations_before.len(), 3);

    // Simulate the crash window: the replay WAS journaled but the acknowledgement
    // cursor was never recorded — the node's durable state reports cursor 0.
    node.journal().set_last_acked_cursor(0).await.unwrap();

    node.reconcile()
        .await
        .expect("reconnect replays everything");
    let operations_after = node.journal().operation_ids().await.unwrap();
    assert_eq!(node.journal().counts().await.unwrap().commands, 3);
    assert_eq!(
        operations_before, operations_after,
        "a duplicated command must never create a second local operation"
    );
    assert_eq!(node.journal().last_acked_cursor().await.unwrap(), 3);
    server.crash();
}

/// THE schedulability acceptance: the node refuses new work until reconciliation
/// completes; a failed reconcile (server down) leaves it NOT schedulable, and it only
/// becomes schedulable once the full handshake round-trip is applied.
#[tokio::test]
async fn node_is_not_schedulable_until_reconciliation_completes() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let node_id = "nod_00000000-0000-7000-8000-000000000004".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    // A port with nothing listening: the channel is unreachable.
    let dead = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_url = format!("http://{}", dead.local_addr().unwrap());
    drop(dead);

    let fixture = journal_fixture("schedulable");
    let journal = fixture.join("node.db");
    let node = Node::open(
        &journal,
        dead_url,
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    assert_eq!(node.state().await, NodeState::Offline);

    // New work is refused before reconciliation, whatever the connection state.
    let err = node
        .emit_event("op_none", "evt_none", &json!({}))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not schedulable"), "got: {err}");

    // Reconcile against a dead server: error, still NOT schedulable.
    let err = node.reconcile().await.unwrap_err();
    assert!(err.to_string().contains("transport"), "got: {err}");
    assert_ne!(node.state().await, NodeState::Schedulable);

    // Bring the server up (same journal): reconciliation completes → schedulable.
    enqueue(&state, &node_id, "cmd_sched_1").await;
    let server = TestServer::start(&pool).await;
    let node = Node::open(
        &journal,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile()
        .await
        .expect("reconcile against the live server");
    assert_eq!(node.state().await, NodeState::Schedulable);
    assert_eq!(node.journal().counts().await.unwrap().commands, 1);

    // Schedulable now: emitting works (against the operation the replay created).
    let op = node.journal().operation_ids().await.unwrap().remove(0);
    node.emit_event(&op, "evt_sched", &json!({ "event_type": "ready" }))
        .await
        .expect("emit after reconciliation");
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    server.crash();
}

/// Ambiguity reconciliation, negative case: the server holds NO receipt for the
/// operation, so the directive is `needs_adjudication` — the attempt stays visibly
/// `outcome_unknown` (bounded, never silently retried), and the node still becomes
/// schedulable: its part of reconciliation is complete.
#[tokio::test]
async fn ambiguous_attempt_without_server_receipt_stays_outcome_unknown() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000005".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let fixture = journal_fixture("ambiguous-unknown");
    let journal_path = fixture.join("node.db");
    {
        let journal = Journal::open(&journal_path).await.unwrap();
        let payload = json!({ "operation": "contribute" });
        journal
            .record_command(
                &reasonbraid_node::CommandInput {
                    command_id: "cmd_amb_1",
                    tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                    thread_id: "thr_00000000-0000-7000-8000-000000000000",
                    payload: &payload,
                    authz_ref: None,
                    policy_digest: None,
                    decided_at: None,
                    revocation_epoch: None,
                    server_cursor: "1",
                },
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        let op = journal
            .ensure_operation("cmd_amb_1", UtcTimestamp::now())
            .await
            .unwrap()
            .operation_id;
        journal
            .prepare_attempt("patt_amb_1", &op, UtcTimestamp::now())
            .await
            .unwrap();
        // Crash after a possible dispatch, before any result reached the server.
        journal
            .record_dispatch("patt_amb_1", None, UtcTimestamp::now())
            .await
            .unwrap();
    }

    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.expect("reconcile");

    let ambiguous = node.journal().ambiguous_attempts().await.unwrap();
    assert_eq!(ambiguous.len(), 1, "the attempt stays bounded and visible");
    assert_eq!(ambiguous[0].status, "outcome_unknown");
    assert_eq!(node.state().await, NodeState::Schedulable);
    server.crash();
}

/// `SIGNOFF-REPAIR.11.4.7.2.1.5.5` — §11.3's fourth option: an OPERATOR ends an
/// `outcome_unknown` attempt. The verb is admitted (`tenant_admin`), audited
/// (an administrative effect), tenant-bound, and RECORDS the verdict; the node
/// applies it at its next handshake, and only then does the row close
/// `adjudicated` with the admission as its evidence. Until this repair the
/// node reconciled only on a server receipt and the surface offered no such
/// action.
#[tokio::test]
async fn an_operator_adjudicates_an_ambiguous_attempt_and_the_node_applies_it() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();
    let (tenant, admin) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000000a5".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &node_id).await;

    let fixture = journal_fixture("ambiguous-adjudicated-by-operator");
    let journal_path = fixture.join("node.db");
    let op = {
        let journal = Journal::open(&journal_path).await.unwrap();
        let payload = json!({ "operation": "contribute" });
        journal
            .record_command(
                &reasonbraid_node::CommandInput {
                    command_id: "cmd_adj_1",
                    tenant_id: &tenant,
                    thread_id: "thr_00000000-0000-7000-8000-000000000000",
                    payload: &payload,
                    authz_ref: None,
                    policy_digest: None,
                    decided_at: None,
                    revocation_epoch: None,
                    server_cursor: "1",
                },
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        let op = journal
            .ensure_operation("cmd_adj_1", UtcTimestamp::now())
            .await
            .unwrap()
            .operation_id;
        journal
            .prepare_attempt("patt_adj_1", &op, UtcTimestamp::now())
            .await
            .unwrap();
        journal
            .record_dispatch("patt_adj_1", None, UtcTimestamp::now())
            .await
            .unwrap();
        op
    };
    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.expect("first reconcile");
    assert_eq!(
        node.journal().ambiguous_attempts().await.unwrap().len(),
        1,
        "the attempt is open and ambiguous"
    );

    let adjudicate = |who: String, tenant_named: String, verdict: &'static str| {
        let client = client.clone();
        let base = base.clone();
        let node_id = node_id.clone();
        async move {
            let response = client
                .post(format!(
                    "{base}/v1/admin/nodes/ambiguous-attempts/adjudicate"
                ))
                .header(PRINCIPAL_HEADER, &who)
                .json(&json!({
                    "tenant_id": tenant_named,
                    "node_id": node_id,
                    "attempt_id": "patt_adj_1",
                    "verdict": verdict,
                    "reason": "the provider console shows no request for this operation",
                }))
                .send()
                .await
                .expect("adjudicate request");
            let status = response.status().as_u16();
            let receipt = response
                .headers()
                .get("x-reasonbraid-authorization")
                .map(|v| v.to_str().unwrap().to_string());
            let body: Value = response.json().await.expect("adjudicate json");
            (status, receipt, body)
        }
    };

    // An unknown verdict is refused; a foreign administrator is denied.
    let (status, _, refused) = adjudicate(admin.clone(), tenant.clone(), "maybe").await;
    assert_eq!(status, 400, "{refused}");
    let (_, foreign_admin) = bootstrap_admin(&client, &base).await;
    let (status, _, denied) = adjudicate(foreign_admin, tenant.clone(), "failed_known").await;
    assert_eq!(
        status, 403,
        "another tenant's administrator is denied: {denied}"
    );

    // The verdict is recorded, audited, and listed as awaiting the node.
    let (status, receipt, recorded) =
        adjudicate(admin.clone(), tenant.clone(), "failed_known").await;
    assert_eq!(status, 200, "{recorded}");
    assert_eq!(recorded["verdict"], json!("failed_known"));
    assert_eq!(recorded["applied_by_node"], json!(false));
    let receipt = receipt.expect("the receipt header");
    let admission = reasonbraid_server::load_authorization_record(&pool, &receipt)
        .await
        .unwrap()
        .expect("the adjudication admission");
    let effect = node_effect(&pool, &tenant, Some(receipt.clone()))
        .await
        .expect("the adjudication effect");
    assert!(matches!(
        effect.operation,
        reasonbraid_core::AdministrativeOperation::NodeAttemptAdjudicate { .. }
    ));
    assert!(effect.outcome.changed_protected_state());
    assert_eq!(effect.effected_at, admission.decided_at);
    let (first, last, adjudicated): (
        time::OffsetDateTime,
        time::OffsetDateTime,
        time::OffsetDateTime,
    ) = sqlx::query_as(
        "SELECT a.first_reported_at, a.last_reported_at, a.adjudicated_at \
         FROM node_ambiguous_attempts a JOIN nodes n USING (node_id) \
         WHERE n.tenant_id = $1 AND a.node_id = $2 AND a.attempt_id = 'patt_adj_1'",
    )
    .bind(&tenant)
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("the stored dates");
    assert_eq!(
        adjudicated.unix_timestamp_nanos(),
        effect.effected_at.unix_nanoseconds()
    );
    assert_eq!(recorded["adjudicated_at"], effect.effected_at.to_rfc3339());
    let list = || {
        client
            .get(format!(
                "{base}/v1/admin/nodes/ambiguous-attempts?tenant_id={tenant}"
            ))
            .header(PRINCIPAL_HEADER, &admin)
            .send()
    };
    let listed = list().await.expect("list request");
    assert_eq!(listed.status().as_u16(), 200);
    let listed: Value = listed.json().await.expect("list json");
    let open = listed["attempts"].as_array().unwrap();
    assert_eq!(
        open.len(),
        1,
        "still open until the node applies it: {listed}"
    );
    assert_eq!(
        open[0]["operator_verdict"],
        json!("failed_known"),
        "{listed}"
    );
    for (field, stored) in [("first_reported_at", first), ("last_reported_at", last)] {
        let expected = UtcTimestamp::from_unix_parts(stored.unix_timestamp(), stored.nanosecond())
            .expect("stored date is in the public UTC calendar");
        assert_eq!(open[0][field], expected.to_rfc3339());
    }
    assert_eq!(open[0]["adjudicated_at"], recorded["adjudicated_at"]);
    assert!(
        listed["safe_actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["action"] == json!("adjudicate")),
        "the surface offers the action: {listed}"
    );
    // A second verdict on the same open row is refused.
    let (status, repeated_receipt, again) =
        adjudicate(admin.clone(), tenant.clone(), "completed").await;
    assert_eq!(status, 409, "{again}");
    assert_eq!(again["code"], "invalid_transition");
    let legacy_date = chrono::DateTime::<chrono::Utc>::from_timestamp(
        adjudicated.unix_timestamp(),
        adjudicated.nanosecond(),
    )
    .unwrap();
    assert_eq!(
        again["message"],
        format!(
            "the attempt already carries the verdict `failed_known` ({legacy_date}), which the \
             node has not applied yet"
        )
    );
    let repeated_receipt = repeated_receipt.expect("the repeat admission receipt");
    let repeated_admission =
        reasonbraid_server::load_authorization_record(&pool, &repeated_receipt)
            .await
            .unwrap()
            .expect("the repeat admission");
    let repeated_effect = node_effect(&pool, &tenant, Some(repeated_receipt))
        .await
        .expect("the repeat effect");
    assert_eq!(repeated_effect.effected_at, repeated_admission.decided_at);
    assert!(matches!(
        repeated_effect.outcome,
        reasonbraid_core::AdministrativeOutcome::NoOp { .. }
    ));

    sqlx::query(
        "UPDATE node_ambiguous_attempts SET adjudicated_at = '270000-01-01 UTC' \
         WHERE node_id = $1 AND attempt_id = 'patt_adj_1'",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("seed a stored date outside the public UTC calendar");
    let admissions = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM authorization_records WHERE tenant_id = $1",
        )
        .bind(&tenant)
        .fetch_one(&pool)
    };
    let before = admissions().await.unwrap();
    let (status, refused_receipt, refused) =
        adjudicate(admin.clone(), tenant.clone(), "completed").await;
    assert_eq!(status, 500, "{refused}");
    assert_eq!(refused["code"], "dependency_unavailable");
    assert!(refused_receipt.is_none());
    assert_eq!(admissions().await.unwrap(), before);
    let unreadable = list().await.expect("inspect the unreadable date");
    assert_eq!(unreadable.status().as_u16(), 500);
    let inspection = unreadable
        .headers()
        .get("x-reasonbraid-authorization")
        .expect("the committed inspection admission")
        .to_str()
        .unwrap()
        .to_owned();
    let unreadable: Value = unreadable.json().await.unwrap();
    assert_eq!(unreadable["code"], "dependency_unavailable");
    assert!(
        reasonbraid_server::load_authorization_record(&pool, &inspection)
            .await
            .unwrap()
            .is_some()
    );
    sqlx::query(
        "UPDATE node_ambiguous_attempts SET adjudicated_at = $2 \
         WHERE node_id = $1 AND attempt_id = 'patt_adj_1'",
    )
    .bind(&node_id)
    .bind(adjudicated)
    .execute(&pool)
    .await
    .expect("restore the original verdict timestamp");

    // The node applies it at its next handshake: the attempt is reconciled
    // locally, and the row closes `adjudicated` naming the admission.
    node.reconcile().await.expect("second reconcile");
    assert!(
        node.journal()
            .ambiguous_attempts()
            .await
            .unwrap()
            .is_empty(),
        "the attempt left outcome_unknown"
    );
    // The verdict LANDS AS ITSELF, with the admission as its evidence — not
    // flattened to `reconciled` (`SIGNOFF-REPAIR.4.4.1`): an operator who
    // ruled `failed_known` must find `failed_known` in the journal.
    let history = node.journal().attempt_history("patt_adj_1").await.unwrap();
    assert_eq!(
        history.last().unwrap().to_status,
        "failed_known",
        "the operator's verdict lands as the verdict: {history:?}"
    );
    let attempts = node.journal().attempts_for_operation(&op).await.unwrap();
    let evidence = attempts[0].evidence.clone().unwrap_or_default();
    assert!(
        evidence.contains(&receipt),
        "the journal's evidence names the admission: {evidence}"
    );
    let closed: (Option<String>, Option<String>) = sqlx::query_as(
        "SELECT closure, closure_evidence FROM node_ambiguous_attempts \
         WHERE node_id = $1 AND attempt_id = 'patt_adj_1'",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("the row");
    assert_eq!(closed.0.as_deref(), Some("adjudicated"));
    assert!(
        closed
            .1
            .as_deref()
            .unwrap_or("")
            .starts_with(&format!("operator adjudication {receipt}")),
        "the evidence names the admission: {closed:?}"
    );
    server.crash();
}

/// Ambiguity reconciliation, positive case: the server DOES hold a receipt for the
/// operation (its event arrived before the crash), so the directive is `adjudicated` —
/// the node marks the attempt `reconciled`. The pending-operation exchange is
/// load-bearing here too: the server reports the event as known, so the node marks it
/// acknowledged locally instead of re-sending it.
#[tokio::test]
async fn ambiguous_attempt_with_server_receipt_is_adjudicated_and_events_dedupe() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000006".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let fixture = journal_fixture("ambiguous-adjudicated");
    let journal_path = fixture.join("node.db");
    let (op, event_id) = {
        let journal = Journal::open(&journal_path).await.unwrap();
        let payload = json!({ "operation": "contribute" });
        journal
            .record_command(
                &reasonbraid_node::CommandInput {
                    command_id: "cmd_amb_2",
                    tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                    thread_id: "thr_00000000-0000-7000-8000-000000000000",
                    payload: &payload,
                    authz_ref: None,
                    policy_digest: None,
                    decided_at: None,
                    revocation_epoch: None,
                    server_cursor: "1",
                },
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        let op = journal
            .ensure_operation("cmd_amb_2", UtcTimestamp::now())
            .await
            .unwrap()
            .operation_id;
        journal
            .prepare_attempt("patt_amb_2", &op, UtcTimestamp::now())
            .await
            .unwrap();
        journal
            .record_dispatch("patt_amb_2", None, UtcTimestamp::now())
            .await
            .unwrap();
        // The event WAS emitted and the server accepted it (receipt below) — but the
        // node crashed before journaling the acknowledgement.
        // The event is the attempt's own result — the only receipt that
        // adjudicates it (`SIGNOFF-REPAIR.4.4.1`).
        let event_id = "evt_amb_2".to_string();
        let result = json!({ "kind": "work_result", "command_id": "cmd_amb_2",
                             "attempt_id": "patt_amb_2", "content": "the answer" });
        journal
            .record_outgoing_event(&event_id, &op, &result, UtcTimestamp::now())
            .await
            .unwrap();
        (op, event_id)
    };
    state
        .record_event(
            &node_id,
            &event_id,
            &op,
            &json!({ "kind": "work_result", "command_id": "cmd_amb_2",
                     "attempt_id": "patt_amb_2", "content": "the answer" }),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();

    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.expect("reconcile");

    // The directive landed: the attempt is reconciled, the ambiguity is closed.
    assert!(node
        .journal()
        .ambiguous_attempts()
        .await
        .unwrap()
        .is_empty());
    let history = node.journal().attempt_history("patt_amb_2").await.unwrap();
    assert_eq!(history.last().unwrap().to_status, "reconciled");

    // The pending event was reported as KNOWN by the handshake (the pending-operation
    // exchange), so the node marked it acknowledged locally instead of re-sending —
    // the server still holds exactly one receipt.
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let receipts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM node_events WHERE event_id = $1")
        .bind(&event_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(receipts, 1, "the known event was not re-sent");
    server.crash();
}

/// Journal one command whose attempt crossed the dispatch boundary and never
/// recorded a result — what a crash leaves behind, and what the next
/// `reconcile` reports as ambiguous. Returns the attempt's operation id.
async fn journal_dispatched_attempt(
    journal: &Journal,
    command_id: &str,
    attempt_id: &str,
) -> String {
    let payload = json!({ "operation": "contribute" });
    journal
        .record_command(
            &reasonbraid_node::CommandInput {
                command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: None,
                policy_digest: None,
                decided_at: None,
                revocation_epoch: None,
                server_cursor: "1",
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let op = journal
        .ensure_operation(command_id, UtcTimestamp::now())
        .await
        .unwrap()
        .operation_id;
    journal
        .prepare_attempt(attempt_id, &op, UtcTimestamp::now())
        .await
        .unwrap();
    journal
        .record_dispatch(attempt_id, None, UtcTimestamp::now())
        .await
        .unwrap();
    op
}

/// GET the ambiguous-attempt list as `principal` for `tenant`.
async fn ambiguous_list(
    client: &reqwest::Client,
    base: &str,
    principal: &str,
    tenant: &str,
) -> (u16, bool, Value) {
    let response = client
        .get(format!(
            "{base}/v1/admin/nodes/ambiguous-attempts?tenant_id={tenant}"
        ))
        .header(PRINCIPAL_HEADER, principal)
        .send()
        .await
        .expect("ambiguous-attempt request");
    let status = response.status().as_u16();
    let receipt = response
        .headers()
        .contains_key("x-reasonbraid-authorization");
    (status, receipt, response.json().await.unwrap())
}

/// THE `SIGNOFF-REPAIR.4.6.1.1` acceptance: §18.5's *ambiguous attempts and
/// safe resolution actions* are listed from what the handshakes actually
/// decided, and each way an attempt stops being ambiguous closes its row.
///
/// The defect: the handshake decided `needs_adjudication` and returned it to
/// the node ALONE. No route could list it, because nothing stored it.
///
/// Nothing here is asserted on a constructed value: every row is produced by a
/// real node's `reconcile` over the real channel, and each closure by the
/// state change that causes it — a receipt the server comes to hold, and a
/// proof the node's journal records.
#[tokio::test]
async fn the_operator_lists_open_ambiguous_attempts_and_each_closure_ends_one() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();

    let (tenant_a, admin_a) = bootstrap_admin(&client, &base).await;
    let (tenant_b, admin_b) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000000a9".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant_a, &node_id).await;

    // Two attempts a crash left ambiguous; the server holds a receipt for neither.
    let fixture = journal_fixture("ambiguous-listed");
    let journal_path = fixture.join("node.db");
    let (op_1, _op_2) = {
        let journal = Journal::open(&journal_path).await.unwrap();
        (
            journal_dispatched_attempt(&journal, "cmd_amb_l1", "patt_amb_l1").await,
            journal_dispatched_attempt(&journal, "cmd_amb_l2", "patt_amb_l2").await,
        )
    };
    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();

    // (1) The FIRST handshake opens both — this is the arm that was red.
    node.reconcile().await.expect("first reconcile");
    let (status, receipt, listed) = ambiguous_list(&client, &base, &admin_a, &tenant_a).await;
    assert_eq!(status, 200, "{listed}");
    assert!(receipt, "the admission receipt rides the response");
    let attempts = listed["attempts"].as_array().expect("the attempt list");
    assert_eq!(
        attempts.len(),
        2,
        "both ambiguous attempts are listed: {listed}"
    );
    let first = attempts
        .iter()
        .find(|a| a["attempt_id"] == json!("patt_amb_l1"))
        .expect("the first attempt is listed");
    assert_eq!(first["node_id"], json!(node_id));
    assert_eq!(first["operation_id"], json!(op_1));
    assert_eq!(first["report_count"], json!(1));
    assert!(
        first["reason"]
            .as_str()
            .unwrap()
            .contains("no server receipt"),
        "the reason is the directive the node was given: {first}"
    );
    let first_reported = first["first_reported_at"].clone();
    let actions: Vec<&str> = listed["safe_actions"]
        .as_array()
        .expect("the safe actions")
        .iter()
        .map(|a| a["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        [
            "provider_status_lookup",
            "reask_with_allow_possible_duplicate",
            "close_with_unresolved_register",
            "adjudicate"
        ]
    );
    assert!(listed["never"].as_str().unwrap().contains("charge twice"));
    // Every action says whether it can be taken TODAY (`SIGNOFF-REPAIR.4.4.7.1`):
    // the re-ask was advertised for commits while nothing could set its flag.
    for action in listed["safe_actions"].as_array().unwrap() {
        let name = action["action"].as_str().unwrap();
        let available = action["available"]
            .as_bool()
            .unwrap_or_else(|| panic!("`{name}` states its availability: {action}"));
        // Every one exists since `SIGNOFF-REPAIR.4.4.7.2`: the re-ask is the
        // tenant administrator's possible-duplicate replay.
        assert!(available, "`{name}` exists and can be taken: {action}");
        assert!(action.get("unavailable_because").is_none(), "{action}");
        if name == "reask_with_allow_possible_duplicate" {
            assert_eq!(action["who"], "the tenant's administrator", "{action}");
            assert!(
                action["effect"]
                    .as_str()
                    .is_some_and(|e| e.contains("POST /v1/nodes/replay")
                        && e.contains("allow_possible_duplicate")),
                "the action names the verb that takes it: {action}"
            );
        }
    }

    // (2) The tenant boundary: another tenant's administrator sees none of it
    // in its own tenant, and is refused this one's.
    let (status, _, foreign) = ambiguous_list(&client, &base, &admin_b, &tenant_b).await;
    assert_eq!(status, 200, "{foreign}");
    assert_eq!(foreign["attempts"], json!([]), "no foreign node's attempts");
    let (status, receipt, _) = ambiguous_list(&client, &base, &admin_b, &tenant_a).await;
    assert_eq!(status, 403, "another tenant's administrator is refused");
    assert!(receipt, "the refusal is audited too");

    // (3) A second report of a still-open attempt refreshes it, and does not
    // restart it: the count moves, the first instant does not.
    node.reconcile().await.expect("second reconcile");
    let (_, _, listed) = ambiguous_list(&client, &base, &admin_a, &tenant_a).await;
    let first = listed["attempts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["attempt_id"] == json!("patt_amb_l1"))
        .expect("still listed")
        .clone();
    assert_eq!(first["report_count"], json!(2), "{first}");
    assert_eq!(first["first_reported_at"], first_reported);

    // (4) Both closures, each by the change that causes it. The server comes
    // to hold a receipt for the first attempt's operation; the node's journal
    // records a proof for the second, so it stops reporting it.
    state
        .record_event(
            &node_id,
            "evt_amb_l1",
            &op_1,
            &json!({ "kind": "work_result", "command_id": "cmd_amb_l1",
                     "attempt_id": "patt_amb_l1", "content": "the answer" }),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    node.journal()
        .prove_result(
            "patt_amb_l2",
            reasonbraid_node::ProvenStatus::FailedKnown,
            None,
            None,
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    node.reconcile().await.expect("third reconcile");

    let (status, _, listed) = ambiguous_list(&client, &base, &admin_a, &tenant_a).await;
    assert_eq!(status, 200);
    assert_eq!(listed["attempts"], json!([]), "nothing is open: {listed}");
    let closures: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT attempt_id, closure, closure_evidence FROM node_ambiguous_attempts \
         WHERE node_id = $1 ORDER BY attempt_id",
    )
    .bind(&node_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(closures.len(), 2, "closed rows are kept: {closures:?}");
    assert_eq!(closures[0].0, "patt_amb_l1");
    assert_eq!(closures[0].1.as_deref(), Some("adjudicated"));
    assert!(
        closures[0]
            .2
            .as_deref()
            .is_some_and(|e| e.contains("evt_amb_l1")),
        "the receipt is the evidence: {closures:?}"
    );
    assert_eq!(closures[1].0, "patt_amb_l2");
    assert_eq!(closures[1].1.as_deref(), Some("resolved_by_node"));
    assert_eq!(closures[1].2, None);
    server.crash();
}

/// §17.4 step 5: pending results are re-emitted with their ORIGINAL ids after a crash —
/// the server ends up with exactly one receipt carrying the node-assigned event id.
#[tokio::test]
async fn pending_events_are_reemitted_with_their_original_ids() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000007".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let fixture = journal_fixture("reemit");
    let journal_path = fixture.join("node.db");
    let op = {
        let journal = Journal::open(&journal_path).await.unwrap();
        let payload = json!({ "operation": "contribute" });
        journal
            .record_command(
                &reasonbraid_node::CommandInput {
                    command_id: "cmd_reemit",
                    tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                    thread_id: "thr_00000000-0000-7000-8000-000000000000",
                    payload: &payload,
                    authz_ref: None,
                    policy_digest: None,
                    decided_at: None,
                    revocation_epoch: None,
                    server_cursor: "1",
                },
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        journal
            .ensure_operation("cmd_reemit", UtcTimestamp::now())
            .await
            .unwrap()
            .operation_id
    };
    // A pending event the node never got to send (crash before send).
    {
        let journal = Journal::open(&journal_path).await.unwrap();
        journal
            .record_outgoing_event(
                "evt_reemit",
                &op,
                &json!({ "event_type": "contribution.ready", "original": true }),
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
    }

    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.expect("reconcile");

    let (event_id,): (String,) =
        sqlx::query_as("SELECT event_id FROM node_events WHERE operation_id = $1")
            .bind(&op)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(event_id, "evt_reemit", "the ORIGINAL id, not a new one");
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    server.crash();
}

/// Server restart (a WP3 exercise): the inbox is durable, so a node that reconciled
/// against one server process resumes against a fresh one from its recorded cursor and
/// receives exactly the tail.
#[tokio::test]
async fn server_restart_preserves_the_inbox_and_resume() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let node_id = "nod_00000000-0000-7000-8000-000000000008".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let fixture = journal_fixture("restart");
    let journal_path = fixture.join("node.db");
    {
        let server = TestServer::start(&pool).await;
        for i in 1..=2 {
            enqueue(&state, &node_id, &format!("cmd_rst_{i}")).await;
        }
        let node = Node::open(
            &journal_path,
            server.base_url(),
            node_id.clone(),
            cert_der.clone(),
            key_from_der(&key_der),
        )
        .await
        .unwrap();
        node.reconcile().await.unwrap();
        server.crash(); // the server process dies
    }

    // The node's next reconcile fails (nothing listening) — not schedulable.
    let dead = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_url = format!("http://{}", dead.local_addr().unwrap());
    drop(dead);
    let node = Node::open(
        &journal_path,
        dead_url,
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    assert!(node.reconcile().await.is_err());
    assert_ne!(node.state().await, NodeState::Schedulable);

    // A NEW server process, the SAME durable PostgreSQL: resume from the recorded cursor.
    let server = TestServer::start(&pool).await;
    for i in 3..=4 {
        enqueue(&state, &node_id, &format!("cmd_rst_{i}")).await;
    }
    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile()
        .await
        .expect("resume against the restarted server");

    let counts = node.journal().counts().await.unwrap();
    assert_eq!(counts.commands, 4, "the durable inbox survived the restart");
    assert_eq!(counts.operations, 4);
    assert_eq!(node.journal().last_acked_cursor().await.unwrap(), 4);
    assert_eq!(acked_rows(&pool, &node_id).await, 4);
    server.crash();
}

/// Cursor rewind beyond the server's ledger (a journal-lost-class anomaly, §11.4): the
/// server REFUSES the handshake with a typed error and the node stays NOT schedulable —
/// it never silently re-bases on a ledger it cannot reproduce.
#[tokio::test]
async fn reporting_a_cursor_ahead_of_the_server_ledger_is_refused() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000009".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    enqueue(&state, &node_id, "cmd_ahead_1").await;
    enqueue(&state, &node_id, "cmd_ahead_2").await;

    let fixture = journal_fixture("ahead");
    let node = Node::open(
        fixture.join("node.db"),
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    // The node claims to hold cursor 99 — this server's ledger only goes to 2.
    node.journal().set_last_acked_cursor(99).await.unwrap();

    let err = node.reconcile().await.unwrap_err();
    assert!(err.to_string().contains("ahead"), "got: {err}");
    assert_ne!(node.state().await, NodeState::Schedulable);
    assert_eq!(node.journal().counts().await.unwrap().commands, 0);
    assert_eq!(
        acked_rows(&pool, &node_id).await,
        0,
        "nothing was acknowledged"
    );
    server.crash();
}

/// The live delivery path: a schedulable node polls the tail after its cursor (the
/// channel's poll endpoint serves the same replay logic as the handshake).
#[tokio::test]
async fn poll_returns_the_tail_after_a_cursor() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000010".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    for i in 1..=3 {
        enqueue(&state, &node_id, &format!("cmd_poll_{i}")).await;
    }
    let fixture = journal_fixture("poll");
    let node = Node::open(
        fixture.join("node.db"),
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.unwrap();

    for i in 4..=5 {
        enqueue(&state, &node_id, &format!("cmd_poll_{i}")).await;
    }
    // A fresh client must authenticate (handshake → lease + fencing token) before
    // polling; the handshake itself rotates the lease, fencing the node's earlier
    // token — which is exactly the fencing contract (the worker's channel is the
    // one `reconcile` authenticated, and it shares the token with `node`).
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("handshake");
    let tail = channel.poll(3).await.expect("poll");

    assert_eq!(tail.current_cursor, 5);
    assert_eq!(tail.commands.len(), 2);
    assert_eq!(tail.commands[0].cursor, 4);
    assert_eq!(tail.commands[1].cursor, 5);
    assert!(tail
        .commands
        .iter()
        .all(|command| command.decided_at.is_none()));
    server.crash();
}

/// `SIGNOFF-REPAIR.5.3.5.3.2`/`.5.3.6` — the handshake and the poll carry the
/// CURRENT revocation epoch of every tenant the node may act for NOW: its own,
/// and each tenant with an identity bound to it. A row of another tenant that
/// merely sits in the inbox, with no identity bound here, earns that tenant no
/// entry — REPAIR-0449 sent every tenant in the inbox, which kept a departed
/// tenant's epoch alive on the node; the bound case is the origin-binding
/// control's (`profiles.rs`). A bump moves the served tenant's entry.
#[tokio::test]
async fn the_handshake_and_poll_carry_the_epochs_of_the_tenants_the_node_serves() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000011".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;
    let own = "ten_00000000-0000-7000-8000-000000000000";
    let other = "ten_00000000-0000-7000-8000-0000000000e2";
    sqlx::query(
        "INSERT INTO tenants (tenant_id, revocation_epoch) VALUES ($1, 4) \
         ON CONFLICT (tenant_id) DO UPDATE SET revocation_epoch = 4",
    )
    .bind(other)
    .execute(&pool)
    .await
    .expect("the other tenant");
    state
        .enqueue(
            &node_id,
            "cmd_epochs_other",
            other,
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": "cmd_epochs_other" }),
        )
        .await
        .expect("enqueue the other tenant's command");
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let handshake = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("handshake");
    let own_epoch = tenant_epoch(&pool, own).await;
    assert_eq!(
        handshake.revocation_epochs,
        std::collections::BTreeMap::from([(own.to_string(), own_epoch)]),
        "an unbound tenant's inbox row earns it no epoch on this node"
    );
    assert!(
        handshake.replay.iter().all(|c| c.tenant_id == own),
        "nor is its row offered: {:?}",
        handshake
            .replay
            .iter()
            .map(|c| &c.tenant_id)
            .collect::<Vec<_>>()
    );

    sqlx::query("UPDATE tenants SET revocation_epoch = revocation_epoch + 1 WHERE tenant_id = $1")
        .bind(own)
        .execute(&pool)
        .await
        .expect("bump the node's own tenant");
    let tail = channel.poll(0).await.expect("poll");
    assert_eq!(
        tail.revocation_epochs,
        std::collections::BTreeMap::from([(own.to_string(), own_epoch + 1)]),
        "the poll moves the served tenant's epoch"
    );
    // The shared fixture tenant goes back as it was found.
    sqlx::query("UPDATE tenants SET revocation_epoch = revocation_epoch - 1 WHERE tenant_id = $1")
        .bind(own)
        .execute(&pool)
        .await
        .expect("restore the node's own tenant");
    server.crash();
}

/// The handshake wire contract is versioned and `deny_unknown_fields`-strict: a future
/// version and a forged field are rejected, never silently accepted.
#[tokio::test]
async fn handshake_rejects_version_mismatch_and_unknown_fields() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();

    let bad_version = client
        .post(format!("{}/v1/nodes/handshake", server.base_url()))
        .json(&json!({
            "channel_version": 999,
            "node_id": "nod_00000000-0000-7000-8000-000000000011",
            "last_acked_cursor": 0,
            "pending_operations": [],
            "ambiguous_attempts": [],
            "cert_der": "00",
            "proof_signature": "00",
            "nonce": reasonbraid_node::fresh_proof_nonce()
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_version.status().as_u16(), 400);
    let body: Value = bad_version.json().await.unwrap();
    assert_eq!(body["code"], "protocol_incompatible");

    let forged = client
        .post(format!("{}/v1/nodes/handshake", server.base_url()))
        .json(&json!({
            "channel_version": 1,
            "node_id": "nod_00000000-0000-7000-8000-000000000011",
            "last_acked_cursor": 0,
            "pending_operations": [],
            "ambiguous_attempts": [],
            "tenant_id": "forged"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        forged.status().as_u16(),
        422,
        "a forged authoritative field is rejected"
    );
    server.crash();
}

/// Version 8's schema for `message`, generated from preserved authored contracts.
fn frozen_version_8(message: &str) -> Value {
    let (_, schema) = channel_8_schema_source::schemas()
        .into_iter()
        .find(|(name, _)| *name == message)
        .unwrap_or_else(|| panic!("no version-8 schema source for `{message}`"));
    serde_json::to_value(schema).unwrap()
}

/// `answer` holds exactly the vocabulary of `message`'s frozen version-8 schema:
/// every field it carries is one the schema names, every field the schema
/// requires is there, and a versioned answer says version 8. A version-8 node
/// refuses an unknown field, so the first is what keeps it served.
fn assert_answered_in_version_8(message: &str, answer: &Value) {
    let schema = frozen_version_8(message);
    let named: Vec<&str> = schema["properties"]
        .as_object()
        .expect("the schema names its fields")
        .keys()
        .map(String::as_str)
        .collect();
    let carried = answer.as_object().expect("an answer is an object");
    for field in carried.keys() {
        assert!(
            named.contains(&field.as_str()),
            "`{message}` carries `{field}`, which version 8 does not name: {answer}"
        );
    }
    for required in schema["required"].as_array().into_iter().flatten() {
        let required = required.as_str().unwrap();
        assert!(
            carried.contains_key(required),
            "`{message}` lacks version 8's required `{required}`: {answer}"
        );
    }
    if named.contains(&"channel_version") {
        assert_eq!(answer["channel_version"], json!(PREVIOUS_CHANNEL_VERSION));
    }
}

/// `PHASE-8.6.4.4` (ADR-036 §4): a server at channel version 9 serves a version-8
/// node unchanged. Every exchange is built by hand, as a node written from the
/// version-8 schemas builds it — handshake, rotation, poll, a result, an ack and a
/// heartbeat — and each answer holds only the fields version 8's frozen schema
/// names. Both served versions keep `extensions`, validated and stored
/// nowhere; version 8's handshake states the range, and a version outside it is
/// refused with the range named.
#[tokio::test]
async fn the_channel_serves_one_version_back() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000641".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;
    let key = key_from_der(&key_der);
    let cert_hex = reasonbraid_server::ca::to_hex(&cert_der);
    enqueue(&state, &node_id, "cmd_window").await;

    let post = |route: &'static str, body: Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            let response = client
                .post(format!("{base}/v1/nodes/{route}"))
                .json(&body)
                .send()
                .await
                .expect("the channel answers");
            (
                response.status().as_u16(),
                response.json::<Value>().await.expect("a JSON answer"),
            )
        }
    };
    let handshake = |version: u32, extensions: Option<Value>| {
        let nonce = reasonbraid_node::fresh_proof_nonce();
        let proof =
            reasonbraid_node::compute_cert_proof(&key, version, &node_id, 0, &[], &[], &nonce);
        let mut body = json!({
            "channel_version": version,
            "node_id": node_id,
            "last_acked_cursor": 0,
            "pending_operations": [],
            "ambiguous_attempts": [],
            "cert_der": cert_hex,
            "proof_signature": proof,
            "nonce": nonce,
        });
        if let Some(extensions) = extensions {
            body["extensions"] = extensions;
        }
        body
    };

    // ── Version 8, by hand.
    let (status, shook) = post("handshake", handshake(PREVIOUS_CHANNEL_VERSION, None)).await;
    assert_eq!(status, 200, "a version-8 handshake is served: {shook}");
    assert_answered_in_version_8("handshake-response", &shook);
    assert_eq!(shook["replay"].as_array().map(Vec::len), Some(1), "{shook}");
    let token = shook["fencing_token"].clone();
    let epoch = shook["lease_epoch"].clone();
    let fenced = |extra: Value| {
        let mut body = json!({
            "channel_version": PREVIOUS_CHANNEL_VERSION,
            "node_id": node_id,
            "fencing_token": token,
            "lease_epoch": epoch,
        });
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        body
    };

    let (status, polled) = post("poll", fenced(json!({ "after_cursor": 0 }))).await;
    assert_eq!(status, 200, "a version-8 poll is served: {polled}");
    assert_answered_in_version_8("poll-response", &polled);

    let (status, receipt) = post(
        "events",
        fenced(json!({
            "event_id": "evt_window_5",
            "operation_id": "op_window_5",
            "payload": { "event_type": "ready" },
        })),
    )
    .await;
    assert_eq!(status, 200, "a version-8 result is served: {receipt}");
    assert_answered_in_version_8("events-receipt", &receipt);
    assert_eq!(receipt["accepted"], json!(true));

    let (status, acked) = post("ack", fenced(json!({ "ack_cursor": 1 }))).await;
    assert_eq!(status, 200, "a version-8 ack is served: {acked}");
    assert_answered_in_version_8("ack-response", &acked);

    let (status, beat) = post("heartbeat", fenced(json!({}))).await;
    assert_eq!(status, 200, "a version-8 heartbeat is served: {beat}");
    assert_answered_in_version_8("heartbeat-response", &beat);

    let rotate_nonce = reasonbraid_node::fresh_proof_nonce();
    let (status, rotated) = post(
        "rotate",
        json!({
            "channel_version": PREVIOUS_CHANNEL_VERSION,
            "node_id": node_id,
            "cert_der": cert_hex,
            "proof_signature": reasonbraid_node::compute_rotate_proof(
                &key,
                PREVIOUS_CHANNEL_VERSION,
                &node_id,
                &cert_hex,
                &rotate_nonce,
            ),
            "nonce": rotate_nonce,
        }),
    )
    .await;
    assert_eq!(status, 200, "a version-8 rotation is served: {rotated}");
    assert_answered_in_version_8("rotate-response", &rotated);

    // Both served versions keep the extension slot introduced in6.
    let (status, with_slot) = post(
        "heartbeat",
        fenced(json!({"extensions":{"acme.trace":"t-6"}})),
    )
    .await;
    assert_eq!(status, 200, "{with_slot}");
    assert_answered_in_version_8("heartbeat-response", &with_slot);
    let (status, with_slot) = post(
        "handshake",
        handshake(PREVIOUS_CHANNEL_VERSION, Some(json!({"acme.trace":"t-6"}))),
    )
    .await;
    assert_eq!(status, 200, "{with_slot}");
    assert_answered_in_version_8("handshake-response", &with_slot);
    assert_eq!(
        with_slot["serves"],
        json!({"min":PREVIOUS_CHANNEL_VERSION,"max":CHANNEL_VERSION})
    );

    // ── Version 9: the range stated, a valid slot served and stored nowhere.
    let (status, shook) = post(
        "handshake",
        handshake(CHANNEL_VERSION, Some(json!({ "acme.trace": "t-6" }))),
    )
    .await;
    assert_eq!(status, 200, "a version-9 handshake with a slot: {shook}");
    assert_eq!(shook["channel_version"], json!(CHANNEL_VERSION));
    assert_eq!(
        shook["serves"],
        json!({ "min": PREVIOUS_CHANNEL_VERSION, "max": CHANNEL_VERSION })
    );
    let (status, receipt) = post(
        "events",
        json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "event_id": "evt_window_6",
            "operation_id": "op_window_6",
            "payload": { "event_type": "ready" },
            "fencing_token": shook["fencing_token"],
            "lease_epoch": shook["lease_epoch"],
            "extensions": { "acme.trace": "t-6" },
        }),
    )
    .await;
    assert_eq!(status, 200, "a version-9 result with a slot: {receipt}");
    assert_eq!(receipt["channel_version"], json!(CHANNEL_VERSION));
    let stored: String =
        sqlx::query_scalar("SELECT payload::text FROM node_events WHERE event_id = 'evt_window_6'")
            .fetch_one(&pool)
            .await
            .expect("the receipt is stored");
    assert!(
        !stored.contains("acme.trace"),
        "an extension no registry preserves is not stored: {stored}"
    );
    let (status, refused) = post(
        "heartbeat",
        json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "fencing_token": shook["fencing_token"],
            "lease_epoch": shook["lease_epoch"],
            "extensions": { "Trace": 1 },
        }),
    )
    .await;
    assert_eq!(status, 400, "a malformed slot: {refused}");
    assert_eq!(refused["code"], json!("invalid_extensions"));

    // ── Outside the window: refused, the range named.
    for outside in [PREVIOUS_CHANNEL_VERSION - 1, CHANNEL_VERSION + 1] {
        let (status, refused) = post("handshake", handshake(outside, None)).await;
        assert_eq!(status, 400, "{refused}");
        assert_eq!(refused["code"], json!("protocol_incompatible"));
        let message = refused["message"].as_str().unwrap();
        assert!(
            message.ends_with(&format!(
                "serves {{\"min\": {PREVIOUS_CHANNEL_VERSION}, \"max\": {CHANNEL_VERSION}}}"
            )),
            "the refusal names the range: {message}"
        );
    }
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}

/// The pending-operation exchange is load-bearing: when the server reports an event as
/// already held (`known_events`), the node marks it acknowledged locally and does NOT
/// re-send it — while events the server never got are re-emitted with their original
/// ids. Both end acknowledged in the journal; the server holds exactly one receipt each.
#[tokio::test]
async fn server_known_events_skip_reemission_of_already_delivered_results() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000011".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let fixture = journal_fixture("known-events");
    let journal_path = fixture.join("node.db");
    let (op_known, _op_new) = {
        let journal = Journal::open(&journal_path).await.unwrap();
        let payload = json!({ "operation": "contribute" });
        journal
            .record_command(
                &reasonbraid_node::CommandInput {
                    command_id: "cmd_known",
                    tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                    thread_id: "thr_00000000-0000-7000-8000-000000000000",
                    payload: &payload,
                    authz_ref: None,
                    policy_digest: None,
                    decided_at: None,
                    revocation_epoch: None,
                    server_cursor: "1",
                },
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        let op_known = journal
            .ensure_operation("cmd_known", UtcTimestamp::now())
            .await
            .unwrap()
            .operation_id;
        journal
            .record_command(
                &reasonbraid_node::CommandInput {
                    command_id: "cmd_new",
                    tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                    thread_id: "thr_00000000-0000-7000-8000-000000000000",
                    payload: &payload,
                    authz_ref: None,
                    policy_digest: None,
                    decided_at: None,
                    revocation_epoch: None,
                    server_cursor: "1",
                },
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        let op_new = journal
            .ensure_operation("cmd_new", UtcTimestamp::now())
            .await
            .unwrap()
            .operation_id;
        journal
            .record_outgoing_event(
                "evt_known",
                &op_known,
                &json!({ "event_type": "ready" }),
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        journal
            .record_outgoing_event(
                "evt_new",
                &op_new,
                &json!({ "event_type": "ready" }),
                UtcTimestamp::now(),
            )
            .await
            .unwrap();
        (op_known, op_new)
    };
    // The server already holds evt_known (its receipt survived; the node's ack did not).
    state
        .record_event(
            &node_id,
            "evt_known",
            &op_known,
            &json!({ "event_type": "ready" }),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();

    let node = Node::open(
        &journal_path,
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.expect("reconcile");

    let known_receipts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM node_events WHERE event_id = 'evt_known'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(known_receipts, 1, "the known event was NOT re-sent");
    let new_receipts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM node_events WHERE event_id = 'evt_new'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(new_receipts, 1, "the unknown event WAS re-emitted");
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    server.crash();
}

/// Server-side event dedupe: a node emitting the same event id twice (transport
/// retry) produces exactly ONE receipt — the second submission is a duplicate.
#[tokio::test]
async fn duplicate_event_emission_dedupes_server_side() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000012".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    enqueue(&state, &node_id, "cmd_dedupe").await;
    let fixture = journal_fixture("event-dedupe");
    let node = Node::open(
        fixture.join("node.db"),
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    )
    .await
    .unwrap();
    node.reconcile().await.unwrap();
    let op = node.journal().operation_ids().await.unwrap().remove(0);

    node.emit_event(
        &op,
        "evt_dedupe",
        &json!({ "event_type": "ready", "take": 1 }),
    )
    .await
    .unwrap();
    // A transport-level retry of the SAME emission (same id, same effect).
    node.emit_event(
        &op,
        "evt_dedupe",
        &json!({ "event_type": "ready", "take": 1 }),
    )
    .await
    .unwrap();

    let receipts: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM node_events WHERE event_id = 'evt_dedupe'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(receipts, 1, "two emissions, one receipt");
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    server.crash();
}

// ── The `.1.2.2` authenticated contract ─────────────────────────────────────────

/// THE `.1.2.2` acceptance: a handshake without a valid key-proof is refused —
/// a missing field is a malformed request (422 at the strict wire boundary), a
/// wrong proof and an unenrolled node fail IDENTICALLY (`401 unauthorized`, no
/// existence leak), and no ledger fact is readable without an authenticated
/// handshake.
#[tokio::test]
async fn handshake_without_a_valid_certificate_proof_is_refused() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000101".to_string();
    let _ = seed_node(&pool, &node_id).await;

    let handshake = |proof_signature: Option<String>| {
        let client = client.clone();
        let node_id = node_id.clone();
        let base = server.base_url();
        async move {
            let mut body = json!({
                "channel_version": CHANNEL_VERSION,
                "node_id": node_id,
                "last_acked_cursor": 0,
                "pending_operations": [],
                "ambiguous_attempts": [],
            });
            if let Some(proof) = proof_signature {
                body["cert_der"] = json!("00");
                body["proof_signature"] = json!(proof);
                // `SIGNOFF-REPAIR.4.2.2`: the nonce is a credential-bearing field
                // like the two above, so a request that OMITS it is malformed at
                // the strict boundary (422) rather than refused at the ladder.
                // This fixture is about the LADDER, so it sends one.
                body["nonce"] = json!(reasonbraid_node::fresh_proof_nonce());
            }
            client
                .post(format!("{base}/v1/nodes/handshake"))
                .json(&body)
                .send()
                .await
                .unwrap()
        }
    };

    // No proof at all: a MISSING field is a malformed request — the strict wire
    // boundary refuses it before the handler runs (422).
    let missing = handshake(None).await;
    assert_eq!(
        missing.status().as_u16(),
        422,
        "a missing proof is malformed"
    );
    // A structurally valid but wrong proof (a signature over nothing relevant):
    // the handler.s chain/status/signature ladder refuses it 401, identically to
    // an unenrolled node.
    let wrong = handshake(Some(
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
    ))
    .await;
    assert_eq!(wrong.status().as_u16(), 401, "a wrong proof is refused");
    let body: Value = wrong.json().await.unwrap();
    assert_eq!(body["code"], "unauthorized");
    assert_eq!(
        body["message"],
        "the handshake certificate proof was refused"
    );

    // An unenrolled node fails the same way (no existence leak).
    let stranger = client
        .post(format!("{}/v1/nodes/handshake", server.base_url()))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": "nod_00000000-0000-7000-8000-0000000001ff",
            "last_acked_cursor": 0,
            "pending_operations": [],
            "ambiguous_attempts": [],
            "cert_der": "00",
            "proof_signature": "00",
            "nonce": reasonbraid_node::fresh_proof_nonce(),
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(stranger.status().as_u16(), 401);

    // Channel traffic without an authenticated handshake is refused too. A
    // request that OMITS the fencing token is malformed at the strict boundary
    // (422); a WRONG token reaches the lease check and is refused 401.
    let malformed = client
        .post(format!("{}/v1/nodes/events", server.base_url()))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "event_id": "evt_00000000-0000-7000-8000-000000000101",
            "operation_id": "op_00000000-0000-7000-8000-000000000101",
            "payload": { "kind": "some_signal" },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        malformed.status().as_u16(),
        422,
        "a missing token is malformed"
    );
    let unauthenticated = client
        .post(format!("{}/v1/nodes/events", server.base_url()))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "event_id": "evt_00000000-0000-7000-8000-000000000101",
            "operation_id": "op_00000000-0000-7000-8000-000000000101",
            "payload": { "kind": "some_signal" },
            "fencing_token": "fnc_not-the-live-token",
            "lease_epoch": 1,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(unauthenticated.status().as_u16(), 401);

    // Presence: the seeded node exists but holds no lease — observably offline.
    let presence = client
        .get(format!(
            "{}/v1/nodes/presence?node_id={node_id}",
            server.base_url()
        ))
        .header(PRINCIPAL_HEADER, SEED_READER)
        .send()
        .await
        .unwrap();
    assert_eq!(presence.status().as_u16(), 200);
    let p: Value = presence.json().await.unwrap();
    assert_eq!(p["online"], json!(false));
    assert_eq!(p["state"], json!("offline"), "the derived state: {p}");
    assert!(p["last_seen_at"].is_null() && p["lease_expires_at"].is_null());
    server.crash();
}

/// Heartbeats renew a LIVE lease: every renewal pushes the expiry forward and the
/// presence surface reflects it (`last_seen_at` advances, `online` stays true).
#[tokio::test]
async fn heartbeat_renews_the_lease_and_presence_shows_online() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000102".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;
    let before_handshake: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let handshake = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("handshake");
    let first_expiry = handshake.lease_expires_at;
    let (stored_expiry, after_handshake): (OffsetDateTime, OffsetDateTime) = sqlx::query_as(
        "SELECT lease_expires_at, clock_timestamp() FROM node_leases WHERE node_id = $1",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        first_expiry.unix_nanoseconds(),
        stored_expiry.unix_timestamp_nanos()
    );
    let handshake_time = handshake.server_time.unix_nanoseconds();
    assert!(
        (before_handshake.unix_timestamp_nanos()..=after_handshake.unix_timestamp_nanos())
            .contains(&handshake_time)
    );
    assert_eq!(handshake_time % 1_000, 0);

    let poll = channel
        .poll(handshake.current_cursor)
        .await
        .expect("poll with the current lease");
    let after_poll: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let poll_time = poll.server_time.unix_nanoseconds();
    assert!(
        (after_handshake.unix_timestamp_nanos()..=after_poll.unix_timestamp_nanos())
            .contains(&poll_time)
    );
    assert_eq!(poll_time % 1_000, 0);

    let presence = async || -> Value {
        client
            .get(format!(
                "{}/v1/nodes/presence?node_id={node_id}",
                server.base_url()
            ))
            .header(PRINCIPAL_HEADER, SEED_READER)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    };
    let p = presence().await;
    assert_eq!(
        p["online"],
        json!(true),
        "the handshake made the node online"
    );
    assert!(p["last_seen_at"].is_string());

    let renewal = channel.heartbeat().await.expect("heartbeat");
    assert_eq!(renewal.fencing_token, handshake.fencing_token);
    let (stored_seen, stored_renewal): (OffsetDateTime, OffsetDateTime) =
        sqlx::query_as("SELECT last_seen_at, lease_expires_at FROM node_leases WHERE node_id = $1")
            .bind(&node_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        renewal.lease_expires_at.unix_nanoseconds(),
        stored_renewal.unix_timestamp_nanos()
    );
    assert!(
        renewal.lease_expires_at >= first_expiry,
        "a heartbeat pushes the expiry forward"
    );
    let p = presence().await;
    assert_eq!(p["online"], json!(true), "presence stays online");
    for (field, stored) in [
        ("last_seen_at", stored_seen),
        ("lease_expires_at", stored_renewal),
    ] {
        let wire = p[field].as_str().expect("a stored presence timestamp");
        let expected = UtcTimestamp::from_unix_parts(stored.unix_timestamp(), stored.nanosecond())
            .expect("stored presence timestamp is in range");
        assert_eq!(wire, expected.to_rfc3339().replace("+00:00", "Z"));
    }
    assert_eq!(p["state"], json!("available"), "the derived state: {p}");

    // A second heartbeat renews again — and the lease is visible through the API.
    let first_seen = p["last_seen_at"].as_str().unwrap().to_string();
    let renewal2 = channel.heartbeat().await.expect("second heartbeat");
    assert!(renewal2.lease_expires_at >= renewal.lease_expires_at);
    let p = presence().await;
    assert!(
        p["last_seen_at"].as_str().unwrap() >= first_seen.as_str(),
        "last_seen_at advances with the renewal"
    );
    server.crash();
}

/// Signed protocol metadata belongs to the exact issued token/epoch, including
/// after a controlled older-style write leaves the metadata columns untouched.
#[tokio::test]
async fn signed_handshake_protocol_is_bound_to_original_lease_pair() {
    use sha2::{Digest, Sha256};

    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let state = NodeChannelState::new(
        pool.clone(),
        Arc::new(ensure_server_ca(&pool).await.unwrap()),
    );
    let node = "nod_00000000-0000-7000-8000-000000000145";
    let (cert, key) = seed_node(&pool, node).await;
    let (unknown_token, unknown_epoch, _) =
        state.issue_lease(node, UtcTimestamp::now()).await.unwrap();
    assert_eq!(
        state
            .lease_protocol_version(node, &unknown_token, unknown_epoch)
            .await
            .unwrap(),
        None,
        "unversioned issuance never borrows this binary's version"
    );
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node.to_owned(),
        cert.clone(),
        key_from_der(&key),
    );
    assert!(matches!(
        channel.handshake_channel_version(),
        Err(reasonbraid_node::ChannelError::NotAuthenticated)
    ));
    let handshake = async |version| {
        let response = channel
            .handshake(&reasonbraid_node::HandshakeRequest {
                channel_version: version,
                node_id: node.to_owned(),
                last_acked_cursor: 0,
                pending_operations: vec![],
                ambiguous_attempts: vec![],
                cert_der: String::new(),
                proof_signature: String::new(),
                nonce: String::new(),
                extensions: None,
            })
            .await
            .unwrap();
        assert_eq!(response.channel_version, version);
        assert_eq!(
            channel.handshake_channel_version().unwrap(),
            Some(version),
            "retain exact signed version, not peer max9"
        );
        let captured = channel.prepare_mailbox_exchange(
            reasonbraid_node::MailboxWireOperation::Claim {
                request_id: reasonbraid_core::RequestId::new(),
            },
            reasonbraid_core::TenantId::new(),
            reasonbraid_core::AgentRoleId::new(),
        );
        if version == 9 {
            let captured = captured.unwrap();
            assert_eq!(captured.handshake_channel_version_data(), Some(version));
            assert_eq!(captured.context_data().lease_epoch, response.lease_epoch);
        } else {
            assert!(matches!(
                captured,
                Err(reasonbraid_node::MailboxExchangeError::RequiresChannel9)
            ));
        }
        (response.fencing_token, response.lease_epoch)
    };
    let mut previous = (unknown_token, unknown_epoch);
    for version in [9, 8] {
        let current = handshake(version).await;
        assert_eq!(
            state
                .lease_protocol_version(node, &current.0, current.1)
                .await
                .unwrap(),
            Some(version)
        );
        assert_eq!(
            state
                .lease_protocol_version(node, &previous.0, previous.1)
                .await
                .unwrap(),
            None
        );
        let binding: (Option<i64>, Option<Vec<u8>>, Option<i64>) = sqlx::query_as(
            "SELECT handshake_channel_version,handshake_token_sha256,handshake_lease_epoch FROM node_leases WHERE node_id=$1",
        ).bind(node).fetch_one(&pool).await.unwrap();
        assert_eq!(
            binding,
            (
                Some(i64::from(version)),
                Some(Sha256::digest(current.0.as_bytes()).to_vec()),
                Some(current.1)
            )
        );
        previous = current;
    }
    let refused = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: 10,
            node_id: node.to_owned(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await;
    assert!(
        matches!(refused, Err(reasonbraid_node::ChannelError::Server { ref code, .. }) if code == "protocol_incompatible")
    );
    assert_eq!(
        channel.handshake_channel_version().unwrap(),
        Some(8),
        "refused10 cannot relabel original signed8 session"
    );
    assert_eq!(
        state
            .lease_protocol_version(node, &previous.0, previous.1)
            .await
            .unwrap(),
        Some(8)
    );
    // Controlled legacy-style writes, not execution of a historical binary.
    // Each original binding component is necessary even when the other matches.
    sqlx::query("UPDATE node_leases SET fencing_token='fnc_controlled_legacy' WHERE node_id=$1")
        .bind(node)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        state
            .lease_protocol_version(node, "fnc_controlled_legacy", previous.1)
            .await
            .unwrap(),
        None
    );
    let current = handshake(8).await;
    let changed_epoch: i64 = sqlx::query_scalar(
        "UPDATE node_leases SET lease_epoch=lease_epoch+1 WHERE node_id=$1 RETURNING lease_epoch",
    )
    .bind(node)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        state
            .lease_protocol_version(node, &current.0, changed_epoch)
            .await
            .unwrap(),
        None
    );
    let (token, epoch, _) = state.issue_lease(node, UtcTimestamp::now()).await.unwrap();
    assert_eq!(
        state
            .lease_protocol_version(node, &token, epoch)
            .await
            .unwrap(),
        None
    );
    let binding: (Option<i64>, Option<Vec<u8>>, Option<i64>) = sqlx::query_as(
        "SELECT handshake_channel_version,handshake_token_sha256,handshake_lease_epoch FROM node_leases WHERE node_id=$1",
    ).bind(node).fetch_one(&pool).await.unwrap();
    assert_eq!(binding, (None, None, None));
    let error = sqlx::query("UPDATE node_leases SET handshake_channel_version=8 WHERE node_id=$1")
        .bind(node)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    let current = handshake(9).await;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()-interval '1 second' WHERE node_id=$1")
        .bind(node).execute(&pool).await.unwrap();
    assert_eq!(
        state
            .lease_protocol_version(node, &current.0, current.1)
            .await
            .unwrap(),
        None
    );
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
    println!("signed lease protocol witness: actual9/8 proof and unchanged ordinary8 response types, Node exact signed-version retention (not peer max), refused10 preserves signed8, atomic original token SHA256/epoch metadata, unversioned unknown, token-only/epoch-only legacy-style drift and expiry refuse metadata, incomplete tuple check and joined HTTP server; capture9/old8 refusal, no provider or actual old-binary qualification");
}

/// The fencing contract: a second handshake rotates the lease — the OLD token is
/// fenced and every channel surface refuses it, while the new token works. A
/// stale process (one that missed the rotation) cannot write anything.
#[tokio::test]
async fn a_second_handshake_fences_the_previous_lease() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000103".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let handshake = async || -> (String, i64) {
        let channel = reasonbraid_node::NodeChannel::new(
            server.base_url(),
            node_id.clone(),
            cert_der.clone(),
            key_from_der(&key_der),
        );
        let hs = channel
            .handshake(&reasonbraid_node::HandshakeRequest {
                channel_version: reasonbraid_node::CHANNEL_VERSION,
                node_id: node_id.clone(),
                last_acked_cursor: 0,
                pending_operations: vec![],
                ambiguous_attempts: vec![],
                cert_der: String::new(),
                proof_signature: String::new(),
                nonce: String::new(),
                extensions: None,
            })
            .await
            .expect("handshake");
        (hs.fencing_token, hs.lease_epoch)
    };
    let (old_token, old_epoch) = handshake().await;
    let (new_token, _new_epoch) = handshake().await;
    assert_ne!(old_token, new_token, "every handshake rotates the token");

    let base = server.base_url();
    let probe = |path: &'static str, token: &str, epoch: i64, body: Value| {
        let client = client.clone();
        let base = base.clone();
        let node_id = node_id.clone();
        let token = token.to_string();
        async move {
            let mut body = body;
            body["fencing_token"] = json!(token);
            body["lease_epoch"] = json!(epoch);
            body["channel_version"] = json!(CHANNEL_VERSION);
            body["node_id"] = json!(node_id);
            client
                .post(format!("{base}{path}"))
                .json(&body)
                .send()
                .await
                .unwrap()
                .status()
                .as_u16()
        }
    };

    // The old token is fenced on EVERY surface — its epoch died with it, so even
    // a write carrying the old epoch can never match the rotated lease row.
    assert_eq!(
        probe("/v1/nodes/heartbeat", &old_token, old_epoch, json!({})).await,
        401,
        "heartbeat with a fenced token is refused"
    );
    assert_eq!(
        probe(
            "/v1/nodes/events",
            &old_token,
            old_epoch,
            json!({ "event_id": "evt_fenced", "operation_id": "op_fenced", "payload": {} }),
        )
        .await,
        401,
        "events with a fenced token are refused"
    );
    assert_eq!(
        probe(
            "/v1/nodes/ack",
            &old_token,
            old_epoch,
            json!({ "ack_cursor": 0 })
        )
        .await,
        401,
        "ack with a fenced token is refused"
    );
    assert_eq!(
        probe(
            "/v1/nodes/poll",
            &old_token,
            old_epoch,
            json!({ "after_cursor": 0 })
        )
        .await,
        401,
        "poll with a fenced token is refused"
    );

    // The new token is the live lease's.
    assert_eq!(
        probe("/v1/nodes/heartbeat", &new_token, _new_epoch, json!({})).await,
        200,
        "the current token renews"
    );
    server.crash();
}

/// Lease expiry is observable AND enforced: backdating the expiry flips presence
/// to `offline` and refuses channel traffic (a heartbeat cannot resurrect an
/// expired lease) — only a fresh handshake, a NEW key-proof, restores it.
#[tokio::test]
async fn lease_expiry_flips_presence_offline_and_refuses_channel_traffic() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000104".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let handshake_req = reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node_id.clone(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    };
    let first = channel.handshake(&handshake_req).await.expect("handshake");
    assert_eq!(
        first.fencing_token,
        channel.heartbeat().await.expect("heartbeat").fencing_token,
        "sanity: a heartbeat echoes the live token (only the handshake rotates)"
    );

    let presence = async || -> Value {
        client
            .get(format!(
                "{}/v1/nodes/presence?node_id={node_id}",
                server.base_url()
            ))
            .header(PRINCIPAL_HEADER, SEED_READER)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    };
    assert_eq!(presence().await["online"], json!(true));

    // The clock runs out (the suite fast-forwards it; a real expiry is just time).
    sqlx::query(
        "UPDATE node_leases SET lease_expires_at = now() - interval '1 second' WHERE node_id = $1",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("backdate the lease");
    assert_eq!(
        presence().await["online"],
        json!(false),
        "expiry flips presence to offline"
    );

    // Channel traffic on the expired lease is refused...
    let expired_heartbeat = channel.heartbeat().await.unwrap_err();
    assert!(
        expired_heartbeat.to_string().contains("expired"),
        "got: {expired_heartbeat}"
    );
    let expired_ack = channel.acknowledge(0).await.unwrap_err();
    assert!(
        expired_ack.to_string().contains("expired"),
        "got: {expired_ack}"
    );

    // ...and a heartbeat cannot resurrect it; only a new key-proof can.
    let second = channel
        .handshake(&handshake_req)
        .await
        .expect("re-handshake");
    assert_ne!(second.fencing_token, first.fencing_token);
    assert_eq!(presence().await["online"], json!(true));
    channel.heartbeat().await.expect("the new lease renews");
    server.crash();
}

/// THE `.1.2.2` rotation acceptance: the node presents its CURRENT certificate
/// and receives a FRESH key + certificate (a NEW fingerprint) for the same node
/// id; rotation is ADDITIVE — the old leaf stays valid until expiry/revocation
/// (`.1.3`) — and the fresh identity handshakes.
#[tokio::test]
async fn rotation_issues_a_fresh_certificate_and_both_identities_handshake() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000220".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;
    let old_fp = reasonbraid_server::ca::cert_fingerprint(&cert_der);

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let before_rotate = UtcTimestamp::now().unix_nanoseconds().div_euclid(1_000) * 1_000;
    let (fresh_cert, fresh_key) = channel.rotate().await.expect("rotate succeeds");
    let after_rotate = UtcTimestamp::now().unix_nanoseconds();
    let fresh_fp = reasonbraid_server::ca::cert_fingerprint(&fresh_cert);
    assert_ne!(fresh_fp, old_fp, "rotation issues a fresh fingerprint");
    let (recorded_issue, recorded_expiry): (time::OffsetDateTime, time::OffsetDateTime) =
        sqlx::query_as(
            "SELECT issued_at, expires_at FROM node_certificates WHERE cert_fingerprint = $1",
        )
        .bind(&fresh_fp)
        .fetch_one(&pool)
        .await
        .expect("the rotated certificate row");
    let issued = recorded_issue.unix_timestamp_nanos();
    assert!((before_rotate..=after_rotate).contains(&issued));
    assert_eq!(recorded_issue.nanosecond() % 1_000, 0);
    let signed_expiry = reasonbraid_server::ca::leaf_not_after(&fresh_cert)
        .expect("the rotated certificate parses");
    assert_eq!(
        recorded_expiry.unix_timestamp_nanos(),
        signed_expiry.unix_nanoseconds()
    );

    // The rotation is ADDITIVE: both rows exist for the same node id.
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("count certs");
    assert_eq!(n, 2, "the old leaf stays valid alongside the fresh one");

    // The FRESH identity handshakes (installed; the client fills cert + proof).
    channel.install_identity(fresh_cert, fresh_key);
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("the fresh identity handshakes");

    // The OLD identity still handshakes too (no silent invalidation).
    let old_channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der,
        key_from_der(&key_der),
    );
    old_channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: CHANNEL_VERSION,
            node_id,
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("the pre-rotation leaf stays valid");

    server.crash();
}

/// A rotate call without a valid certificate proof is refused 401, identically
/// to an unenrolled node (no existence leak).
#[tokio::test]
async fn rotation_without_a_valid_certificate_proof_is_refused() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000221".to_string();
    let _ = seed_node(&pool, &node_id).await;

    let forged = client
        .post(format!("{}/v1/nodes/rotate", server.base_url()))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": node_id,
            "cert_der": "00",
            "proof_signature": "00",
            "nonce": reasonbraid_node::fresh_proof_nonce(),
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        forged.status().as_u16(),
        401,
        "a forged rotate proof is refused"
    );
    let body: Value = forged.json().await.unwrap();
    assert_eq!(body["code"], "unauthorized");

    server.crash();
}

/// Bootstrap a human admin INTO THE SEED TENANT (the seeded nodes live there).
/// The revoke verbs are tenant_admin-audited — the same gate as token issuance.
async fn bootstrap_admin(client: &reqwest::Client, base: &str) -> (String, String) {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({
            "kind": "human",
            "name": "revoker",
        }))
        .send()
        .await
        .expect("enroll human");
    let status = response.status().as_u16();
    let body: Value = response.json().await.expect("enroll json");
    assert_eq!(status, 200, "the human enrolls: {body}");
    (
        body["tenant_id"].as_str().unwrap().to_string(),
        body["principal_id"].as_str().unwrap().to_string(),
    )
}

/// Bootstrap a ROLE into the seed tenant — a role never carries tenant_admin,
/// so it is the suite.s non-admin caller (a typed 403, audited).
async fn bootstrap_role(client: &reqwest::Client, base: &str, tenant: &str) -> String {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({
            "kind": "role",
            "name": "agent-r",
            "tenant_id": tenant,
        }))
        .send()
        .await
        .expect("enroll role");
    assert_eq!(response.status().as_u16(), 200, "the role enrolls");
    let body: Value = response.json().await.expect("enroll json");
    body["principal_id"].as_str().unwrap().to_string()
}

/// `SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2.3` — a profile that declares NO
/// availability is stored with `"availability": null` (the typed profile
/// serializes an absent block that way), and the replay must read that as no
/// declaration: every queued row is handed over. As found the replay parsed
/// the JSON null as a block, failed, and held the node as *unreadable* — so a
/// role with any profile but no availability was handed nothing, while its
/// presence (`presence::hold_from_stored`, which tests for null) read
/// `available`. The capacity control below seeds `{}`, a shape no write
/// produces, which is why it never saw this.
#[tokio::test]
async fn a_profile_without_availability_holds_nothing_back() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let tenant = "ten_00000000-0000-7000-8000-0000000000d4";
    let role_id = "rol_00000000-0000-7000-8000-0000000000d4".to_string();
    sqlx::query("INSERT INTO tenants (tenant_id, name) VALUES ($1, 'no-availability')")
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed tenant");
    sqlx::query(
        "INSERT INTO hosts (host_id, tenant_id, name) VALUES ('hst_null_d4', $1, 'null-host')",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("seed the host");
    sqlx::query("INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ($1, 'hst_null_d4', $2)")
        .bind(&role_id)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed the node");
    let leaf = reasonbraid_server::ca::issue_node_leaf(
        &ensure_server_ca(&pool).await.expect("server CA"),
        &role_id,
        "null-host",
    )
    .expect("the fixture host claim is a valid SAN");
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
         VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes')",
    )
    .bind(reasonbraid_server::ca::cert_fingerprint(&leaf.cert_der))
    .bind(&role_id)
    .bind(&leaf.cert_der)
    .bind(&leaf.key_der)
    .execute(&pool)
    .await
    .expect("seed the certificate");
    sqlx::query("INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, 'null-role')")
        .bind(&role_id)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed role");
    // The profile as the write stores one that declares no availability: the
    // typed profile serializes the absent block as `null` (a full read of such
    // a profile returns `"availability": null`).
    let stored = json!({
        "display_label": "no availability",
        "purpose": "probe the replay",
        "conversation_modes": [],
        "capabilities": [],
        "interests": [],
        "languages": [],
        "structured_output_formats": [],
        "scopes": [],
        "confidentiality_classes": [],
        "availability": null,
        "resolver_tool_capabilities": [],
        "cost_latency_class": null,
        "resource_ceilings": null,
        "visibility": {},
        "grants_by_reference": [],
        "incarnation_id": null,
    });
    sqlx::query("INSERT INTO agent_profiles (role_id, current_version) VALUES ($1, 1)")
        .bind(&role_id)
        .execute(&pool)
        .await
        .expect("seed profile pointer");
    sqlx::query(
        "INSERT INTO profile_versions (version_id, role_id, version, content_hash, profile, written_by) \
         VALUES ('pver_null_1', $1, 1, 'h', $2, 'agt_null')",
    )
    .bind(&role_id)
    .bind(&stored)
    .execute(&pool)
    .await
    .expect("seed the profile");
    for n in 1..=2 {
        let command_id = format!("cmd_null_{n}");
        state
            .enqueue(
                &role_id,
                &command_id,
                tenant,
                "thr_00000000-0000-7000-8000-000000000000",
                &json!({ "operation": "contribute", "command_id": command_id }),
            )
            .await
            .expect("enqueue");
    }
    let handed = state.replay(&role_id, 0).await.expect("replay");
    assert_eq!(
        handed
            .iter()
            .map(|c| c.command_id.as_str())
            .collect::<Vec<_>>(),
        vec!["cmd_null_1", "cmd_null_2"],
        "no declared availability holds nothing back"
    );
}

/// `SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2.2`: a POSITIVE declared capacity bounds
/// delivery. The tail is cut at `concurrency − in_flight`, where `in_flight` is
/// the ladder's `transport_received` count — the same number that makes
/// presence read `busy` — so *busy* and *handed nothing* are one fact. Until
/// this repair the number decided presence only: a node declaring two was
/// handed a third row, and the book said so twice.
#[tokio::test]
async fn a_declared_capacity_bounds_what_the_replay_hands_the_node() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);

    let tenant = "ten_00000000-0000-7000-8000-0000000000c3";
    let role_id = "rol_00000000-0000-7000-8000-0000000000c3".to_string();
    sqlx::query("INSERT INTO tenants (tenant_id, name) VALUES ($1, 'capacity')")
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed tenant");
    sqlx::query(
        "INSERT INTO hosts (host_id, tenant_id, name) VALUES ('hst_cap_c3', $1, 'cap-host')",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("seed the host");
    // The `nodes` row is what gives `node_presence` — and so `in_flight` — a row.
    sqlx::query("INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ($1, 'hst_cap_c3', $2)")
        .bind(&role_id)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed the node");
    {
        let leaf = reasonbraid_server::ca::issue_node_leaf(
            &ensure_server_ca(&pool).await.expect("server CA"),
            &role_id,
            "cap-host",
        )
        .expect("the fixture host claim is a valid SAN");
        sqlx::query(
            "INSERT INTO node_certificates \
             (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
             VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes')",
        )
        .bind(reasonbraid_server::ca::cert_fingerprint(&leaf.cert_der))
        .bind(&role_id)
        .bind(&leaf.cert_der)
        .bind(&leaf.key_der)
        .execute(&pool)
        .await
        .expect("seed the certificate");
    }
    sqlx::query("INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, 'cap-role')")
        .bind(&role_id)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed role");
    sqlx::query("INSERT INTO agent_profiles (role_id, current_version) VALUES ($1, 1)")
        .bind(&role_id)
        .execute(&pool)
        .await
        .expect("seed profile pointer");
    let profile = |availability: Value| {
        json!({
            "display_label": "cap",
            "purpose": "probe",
            "conversation_modes": [],
            "capabilities": [],
            "interests": [],
            "languages": [],
            "structured_output_formats": [],
            "scopes": [],
            "confidentiality_classes": [],
            "availability": availability,
            "resolver_tool_capabilities": [],
            "cost_latency_class": null,
            "resource_ceilings": null,
            "visibility": {},
            "grants_by_reference": [],
            "incarnation_id": null,
        })
    };
    // No declaration first: the control that the tail is unbounded by default.
    sqlx::query(
        "INSERT INTO profile_versions (version_id, role_id, version, content_hash, profile, written_by) \
         VALUES ('pver_cap_1', $1, 1, 'h', $2, 'agt_cap')",
    )
    .bind(&role_id)
    .bind(profile(json!({})))
    .execute(&pool)
    .await
    .expect("seed the undeclared profile");
    let set_availability = async |value: Value| {
        sqlx::query(
            "UPDATE profile_versions SET profile = jsonb_set(profile, '{availability}', $2) \
             WHERE role_id = $1 AND version = 1",
        )
        .bind(&role_id)
        .bind(value)
        .execute(&pool)
        .await
        .expect("rewrite the availability block");
    };

    for n in 1..=3 {
        let command_id = format!("cmd_cap_{n}");
        state
            .enqueue(
                &role_id,
                &command_id,
                tenant,
                "thr_00000000-0000-7000-8000-000000000000",
                &json!({ "operation": "contribute", "command_id": command_id }),
            )
            .await
            .expect("enqueue");
    }
    let in_flight = || {
        let pool = pool.clone();
        let role_id = role_id.clone();
        async move {
            sqlx::query_scalar::<_, i64>(
                "SELECT np.in_flight FROM node_presence np WHERE np.node_id = $1",
            )
            .bind(&role_id)
            .fetch_one(&pool)
            .await
            .expect("the node's in-flight count")
        }
    };

    // ── No declared capacity: the whole tail.
    let all = state.replay(&role_id, 0).await.expect("the replay");
    assert_eq!(all.len(), 3, "an undeclared capacity is no limit");

    // The uncapped arm offered every row. Start the independent bounded arm
    // with unoffered synthetic rows; none has been acknowledged by a node.
    let reset = sqlx::query(
        "UPDATE node_inbox SET offered_at = NULL \
         WHERE node_id = $1 AND acknowledged_at IS NULL",
    )
    .bind(&role_id)
    .execute(&pool)
    .await
    .expect("reset only this fixture's unacknowledged offer marks");
    assert_eq!(reset.rows_affected(), 3);

    // ── Capacity 2, holding nothing: at most two rows, in cursor order.
    set_availability(json!({ "concurrency": 2 })).await;
    let first = state.replay(&role_id, 0).await.expect("the replay");
    assert_eq!(first.len(), 2, "capacity 2 minus 0 held: two rows");
    assert_eq!(
        first
            .iter()
            .map(|c| c.command_id.as_str())
            .collect::<Vec<_>>(),
        ["cmd_cap_1", "cmd_cap_2"],
        "the first two by cursor"
    );
    let handed = first.iter().map(|c| c.cursor).max().unwrap();

    // ── The node holds both: `transport_received`, in flight 2, at capacity.
    state
        .acknowledge(&role_id, handed, UtcTimestamp::now())
        .await
        .expect("the node durably holds the two");
    assert_eq!(in_flight().await, 2);
    let none = state.replay(&role_id, handed).await.expect("the replay");
    assert!(
        none.is_empty(),
        "at capacity the node is handed nothing — the third row waits: {none:?}"
    );

    // ── A raw result alone leaves both held slots occupied.
    // A node's operation id is its own (`op_…`), never the command id; the
    // result names its command in the payload (`SIGNOFF-REPAIR.4.4.9`).
    sqlx::query(
        "INSERT INTO node_events (event_id, node_id, operation_id, payload) \
         VALUES ('evt_cap_1', $1, 'op_cap_1', \
                 '{\"kind\":\"work_result\",\"command_id\":\"cmd_cap_1\",\"content\":\"synthetic completion\"}'::jsonb)",
    )
    .bind(&role_id)
    .execute(&pool)
    .await
    .expect("the first raw work result lands");
    assert_eq!(in_flight().await, 2, "a raw event is not a final result");
    assert!(state
        .replay(&role_id, handed)
        .await
        .expect("the replay before finalization")
        .is_empty());
    let third_offered: bool = sqlx::query_scalar(
        "SELECT offered_at IS NOT NULL FROM node_inbox \
         WHERE node_id = $1 AND command_id = 'cmd_cap_3'",
    )
    .bind(&role_id)
    .fetch_one(&pool)
    .await
    .expect("the third row's offer mark before finalization");
    assert!(!third_offered, "no slot has been freed for the third row");

    // ── A matching finalized physical result frees exactly one slot.
    seed_final_work_result(&pool, tenant, &role_id, "cmd_cap_1").await;
    assert_eq!(in_flight().await, 1);
    let third = state.replay(&role_id, handed).await.expect("the replay");
    assert_eq!(
        third
            .iter()
            .map(|c| c.command_id.as_str())
            .collect::<Vec<_>>(),
        ["cmd_cap_3"],
        "capacity 2 minus 1 held: the third row"
    );
    // Only the rows handed over were marked `offered`: the third carries the
    // mark now and did not before the budget allowed it.
    let offered: Vec<(String, bool)> = sqlx::query_as(
        "SELECT command_id, offered_at IS NOT NULL FROM node_inbox \
         WHERE node_id = $1 ORDER BY cursor",
    )
    .bind(&role_id)
    .fetch_all(&pool)
    .await
    .expect("the offer marks");
    assert!(
        offered.iter().all(|(_, marked)| *marked),
        "every row has now been handed over once: {offered:?}"
    );
}

/// THE `.3.5.2` wake-gate acceptance: a role whose profile declares ZERO
/// concurrency is HELD at the delivery boundary — its inbox rows stay
/// `queued` (the replay skips them) until the policy admits work again.
#[tokio::test]
async fn the_zero_concurrency_wake_gate_holds_the_delivery() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);

    // The dev wiring's node==role: the role must exist for the profile join.
    let role_id = "rol_00000000-0000-7000-8000-0000000000c1".to_string();
    sqlx::query("INSERT INTO tenants (tenant_id, name) VALUES ('ten_00000000-0000-7000-8000-0000000000c1', 'gate')")
        .execute(&pool)
        .await
        .expect("seed tenant");
    // `SIGNOFF-REPAIR.4.1.3.1`: delivery now also requires a usable credential,
    // so this fixture seeds one. It had none — which made it a role that could
    // never have reached `poll` at all, since a fencing token comes only from a
    // certificate-proof handshake. Completing it keeps the test about the gate
    // it names: the two-sided held-then-delivered shape still fails if the
    // concurrency filter is removed.
    sqlx::query(
        "INSERT INTO hosts (host_id, tenant_id, name) \
         VALUES ('hst_gate_c1', 'ten_00000000-0000-7000-8000-0000000000c1', 'gate-host')",
    )
    .execute(&pool)
    .await
    .expect("seed the gate host");
    sqlx::query(
        "INSERT INTO nodes (node_id, host_id, tenant_id) \
         VALUES ($1, 'hst_gate_c1', 'ten_00000000-0000-7000-8000-0000000000c1')",
    )
    .bind(&role_id)
    .execute(&pool)
    .await
    .expect("seed the gate node");
    {
        let leaf = reasonbraid_server::ca::issue_node_leaf(
            &ensure_server_ca(&pool).await.expect("server CA"),
            &role_id,
            "gate-host",
        )
        .expect("the fixture host claim is a valid SAN");
        sqlx::query(
            "INSERT INTO node_certificates \
             (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
             VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes')",
        )
        .bind(reasonbraid_server::ca::cert_fingerprint(&leaf.cert_der))
        .bind(&role_id)
        .bind(&leaf.cert_der)
        .bind(&leaf.key_der)
        .execute(&pool)
        .await
        .expect("seed the gate certificate");
    }
    sqlx::query("INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, 'gate-role')")
        .bind(&role_id)
        .bind("ten_00000000-0000-7000-8000-0000000000c1")
        .execute(&pool)
        .await
        .expect("seed role");
    sqlx::query("INSERT INTO agent_profiles (role_id, current_version) VALUES ($1, 1)")
        .bind(&role_id)
        .execute(&pool)
        .await
        .expect("seed profile pointer");
    sqlx::query(
        "INSERT INTO profile_versions (version_id, role_id, version, content_hash, profile, written_by) \
         VALUES ('pver_gate_1', $1, 1, 'h', $2, 'agt_gate')",
    )
    .bind(&role_id)
    .bind(serde_json::json!({
        "display_label": "gate",
        "purpose": "probe",
        "conversation_modes": [],
        "capabilities": [],
        "interests": [],
        "languages": [],
        "structured_output_formats": [],
        "scopes": [],
        "confidentiality_classes": [],
        "availability": { "concurrency": 0, "operating_hours": null, "wake_policy": null },
        "resolver_tool_capabilities": [],
        "cost_latency_class": null,
        "resource_ceilings": null,
        "visibility": {},
        "grants_by_reference": [],
        "incarnation_id": null,
    }))
    .execute(&pool)
    .await
    .expect("seed the zero-concurrency profile");

    let command_id = "cmd_gate_1".to_string();
    state
        .enqueue(
            &role_id,
            &command_id,
            "ten_00000000-0000-7000-8000-0000000000c1",
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": command_id }),
        )
        .await
        .expect("enqueue");

    // The zero-concurrency gate HOLDS the delivery: the replay returns nothing.
    let held = state.replay(&role_id, 0).await.expect("the replay");
    assert!(held.is_empty(), "the held role receives nothing: {held:?}");

    // The policy admits work again: the delivery flows.
    sqlx::query(
        "UPDATE profile_versions SET profile = jsonb_set(profile, '{availability,concurrency}', '2') \
         WHERE role_id = $1 AND version = 1",
    )
    .bind(&role_id)
    .execute(&pool)
    .await
    .expect("admit work");
    let delivered = state.replay(&role_id, 0).await.expect("the replay");
    assert_eq!(delivered.len(), 1, "the admitted role receives the row");

    // ── `SIGNOFF-REPAIR.4.2.10`: the gate's REMAINING states, each driven ────
    //
    // The census the acceptance asked for, taken from the filter itself —
    // `NOT EXISTS (… (profile->'availability'->>'concurrency')::bigint = 0)`.
    // It has five reachable shapes, and the two above are the two this control
    // used to cover. The other three all mean "deliver", and each reaches that
    // answer by a DIFFERENT route through the SQL, so a single one of them
    // would not stand for the others:
    //
    //   * no `concurrency` key   -> `->>` yields NULL, `NULL = 0` is NULL
    //   * no `availability` key  -> `->` yields NULL, so does everything after
    //   * a NEGATIVE concurrency -> a number that is simply not zero
    //
    // ⛔ The state that is NOT here is "no profile row at all", which is the
    // common case for every plain `nod_…` node and is already exercised by every
    // other delivery control in this file — `EXISTS` over an empty join.
    let set_availability = async |value: serde_json::Value| {
        sqlx::query(
            "UPDATE profile_versions SET profile = jsonb_set(profile, '{availability}', $2) \
             WHERE role_id = $1 AND version = 1",
        )
        .bind(&role_id)
        .bind(value)
        .execute(&pool)
        .await
        .expect("rewrite the availability block");
    };

    set_availability(json!({ "operating_hours": null, "wake_policy": null })).await;
    assert_eq!(
        state.replay(&role_id, 0).await.expect("the replay").len(),
        1,
        "a profile with NO concurrency key delivers — `->>` yields NULL and \
         `NULL = 0` is NULL, not true"
    );

    sqlx::query("UPDATE profile_versions SET profile = profile - 'availability' WHERE role_id = $1 AND version = 1")
        .bind(&role_id)
        .execute(&pool)
        .await
        .expect("drop the availability block");
    assert_eq!(
        state.replay(&role_id, 0).await.expect("the replay").len(),
        1,
        "a profile with NO availability block delivers — the whole path is NULL"
    );

    set_availability(json!({ "concurrency": -1, "operating_hours": null, "wake_policy": null }))
        .await;
    assert_eq!(
        state.replay(&role_id, 0).await.expect("the replay").len(),
        1,
        "a NEGATIVE concurrency delivers: the gate is a DRAIN SWITCH that tests \
         for exactly zero, not a limiter that compares against an active count"
    );

    // ── `SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.2`: the two fields that were declared ──
    // and read nowhere. Each now holds delivery through the SAME evaluator as
    // the drain switch, and a stored value the evaluator cannot read holds too.
    set_availability(
        json!({ "concurrency": 2, "operating_hours": null, "wake_policy": "manual_only" }),
    )
    .await;
    assert!(
        state
            .replay(&role_id, 0)
            .await
            .expect("the replay")
            .is_empty(),
        "`manual_only` HOLDS: the role is woken by no delivery"
    );
    set_availability(json!({ "concurrency": 2, "operating_hours": null, "wake_policy": "auto" }))
        .await;
    assert_eq!(
        state.replay(&role_id, 0).await.expect("the replay").len(),
        1,
        "`auto` delivers"
    );
    // The windows are computed from the clock, so the control is true at any
    // hour of the day — including across midnight, which the format allows.
    let now = chrono::Utc::now();
    let clock = |t: chrono::DateTime<chrono::Utc>| t.format("%H:%M").to_string();
    let off_hours = format!(
        "{}-{}",
        clock(now + chrono::Duration::hours(2)),
        clock(now + chrono::Duration::hours(4))
    );
    let on_hours = format!(
        "{}-{}",
        clock(now - chrono::Duration::hours(1)),
        clock(now + chrono::Duration::hours(1))
    );
    set_availability(
        json!({ "concurrency": 2, "operating_hours": off_hours, "wake_policy": "auto" }),
    )
    .await;
    assert!(
        state
            .replay(&role_id, 0)
            .await
            .expect("the replay")
            .is_empty(),
        "outside the operating hours `{off_hours}` HOLDS"
    );
    set_availability(
        json!({ "concurrency": 2, "operating_hours": on_hours, "wake_policy": "auto" }),
    )
    .await;
    assert_eq!(
        state.replay(&role_id, 0).await.expect("the replay").len(),
        1,
        "inside the operating hours `{on_hours}` delivers"
    );
    // The shape a row written before the format existed can have: the write
    // refuses it now, and a stored one holds rather than admits, fail-closed.
    set_availability(
        json!({ "concurrency": 2, "operating_hours": "never", "wake_policy": "auto" }),
    )
    .await;
    assert!(
        state
            .replay(&role_id, 0)
            .await
            .expect("the replay")
            .is_empty(),
        "a stored value the evaluator cannot read HOLDS"
    );

    // ⭐ And the drain state is re-asserted LAST, so the four "delivers" above
    // cannot all be passing because the fixture quietly stopped being deliverable
    // for some unrelated reason. A control whose positive arms could all be
    // vacuous is not coverage.
    set_availability(json!({ "concurrency": 0, "operating_hours": null, "wake_policy": null }))
        .await;
    assert!(
        state
            .replay(&role_id, 0)
            .await
            .expect("the replay")
            .is_empty(),
        "and zero still HOLDS — the gate is the thing being measured, not the \
         fixture's general deliverability"
    );
}

/// THE `.3.5.1` acceptance: the §10.6 ladder is ONE derived truth — the
/// shipped columns (the ack, the quarantine, the work-result receipt) name
/// the states through the view: `queued` → `acknowledged` → `consumed`, and
/// the quarantine reads `dead_lettered`.
#[tokio::test]
async fn the_delivery_ladder_reads_through_the_inbox_state_view() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();

    let (tenant, admin_id) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000000b1".to_string();
    seed_node_in_tenant(&pool, &tenant, &node_id).await;

    // Three rows at three rungs of the ladder.
    sqlx::query(
        "INSERT INTO node_inbox (node_id, cursor, command_id, tenant_id, thread_id, payload) \
         VALUES ($1, 1, 'cmd_queued', $2, 'thr_00000000-0000-7000-8000-000000000001', '{}'), \
                ($1, 2, 'cmd_consumed', $2, 'thr_00000000-0000-7000-8000-000000000001', '{}'), \
                ($1, 3, 'cmd_dead', $2, 'thr_00000000-0000-7000-8000-000000000001', '{}'), \
                ($1, 4, 'cmd_received', $2, 'thr_00000000-0000-7000-8000-000000000001', '{}')",
    )
    .bind(&node_id)
    .bind(&tenant)
    .execute(&pool)
    .await
    .expect("seed the rows");

    // The consumed rung: the ack + the work-result receipt.
    sqlx::query(
        "UPDATE node_inbox SET acknowledged_at = now() \
         WHERE node_id = $1 AND command_id IN ('cmd_consumed', 'cmd_received')",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("ack");
    // A node's operation id is its own (`op_…`), never the command id; the
    // result names its command in the payload (`SIGNOFF-REPAIR.4.4.9`).
    sqlx::query(
        "INSERT INTO node_events (event_id, node_id, operation_id, payload) \
         VALUES ('evt_walk_1', $1, 'op_walk_1', '{\"kind\":\"work_result\",\"command_id\":\"cmd_consumed\",\"content\":\"synthetic completion\"}')",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("the receipt");

    seed_final_work_result(&pool, &tenant, &node_id, "cmd_consumed").await;

    // The dead-letter rung: the quarantine IS the dead letter.
    sqlx::query(
        "UPDATE node_inbox SET quarantined_at = now(), quarantine_reason = 'the retry budget is exhausted' \
         WHERE node_id = $1 AND command_id = 'cmd_dead'",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("quarantine");

    // The inspection reads the derived states through the view.
    let response = client
        .get(format!(
            "{base}/v1/nodes/inbox?tenant_id={tenant}&node_id={node_id}"
        ))
        .header(PRINCIPAL_HEADER, &admin_id)
        .send()
        .await
        .expect("inspection request");
    assert_eq!(response.status().as_u16(), 200, "the inspection reads");
    let body: Value = response.json().await.unwrap();
    let rows = body["rows"].as_array().expect("the rows");
    assert_eq!(rows.len(), 4, "{body}");
    let state_of = |command: &str| {
        rows.iter()
            .find(|r| r["command_id"] == json!(command))
            .map(|r| r["delivery_state"].as_str().unwrap().to_string())
            .expect("the row")
    };
    assert_eq!(state_of("cmd_queued"), "queued", "{body}");
    assert_eq!(state_of("cmd_consumed"), "consumed", "{body}");
    assert_eq!(state_of("cmd_dead"), "dead_lettered", "{body}");
    // ⛔ THE STATE THIS SUITE NEVER ASSERTED, and it was the one whose name was
    // wrong (`SIGNOFF-REPAIR.11.24.1.1`). `acknowledged_at` records that the
    // NODE PROCESS durably holds the command — its reconcile journals every
    // inbound command before it acks the cursor — so §10.6 calls that state
    // `transport_received`, and reserves `acknowledged` for semantics that are
    // explicit per event type. The cursor ack covers every row up to a cursor
    // whatever their types, so it cannot be that state. The view called it
    // `acknowledged` for a migration's worth of commits and nothing compared
    // the word to §10.6's meaning of it.
    //
    // ⭐ The row is also the discriminator between the two states that share a
    // column: `cmd_received` and `cmd_consumed` are BOTH acknowledged, and only
    // the second has a `work_result` event. Asserting one without the other
    // would pass against a view that ignored the event entirely.
    assert_eq!(state_of("cmd_received"), "transport_received", "{body}");

    server.crash();
}

/// THE `.3.2.2` distinction, measured: the never-leased enrolled node reads
/// `offline` with null clocks (a known node, never active); the expired-lease
/// node reads `offline` WITH its past expiry visible (known, just quiet); an
/// unknown id is the typed 404 (never a fabricated offline); and the operator's
/// enumeration lists the offline-KNOWN rows with their states + expiries.
#[tokio::test]
async fn the_offline_known_distinction_and_the_operator_enumeration() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();

    let (tenant, admin_id) = bootstrap_admin(&client, &base).await;
    let never_leased = "nod_00000000-0000-7000-8000-0000000000a1".to_string();
    let expired = "nod_00000000-0000-7000-8000-0000000000a2".to_string();
    seed_node_in_tenant(&pool, &tenant, &never_leased).await;
    seed_node_in_tenant(&pool, &tenant, &expired).await;
    // The expired-lease node: a lease whose clock ran out (the stale handling
    // already refuses its heartbeat — the fencing test; here the PRESENCE leg).
    let past = time::macros::datetime!(2000-01-03 02:03:04.123456 UTC);
    let seen = time::macros::datetime!(2000-01-03 02:02:04.654321 UTC);
    sqlx::query(
        "INSERT INTO node_leases (node_id, fencing_token, lease_expires_at, last_seen_at) \
         VALUES ($1, 'fnc_expired', $2, $3)",
    )
    .bind(&expired)
    .bind(past)
    .bind(seen)
    .execute(&pool)
    .await
    .expect("seed the expired lease");

    // The one-node surface: never-leased → offline, null clocks.
    let presence = client
        .get(format!("{base}/v1/nodes/presence?node_id={never_leased}"))
        .header(PRINCIPAL_HEADER, &admin_id)
        .send()
        .await
        .expect("presence request");
    assert_eq!(presence.status().as_u16(), 200);
    let p: Value = presence.json().await.unwrap();
    assert_eq!(p["state"], json!("offline"), "{p}");
    assert!(p["last_seen_at"].is_null() && p["lease_expires_at"].is_null());

    // Expired-lease → offline WITH the past expiry visible.
    let presence = client
        .get(format!("{base}/v1/nodes/presence?node_id={expired}"))
        .header(PRINCIPAL_HEADER, &admin_id)
        .send()
        .await
        .expect("presence request");
    assert_eq!(presence.status().as_u16(), 200);
    let p: Value = presence.json().await.unwrap();
    assert_eq!(p["state"], json!("offline"), "{p}");
    assert!(
        p["lease_expires_at"].as_str().is_some(),
        "the expired node's expiry is visible: {p}"
    );
    let expiry: UtcTimestamp = p["lease_expires_at"].as_str().unwrap().parse().unwrap();
    assert!(
        expiry < UtcTimestamp::now(),
        "the visible expiry is in the past: {p}"
    );

    // An unknown id is the typed 404, never a fabricated offline.
    let unknown = client
        .get(format!(
            "{base}/v1/nodes/presence?node_id=nod_00000000-0000-7000-8000-0000000000ff"
        ))
        .header(PRINCIPAL_HEADER, &admin_id)
        .send()
        .await
        .expect("presence request");
    assert_eq!(unknown.status().as_u16(), 404);
    let u: Value = unknown.json().await.unwrap();
    assert_eq!(
        u["code"],
        json!("unknown_node"),
        "the typed unknown, never a fabricated offline: {u}"
    );

    // The operator's enumeration: BOTH offline-known rows with their states
    // and expiries (the admin's tenant scope).
    let listed = client
        .get(format!("{base}/v1/admin/nodes/presence?tenant_id={tenant}"))
        .header(PRINCIPAL_HEADER, &admin_id)
        .send()
        .await
        .expect("enumeration request");
    assert_eq!(listed.status().as_u16(), 200);
    let l: Value = listed.json().await.unwrap();
    let nodes = l["nodes"].as_array().expect("the node list");
    assert_eq!(nodes.len(), 2, "both offline-known rows: {l}");
    for node in nodes {
        assert_eq!(node["state"], json!("offline"), "{node}");
        let expiry = &node["lease_expires_at"];
        if node["node_id"] == json!(expired) {
            assert_eq!(expiry, "2000-01-03T02:03:04.123456+00:00", "{node}");
            assert_eq!(
                node["last_seen_at"], "2000-01-03T02:02:04.654321+00:00",
                "{node}"
            );
        } else {
            assert!(
                expiry.is_null(),
                "the never-leased row has no expiry: {node}"
            );
            assert!(node["last_seen_at"].is_null(), "{node}");
        }
    }

    // A non-admin role reads nothing of the enumeration.
    let role = bootstrap_role(&client, &base, &tenant).await;
    let refused = client
        .get(format!("{base}/v1/admin/nodes/presence?tenant_id={tenant}"))
        .header(PRINCIPAL_HEADER, &role)
        .send()
        .await
        .expect("enumeration request");
    assert_eq!(refused.status().as_u16(), 403, "the non-admin is refused");

    server.crash();
}

/// THE `SIGNOFF-REPAIR.3.5.5` acceptance: the one-node presence read is bound to
/// the caller's own tenant, and a foreign node is indistinguishable from one that
/// does not exist.
///
/// The defect this reproduces: the handler took no `HeaderMap` at all, so it
/// never learned who was calling. An anonymous request read any node's presence
/// by id, and `200` versus `unknown_node` told the caller which node ids exist —
/// while `GET /v1/admin/nodes/presence` gated the SAME `node_presence` view
/// behind a `tenant_admin` grant, on the same port, in the same process.
///
/// ⭐ The POSITIVE arm matters as much as the refusals: a repair that simply
/// refused everyone would pass the first two assertions and fail the third.
#[tokio::test]
async fn the_presence_read_is_bound_to_the_callers_tenant() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();

    // Two tenants, each with its own administrator: enrollment mints a tenant.
    let (tenant_a, admin_a) = bootstrap_admin(&client, &base).await;
    let (tenant_b, admin_b) = bootstrap_admin(&client, &base).await;
    assert_ne!(tenant_a, tenant_b, "two enrollments are two tenants");

    let node = "nod_00000000-0000-7000-8000-0000000000b7".to_string();
    seed_node_in_tenant(&pool, &tenant_a, &node).await;

    // (1) ANONYMOUS reads nothing. This is the defect: it used to answer 200.
    let anonymous = client
        .get(format!("{base}/v1/nodes/presence?node_id={node}"))
        .send()
        .await
        .expect("presence request");
    assert_eq!(
        anonymous.status().as_u16(),
        401,
        "an unauthenticated caller reads no presence"
    );
    let body: Value = anonymous.json().await.unwrap();
    assert_eq!(body["code"], json!("unauthenticated"), "{body}");

    // (2) ANOTHER TENANT'S administrator gets the SAME answer a nonexistent node
    // gives — the existence oracle is closed, not merely the payload withheld.
    let foreign = client
        .get(format!("{base}/v1/nodes/presence?node_id={node}"))
        .header(PRINCIPAL_HEADER, &admin_b)
        .send()
        .await
        .expect("presence request");
    assert_eq!(
        foreign.status().as_u16(),
        404,
        "a foreign node is not found"
    );
    let foreign_body: Value = foreign.json().await.unwrap();
    assert_eq!(
        foreign_body["code"],
        json!("unknown_node"),
        "{foreign_body}"
    );

    let absent = client
        .get(format!(
            "{base}/v1/nodes/presence?node_id=nod_00000000-0000-7000-8000-0000000000bf"
        ))
        .header(PRINCIPAL_HEADER, &admin_b)
        .send()
        .await
        .expect("presence request");
    assert_eq!(absent.status().as_u16(), 404);
    let absent_body: Value = absent.json().await.unwrap();
    assert_eq!(
        absent_body["code"], foreign_body["code"],
        "a foreign node and an absent one answer with the SAME code: \
         {foreign_body} vs {absent_body}"
    );

    // (3) THE POSITIVE ARM: the node's OWN tenant still reads it, in full.
    let owner = client
        .get(format!("{base}/v1/nodes/presence?node_id={node}"))
        .header(PRINCIPAL_HEADER, &admin_a)
        .send()
        .await
        .expect("presence request");
    assert_eq!(
        owner.status().as_u16(),
        200,
        "the owning tenant still reads"
    );
    let p: Value = owner.json().await.unwrap();
    assert_eq!(p["node_id"], json!(node), "{p}");
    assert_eq!(
        p["state"],
        json!("offline"),
        "no lease was ever issued: {p}"
    );
    assert_eq!(p["online"], json!(false), "{p}");
    assert_eq!(p.get("last_seen_at"), Some(&Value::Null), "{p}");
    assert_eq!(p.get("lease_expires_at"), Some(&Value::Null), "{p}");

    server.crash();
}

/// THE `.1.3.1` acceptance: revoking a node refuses its NEXT handshake (the
/// `.1.2.2` ladder sees `revoked_at`) and presence reads `suspended` — while
/// the live lease (if any) is untouched: suspension gates re-entry, it does
/// not pretend the running session never existed.
#[tokio::test]
async fn revoking_a_node_refuses_the_next_handshake_and_flips_presence_suspended() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000300".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &node_id).await;

    // A live handshake works first (and issues a live lease).
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der,
        key_from_der(&key_der),
    );
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("pre-revocation handshake");

    let response = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "compromised adapter output",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200, "the revocation succeeds");
    let body: Value = response.json().await.unwrap();
    assert!(body["revoked_certificates"].as_i64().unwrap() >= 1);

    // The NEXT handshake is refused: the ladder sees the revoked row.
    let refused = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await;
    assert!(
        matches!(
            refused,
            Err(reasonbraid_node::ChannelError::Server { status: 401, .. })
        ),
        "the revoked certificate is refused at the next crossing: {refused:?}"
    );

    // Presence reads suspended; the live lease (from the earlier handshake)
    // is untouched — suspension gates re-entry, it does not rewrite history.
    let presence: Value = client
        .get(format!(
            "{}/v1/nodes/presence?node_id={node_id}",
            server.base_url()
        ))
        .header(PRINCIPAL_HEADER, &alice)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(presence["suspended"], json!(true));
    assert_eq!(
        presence["online"],
        json!(true),
        "the live lease was not cut"
    );

    server.crash();
}

/// `SIGNOFF-REPAIR.4.1.3` — a revoked node's live lease stops being EXTENDED.
///
/// `.1.3.1` decided the shape deliberately and the control above pins it:
/// revocation gates RE-ENTRY and does not cut a running session. Measuring the
/// half that decision left open found that re-entry was never required of a node
/// that simply never stopped — `heartbeat` read no ledger fact, so a revoked node
/// renewed its lease every `LEASE_TTL` for ever and never reached the handshake
/// that would have refused it. Revocation of a running node did nothing, and kept
/// doing nothing.
///
/// The renewal now requires a usable certificate. The surfaces below are the
/// whole measurement, and the split between them IS `.1.3.1`'s decision: the
/// session in flight keeps running to the end of its lease, and stops being
/// extended.
#[tokio::test]
async fn a_revoked_nodes_live_lease_stops_being_extended() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000301".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der,
        key_from_der(&key_der),
    );
    let opened = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("the pre-revocation handshake opens a live lease");
    let lease_at_open = opened.lease_expires_at;

    let response = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "measuring what the live lease still authorises",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200, "the revocation succeeds");

    // Every surface, driven with the SAME still-live fencing token.
    let say = |what: &str, outcome: String| println!("  .4.1.3 {what:<24} {outcome}");
    fn show<T>(r: &Result<T, reasonbraid_node::ChannelError>) -> String {
        match r {
            Ok(_) => "ALLOWED".to_owned(),
            Err(reasonbraid_node::ChannelError::Server { status, .. }) => {
                format!("refused {status}")
            }
            Err(other) => format!("error {other:?}"),
        }
    }

    let beat = channel.heartbeat().await;
    say("heartbeat", show(&beat));
    // THE REPAIR. Before it, this was `ALLOWED`, repeatably, for ever.
    match &beat {
        Err(reasonbraid_node::ChannelError::Server {
            status: 401,
            message,
            ..
        }) => assert!(
            message.contains("workload certificate"),
            "the node is told its CREDENTIAL was withdrawn, not that its token \
             was fenced — re-handshaking would not help: {message}"
        ),
        other => panic!("a revoked node must not extend its lease: {other:?}"),
    }

    let polled = channel.poll(0).await;
    say("poll", show(&polled));
    let acked = channel.acknowledge(0).await;
    say("ack", show(&acked));
    let evented = channel
        .send_event(
            "evt_4_1_3_measurement",
            "op_4_1_3_measurement",
            &json!({ "measured": true }),
        )
        .await;
    say("events", show(&evented));
    let rotated = channel.rotate().await;
    say("rotate", show(&rotated));
    let rehandshake = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await;
    say("handshake", show(&rehandshake));

    // ⛔ These three stay ALLOWED on purpose. `.1.3.1` chose not to cut a running
    // session, and the repair does not change that — it bounds it. The tail is
    // now at most the remaining lease.
    assert!(
        polled.is_ok(),
        "the session in flight still polls: {polled:?}"
    );
    assert!(acked.is_ok(), "the session in flight still acks: {acked:?}");
    assert!(
        evented.is_ok(),
        "the session in flight still emits: {evented:?}"
    );
    assert!(rotated.is_err(), "a revoked node cannot rotate");
    assert!(rehandshake.is_err(), "a revoked node cannot re-handshake");

    // And the tail is BOUNDED, which is the property the repair buys: the lease
    // still expires when it was always going to, because nothing moved it.
    let presence: Value = client
        .get(format!(
            "{}/v1/nodes/presence?node_id={node_id}",
            server.base_url()
        ))
        .header(PRINCIPAL_HEADER, &alice)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let still: UtcTimestamp = presence["lease_expires_at"]
        .as_str()
        .expect("a lease expiry")
        .parse()
        .expect("an RFC3339 expiry");
    assert_eq!(
        still, lease_at_open,
        "the refused renewal moved nothing — the session runs out on the clock \
         it already had"
    );
    say("lease unmoved", format!("{still}"));

    // `SIGNOFF-REPAIR.4.1.3.1` — measured here, decided and repaired there. This
    // block was an unasserted observation while the decision was open; it now
    // pins the answer, and the leaf's own control below proves the property that
    // answer depends on (the work is withheld, not dropped).
    enqueue(&state, &node_id, "cmd_after_revocation").await;
    let after = channel.poll(0).await;
    say("poll after enqueue", show(&after));
    let after = after.expect("the session in flight still polls");
    say(
        "commands delivered",
        format!(
            "{} — {:?}",
            after.commands.len(),
            after
                .commands
                .iter()
                .map(|c| c.command_id.clone())
                .collect::<Vec<_>>()
        ),
    );
    assert!(
        after.commands.is_empty(),
        "a revoked node is handed no new work: {:?}",
        after
            .commands
            .iter()
            .map(|c| c.command_id.clone())
            .collect::<Vec<_>>()
    );

    server.crash();
}

/// `SIGNOFF-REPAIR.4.1.3.1` — the work a revoked node is not handed is WITHHELD,
/// not dropped, and its replacement receives it.
///
/// The decision is that a node whose credential the operator has withdrawn stops
/// being handed work; the property that makes it safe is that the rows survive.
/// The filter therefore sits on the delivery read, which `poll` and the
/// handshake share, and not on the dispatch — refusing at the dispatch would
/// have destroyed the work for a node that is about to be replaced.
///
/// ⛔ `node_presence.suspended` is asserted true at the end ON PURPOSE. It means
/// *ever revoked* (migration 0012), so it stays true for the rest of a replaced
/// node's life; a delivery filter keyed on it would silently starve every
/// replaced node for ever. This control fails against that predicate and passes
/// against the one that asks whether a usable certificate exists TODAY.
#[tokio::test]
async fn a_revoked_nodes_withheld_work_is_delivered_to_its_replacement() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000302".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der,
        key_from_der(&key_der),
    );
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("the pre-revocation handshake opens a live lease");

    // The fixture must be able to deliver at all, or every assertion below is
    // vacuous (`TOOLBOX.md`: suspect the fixture before believing a number).
    // The work is the node's OWN tenant's, as every dispatch writes it: the
    // shared `enqueue` helper's fixed tenant is not this node's, and since
    // `SIGNOFF-REPAIR.5.3.6` a row of a tenant the node does not serve is
    // never offered.
    state
        .enqueue(
            &node_id,
            "cmd_before_revocation",
            &tenant,
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": "cmd_before_revocation" }),
        )
        .await
        .expect("enqueue under the node's tenant");
    let healthy = channel.poll(0).await.expect("the healthy node polls");
    assert_eq!(
        healthy.commands.len(),
        1,
        "the healthy node is handed its work: {:?}",
        healthy.commands
    );

    let response = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "the operator withdraws the credential",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200, "the revocation succeeds");

    state
        .enqueue(
            &node_id,
            "cmd_after_revocation",
            &tenant,
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": "cmd_after_revocation" }),
        )
        .await
        .expect("enqueue under the node's tenant");
    let revoked = channel
        .poll(0)
        .await
        .expect("the session in flight still polls — the tail is not cut");
    assert!(
        revoked.commands.is_empty(),
        "the revoked node is handed nothing, including the row it had already \
         been offered: {:?}",
        revoked
            .commands
            .iter()
            .map(|c| c.command_id.clone())
            .collect::<Vec<_>>()
    );
    // The ledger is not lied about — the node is told how long the inbox is, it
    // is simply not given the rows (the shape the zero-concurrency gate uses).
    assert_eq!(
        revoked.current_cursor, 2,
        "both rows are still in the ledger: {revoked:?}"
    );
    let held: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM node_inbox WHERE node_id = $1")
        .bind(&node_id)
        .fetch_one(&pool)
        .await
        .expect("count the withheld rows");
    assert_eq!(held, 2, "withheld, not dropped");

    // The replacement: the SAME node id enrols a fresh certificate while every
    // old one stays revoked — exactly what `node_replacement`'s ritual writes.
    let leaf = reasonbraid_server::ca::issue_node_leaf(
        &ensure_server_ca(&pool).await.expect("server CA"),
        &node_id,
        &format!("seed-{node_id}"),
    )
    .expect("the fixture host claim is a valid SAN");
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at) \
         VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes')",
    )
    .bind(reasonbraid_server::ca::cert_fingerprint(&leaf.cert_der))
    .bind(&node_id)
    .bind(&leaf.cert_der)
    .bind(&leaf.key_der)
    .execute(&pool)
    .await
    .expect("the replacement certificate");

    let replaced = channel.poll(0).await.expect("the replacement polls");
    let delivered: Vec<String> = replaced
        .commands
        .iter()
        .map(|c| c.command_id.clone())
        .collect();
    assert_eq!(
        delivered,
        vec![
            "cmd_before_revocation".to_string(),
            "cmd_after_revocation".to_string()
        ],
        "the withheld tail replays to the replacement, in cursor order"
    );

    // Why `node_presence.suspended` is still not the predicate, shown on the arm
    // where it actually diverges. Migration 0017 already made it
    // revoked-and-no-unrevoked, so it tracks the replacement correctly above —
    // but it never asks whether the surviving certificate is still IN DATE. Let
    // every certificate LAPSE, and the view reads a healthy node while
    // `renew_lease` has already stopped renewing. Delivery follows the renewal.
    sqlx::query(
        "UPDATE node_certificates SET expires_at = now() - interval '1 minute' WHERE node_id = $1",
    )
    .bind(&node_id)
    .execute(&pool)
    .await
    .expect("lapse every certificate");
    let presence: Value = client
        .get(format!(
            "{}/v1/nodes/presence?node_id={node_id}",
            server.base_url()
        ))
        .header(PRINCIPAL_HEADER, &alice)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        presence["suspended"],
        json!(false),
        "the view reads NOT suspended on a wholly lapsed credential: {presence}"
    );
    let lapsed = channel
        .poll(0)
        .await
        .expect("the lease outlives the certificate, so the poll still admits");
    assert!(
        lapsed.commands.is_empty(),
        "a node whose credential has lapsed is handed nothing either: {:?}",
        lapsed
            .commands
            .iter()
            .map(|c| c.command_id.clone())
            .collect::<Vec<_>>()
    );

    server.crash();
}

/// The revocation refusals are typed and audited: an unknown node is a 404, a
/// non-admin caller is the 403 + audit row, and revoking twice is the 409
/// (no active certificate remains).
#[tokio::test]
async fn revocation_refusals_are_typed_and_audited() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let role = bootstrap_role(&client, &server.base_url(), &tenant).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000301".to_string();
    let _ = seed_node_in_tenant(&pool, &tenant, &node_id).await;

    let unknown = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": "nod_00000000-0000-7000-8000-0000000003ff",
            "reason": "nope",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(unknown.status().as_u16(), 404, "an unknown node is a 404");

    // This freshly enrolled role has no TenantAdmin grant.
    let non_admin = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &role)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "self-serve",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        non_admin.status().as_u16(),
        403,
        "a non-admin caller is a 403"
    );
    let (n_denied,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM authorization_records WHERE tenant_id = $1 AND decision = 'denied'",
    )
    .bind(&tenant)
    .fetch_one(&pool)
    .await
    .expect("count denials");
    assert!(n_denied >= 1, "the refusal is audited");

    let revoked = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "legitimate",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(revoked.status().as_u16(), 200);
    let again = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "again",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(
        again.status().as_u16(),
        409,
        "a second revocation finds no active certificate"
    );

    server.crash();
}

/// THE `.2.2` renewal-race leg, deterministic at the state level: after a
/// second handshake rotates the lease (new token, bumped epoch), a renewal
/// carrying the OLD epoch matches no row — the stale heartbeat loses the race
/// instead of extending the session that fenced it. The in-tx verifier
/// refuses the stale epoch the same way (the check-vs-commit window).
#[tokio::test]
async fn a_stale_epoch_renewal_loses_the_race() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let node_id = "nod_00000000-0000-7000-8000-000000000152".to_string();
    seed_node(&pool, &node_id).await;
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);

    let (token_a, epoch_a, _expiry_a) = state
        .issue_lease(&node_id, UtcTimestamp::now())
        .await
        .expect("first lease");
    let (token_b, epoch_b, _expiry_b) = state
        .issue_lease(&node_id, UtcTimestamp::now())
        .await
        .expect("second lease rotates");
    assert_ne!(token_a, token_b, "rotation issues a fresh token");
    assert_eq!(
        epoch_b,
        epoch_a + 1,
        "every handshake bumps the lease epoch"
    );

    // THE race: the stale heartbeat's check passed (epoch_a was live when it
    // verified) but the write lands AFTER the rotation — the epoch guard
    // matches no row, and the renewal is refused instead of extending the
    // NEW session's lease.
    let raced = state
        .renew_lease(&node_id, epoch_a, UtcTimestamp::now())
        .await;
    assert!(
        raced.is_err(),
        "a renewal from a fenced epoch matches no row"
    );

    // The epoch rides the fencing check: the honest pair passes, a stale
    // epoch fails even WITH the current token (the token is never the whole
    // story).
    state
        .verify_fencing(&node_id, &token_b, epoch_b)
        .await
        .expect("the current token + epoch verify");
    assert!(
        state
            .verify_fencing(&node_id, &token_b, epoch_a)
            .await
            .is_err(),
        "a stale epoch with the current token is refused"
    );

    // The check-vs-commit window: the same guard INSIDE a transaction.
    let mut tx = pool.begin().await.expect("begin");
    assert!(
        state
            .verify_fencing_in_tx(&mut tx, &node_id, &token_b, epoch_a)
            .await
            .is_err(),
        "the in-tx verifier refuses the stale epoch"
    );
    state
        .verify_fencing_in_tx(&mut tx, &node_id, &token_b, epoch_b)
        .await
        .expect("the in-tx verifier accepts the honest pair");
    tx.commit().await.expect("commit");
}

// ── Node revocation as one guarded transaction (`SIGNOFF-REPAIR.3.3.4.10.2`) ──
//
// The SECOND of this parent's three children. The superseded shape ran the
// tenant-bound existence probe as its OWN pool query and then mutated in a third
// transaction whose UPDATE matched on `node_id` alone, so the check and the act
// read two different snapshots — and nothing recorded what the request did.
//
// The guard is EXCLUSIVE here, unlike `.10.1`'s, because this bumps the tenant's
// revocation epoch: it is a revocation in the sense the guard contract means, so
// a SHARED-guard holder is the fence that discriminates it, exactly as it was for
// `.9`. An exclusive holder would fence the superseded shape too.

// The PRODUCTION guard module, compiled into this test so a control takes the
// same lock the server takes rather than a copy of its SQL.
#[allow(dead_code)]
#[path = "../src/authority/transaction.rs"]
mod tenant_transaction;

use tenant_transaction::{transact, GuardError, GuardMode};

/// Hold one tenant guard until released, reporting when it is actually held so a
/// control never races its own fixture.
struct TenantGuardHolder {
    release: tokio::sync::oneshot::Sender<()>,
    job: tokio::task::JoinHandle<()>,
}

async fn hold_tenant_guard(
    pool: &PgPool,
    tenant: reasonbraid_core::TenantId,
    mode: GuardMode,
) -> TenantGuardHolder {
    let pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let job = tokio::spawn(async move {
        transact(&pool, &[(tenant, mode)], move |_| {
            Box::pin(async move {
                let _ = entered_tx.send(());
                let _ = release_rx.await;
                Ok::<(), GuardError>(())
            })
        })
        .await
        .expect("the holder's guarded transaction completes");
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), entered)
        .await
        .expect("the holder acquires its guard")
        .expect("the holder reports entry");
    TenantGuardHolder { release, job }
}

impl TenantGuardHolder {
    async fn release(self) {
        let _ = self.release.send(());
        tokio::time::timeout(std::time::Duration::from_secs(5), self.job)
            .await
            .expect("the holder finishes")
            .expect("the holder's task joins");
    }
}

/// The revoke POST, returning status, the receipt and the body.
async fn revoke_node_request(
    client: &reqwest::Client,
    base: &str,
    principal: &str,
    tenant: &str,
    node_id: &str,
    reason: &str,
) -> (u16, Option<String>, Value) {
    let response = client
        .post(format!("{base}/v1/nodes/revoke"))
        .header(PRINCIPAL_HEADER, principal)
        .json(&json!({ "tenant_id": tenant, "node_id": node_id, "reason": reason }))
        .send()
        .await
        .expect("revoke request");
    let status = response.status().as_u16();
    let receipt = response
        .headers()
        .get("x-reasonbraid-authorization")
        .map(|v| v.to_str().expect("an ASCII receipt").to_owned());
    (status, receipt, response.json().await.expect("revoke json"))
}

async fn node_effect(
    pool: &PgPool,
    tenant: &str,
    receipt: Option<String>,
) -> Option<reasonbraid_core::AdministrativeEffectRecord> {
    let tenant: reasonbraid_core::TenantId = tenant.parse().expect("a tenant id");
    reasonbraid_server::load_tenant_administrative_effect(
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

async fn tenant_epoch(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id = $1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .expect("read the revocation epoch")
}

async fn active_certificates(pool: &PgPool, node_id: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL",
    )
    .bind(node_id)
    .fetch_one(pool)
    .await
    .expect("count active certificates")
}

#[tokio::test]
async fn node_revocation_commits_its_admission_certificates_epoch_and_effect_together() {
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000004a1".to_string();
    let _ = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let epoch_before = tenant_epoch(&pool, &tenant).await;
    let active_before = active_certificates(&pool, &node_id).await;
    assert!(active_before >= 1);

    let (status, receipt, body) = revoke_node_request(
        &client,
        &server.base_url(),
        &alice,
        &tenant,
        &node_id,
        "compromised adapter output",
    )
    .await;
    assert_eq!(status, 200, "an eligible administrator revokes: {body}");
    assert_eq!(body["revoked_certificates"], active_before);
    assert_eq!(active_certificates(&pool, &node_id).await, 0);
    assert_eq!(
        tenant_epoch(&pool, &tenant).await,
        epoch_before + 1,
        "a node revocation advances the epoch exactly once"
    );

    let admission = reasonbraid_server::load_authorization_record(
        &pool,
        receipt
            .as_deref()
            .expect("the revocation admission receipt"),
    )
    .await
    .expect("read the revocation admission")
    .expect("the revocation admission commits");
    let effect = node_effect(&pool, &tenant, receipt)
        .await
        .expect("the effect committed with its mutation");
    assert_eq!(effect.effected_at, admission.decided_at);
    assert_eq!(
        effect.operation,
        reasonbraid_core::AdministrativeOperation::NodeRevoke {
            node_id: reasonbraid_core::AdministrativeTargetId::new(node_id.clone()).unwrap()
        }
    );
    assert!(effect.outcome.changed_protected_state());
    assert_eq!(
        effect.submitted_reason.as_ref().map(|r| r.as_str()),
        Some("compromised adapter output"),
        "the reason is persisted with the mutation, not merely checked for blankness"
    );
    let revoked: Vec<time::OffsetDateTime> = sqlx::query_scalar(
        "SELECT c.revoked_at FROM node_certificates c JOIN nodes n USING (node_id) \
         WHERE n.node_id = $1 AND n.tenant_id = $2",
    )
    .bind(&node_id)
    .bind(&tenant)
    .fetch_all(&pool)
    .await
    .expect("read the revoked certificates");
    assert_eq!(revoked.len() as i64, active_before);
    assert!(revoked
        .iter()
        .all(|at| at.unix_timestamp_nanos() == effect.effected_at.unix_nanoseconds()));
    assert_eq!(
        body["revoked_at"].as_str().unwrap(),
        effect.effected_at.to_rfc3339()
    );
    server.crash();
}

#[tokio::test]
async fn the_two_idle_revocation_states_share_one_answer_and_differ_in_the_record() {
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000004a2".to_string();
    let _ = seed_node_in_tenant(&pool, &tenant, &node_id).await;

    let (status, _, _) = revoke_node_request(
        &client,
        &server.base_url(),
        &alice,
        &tenant,
        &node_id,
        "first",
    )
    .await;
    assert_eq!(status, 200);
    let epoch_after_first = tenant_epoch(&pool, &tenant).await;

    // Repeat: the node's certificates are all revoked already — the request is
    // ALREADY SATISFIED, so the record says `no_op` behind the same 409.
    let (status, receipt, repeat_body) = revoke_node_request(
        &client,
        &server.base_url(),
        &alice,
        &tenant,
        &node_id,
        "again",
    )
    .await;
    assert_eq!(status, 409, "a repeat finds no active certificate");
    assert_eq!(
        tenant_epoch(&pool, &tenant).await,
        epoch_after_first,
        "a repeated node revocation advances no epoch"
    );
    let effect = node_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    let reasonbraid_core::AdministrativeOutcome::NoOp { detail } = &effect.outcome else {
        panic!("expected a recorded no-op, got {:?}", effect.outcome)
    };
    assert!(detail.as_str().contains("already revoked"), "{detail}");

    // A node that never had a certificate: the SAME answer, recorded `refused`.
    let bare = "nod_00000000-0000-7000-8000-0000000004a3";
    sqlx::query("INSERT INTO hosts (host_id, tenant_id, name) VALUES ($1, $2, $3)")
        .bind(format!("hst_bare_{}", &bare[4..]))
        .bind(&tenant)
        .bind(format!("bare-{bare}"))
        .execute(&pool)
        .await
        .expect("seed the host");
    sqlx::query("INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ($1, $2, $3)")
        .bind(bare)
        .bind(format!("hst_bare_{}", &bare[4..]))
        .bind(&tenant)
        .execute(&pool)
        .await
        .expect("seed a node with no certificate");

    let (status, receipt, bare_body) =
        revoke_node_request(&client, &server.base_url(), &alice, &tenant, bare, "none").await;
    assert_eq!(status, 409);
    assert_eq!(
        bare_body["code"], repeat_body["code"],
        "the wire deliberately collapses the two idle states"
    );
    let effect = node_effect(&pool, &tenant, receipt)
        .await
        .expect("recorded");
    let reasonbraid_core::AdministrativeOutcome::Refused { code, detail } = &effect.outcome else {
        panic!("expected a recorded refusal, got {:?}", effect.outcome)
    };
    assert_eq!(
        *code,
        reasonbraid_core::AdministrativeRefusal::InvalidTransition
    );
    assert_eq!(bare_body["code"], json!(code.as_str()));
    assert!(
        detail.as_str().contains("never had a certificate"),
        "{detail}"
    );
    assert_eq!(tenant_epoch(&pool, &tenant).await, epoch_after_first);
    server.crash();
}

#[tokio::test]
async fn a_missing_or_foreign_node_is_one_answer_that_records_a_refusal() {
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    // A second tenant with a real, certificated node of its own.
    let victim = client
        .post(format!("{}/v1/enrollments", server.base_url()))
        .json(&json!({ "kind": "human", "name": "victim-admin" }))
        .send()
        .await
        .expect("enroll victim")
        .json::<Value>()
        .await
        .expect("victim json");
    let victim_tenant = victim["tenant_id"].as_str().unwrap().to_string();
    let victim_node = "nod_00000000-0000-7000-8000-0000000004b1".to_string();
    let _ = seed_node_in_tenant(&pool, &victim_tenant, &victim_node).await;
    let victim_active = active_certificates(&pool, &victim_node).await;
    let victim_epoch = tenant_epoch(&pool, &victim_tenant).await;

    let absent = "nod_00000000-0000-7000-8000-0000000004bf";
    let mut messages = Vec::new();
    for target in [absent, victim_node.as_str()] {
        let (status, receipt, body) = revoke_node_request(
            &client,
            &server.base_url(),
            &alice,
            &tenant,
            target,
            "probing",
        )
        .await;
        assert_eq!(status, 404, "missing and foreign both 404: {body}");
        let effect = node_effect(&pool, &tenant, receipt)
            .await
            .expect("recorded");
        let reasonbraid_core::AdministrativeOutcome::Refused { code, .. } = &effect.outcome else {
            panic!("expected a recorded refusal, got {:?}", effect.outcome)
        };
        assert_eq!(*code, reasonbraid_core::AdministrativeRefusal::NotFound);
        messages.push(body["message"].as_str().unwrap().to_owned());
    }
    // The evidence lives in the CALLER's tenant and names only the id it
    // supplied, so the two cases stay indistinguishable to it.
    assert_ne!(messages[0], messages[1], "each message names its own id");
    assert_eq!(
        active_certificates(&pool, &victim_node).await,
        victim_active,
        "the foreign node's certificates are untouched"
    );
    assert_eq!(tenant_epoch(&pool, &victim_tenant).await, victim_epoch);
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
    server.crash();
}

#[tokio::test]
async fn the_revocation_reason_bounds_are_a_wire_contract_and_refuse_before_any_effect() {
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000004c1".to_string();
    let _ = seed_node_in_tenant(&pool, &tenant, &node_id).await;

    // ⚠️ The documented wire change: blankness was already refused; the byte
    // ceiling and the control-character rule are new, and they are the same
    // contract site authority and `.8`'s revocation publish.
    for (label, reason) in [
        ("blank", "   ".to_owned()),
        ("a control character", "compromised\nnode".to_owned()),
        ("one byte over the ceiling", "x".repeat(1025)),
    ] {
        let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM administrative_effects")
            .fetch_one(&pool)
            .await
            .expect("count effects");
        let (status, receipt, body) = revoke_node_request(
            &client,
            &server.base_url(),
            &alice,
            &tenant,
            &node_id,
            &reason,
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
        // The admission still commits: an admitted caller who sent something
        // malformed is a fact worth keeping.
        assert!(
            node_effect(&pool, &tenant, receipt).await.is_none(),
            "{label}: the admission exists and carries no effect"
        );
        assert!(active_certificates(&pool, &node_id).await >= 1);
    }

    // Exactly at the ceiling succeeds, so the bound is checked at its edge.
    let (status, _, body) = revoke_node_request(
        &client,
        &server.base_url(),
        &alice,
        &tenant,
        &node_id,
        &"x".repeat(1024),
    )
    .await;
    assert_eq!(
        status, 200,
        "a reason exactly at the ceiling is usable: {body}"
    );
    server.crash();
}

#[tokio::test]
async fn authority_that_ends_while_a_node_revocation_waits_refuses_it() {
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-0000000004d1".to_string();
    let _ = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let tenant_typed: reasonbraid_core::TenantId = tenant.parse().unwrap();
    let epoch_before = tenant_epoch(&pool, &tenant).await;

    // ⚠️ SHARED, and that is what makes this control discriminating: the
    // superseded admission took the shared guard too, so an EXCLUSIVE holder
    // would fence the old shape as well and prove nothing. This repair's
    // exclusive acquisition must wait behind a shared holder; the old shape's
    // shared admission walked straight through one.
    let holder = hold_tenant_guard(&pool, tenant_typed, GuardMode::Shared).await;
    let (base2, client2, admin, tenant2, node2) = (
        server.base_url(),
        client.clone(),
        alice.clone(),
        tenant.clone(),
        node_id.clone(),
    );
    let request = tokio::spawn(async move {
        revoke_node_request(&client2, &base2, &admin, &tenant2, &node2, "queued").await
    });
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    assert!(!request.is_finished(), "the revocation is waiting");
    assert!(active_certificates(&pool, &node_id).await >= 1);

    // End the caller's OWN administration underneath the blocked request. The
    // decision time is sampled after the guard wait, so this must be seen.
    sqlx::query(
        "UPDATE authority_grants SET status = 'revoked' \
         WHERE tenant_id = $1 AND subject_id = $2",
    )
    .bind(&tenant)
    .bind(&alice)
    .execute(&pool)
    .await
    .expect("end the caller's authority");
    holder.release().await;

    let (status, receipt, body) = tokio::time::timeout(std::time::Duration::from_secs(10), request)
        .await
        .expect("the revocation completes")
        .expect("the request task joins");
    assert_eq!(
        status, 403,
        "authority that ended during the wait is gone: {body}"
    );
    assert!(
        active_certificates(&pool, &node_id).await >= 1,
        "a denied revocation revokes no certificate"
    );
    // The raw UPDATE above ends the grant WITHOUT the application's epoch bump,
    // so any advance here could only have come from the blocked request.
    assert_eq!(tenant_epoch(&pool, &tenant).await, epoch_before);
    assert!(
        node_effect(&pool, &tenant, receipt).await.is_none(),
        "a denial records no effect"
    );
    server.crash();
}

/// Wait until some session in this database is blocked on a lock while running a
/// statement naming `table`. An uncompleted task or a sleep is never evidence
/// that the lock was actually reached (`authority_transaction`'s rule, applied
/// to a table lock rather than to the tenant guard).
async fn blocked_on(pool: &PgPool, table: &str) -> i32 {
    let waited = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let pid: Option<i32> = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock' \
                   AND pid <> pg_backend_pid() AND query LIKE $1 LIMIT 1",
            )
            .bind(format!("%{table}%"))
            .fetch_optional(pool)
            .await
            .expect("read pg_stat_activity");
            if let Some(pid) = pid {
                return pid;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await;
    waited.unwrap_or_else(|_| panic!("nothing ever blocked on {table}"))
}

/// `SIGNOFF-REPAIR.4.2.1` — a rotation that was already in flight must not leave
/// a live certificate behind a revocation.
///
/// Measured rather than reasoned about (`.3.4.3.1.3`). `rotate` verifies the
/// proof, looks up the host and inserts the new certificate as three separate
/// statements with no transaction and no tenant guard, so its DECISION (this
/// certificate is unrevoked) and its EFFECT (a new active certificate) are not
/// atomic with respect to a revocation that lands between them.
///
/// ⚠️ **The pause is artificial; the ordering is not.** The rotation is held at
/// its host lookup by an exclusive lock on `hosts`, a table the revocation path
/// never touches (verified: no statement in `node_admin.rs`, `authority.rs`,
/// `transaction.rs` or `effects.rs` names it). Unrepaired, that lookup sits
/// AFTER the proof check, so the rotation is stalled having already decided the
/// certificate is good; in production the same gap is the lookup plus key
/// generation plus certificate signing — small, but the revocation only has to
/// fit inside it, and the `nodes` foreign key then forces the insert to land
/// after the revocation commits rather than before it.
///
/// Repaired, the same lock stalls the rotation at the statement that TAKES the
/// node row, so it has decided nothing yet and re-reads the certificate on the
/// far side of the revocation. Both arms below are asserted, because the repair
/// claims both orders are correct and a claim that is not tested is a guess.
///
/// 🔴 Why this matters more than it reads: `.4.1.3` and `.4.1.3.1` both gate on
/// "this node holds a certificate that is neither revoked nor expired". A
/// certificate that survives the revocation restores the node's lease renewal
/// AND its work delivery.
#[tokio::test]
async fn a_rotation_in_flight_cannot_outlive_a_revocation() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, alice) = bootstrap_admin(&client, &server.base_url()).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000401".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der,
        key_from_der(&key_der),
    );

    // Hold `hosts` so the rotation stalls at its host lookup — after its proof
    // check has already decided the old certificate is good.
    let mut hold = pool
        .acquire()
        .await
        .expect("a connection for the table lock");
    sqlx::query("BEGIN")
        .execute(&mut *hold)
        .await
        .expect("begin");
    sqlx::query("LOCK TABLE hosts IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *hold)
        .await
        .expect("hold the hosts table");

    let rotating = tokio::spawn(async move { channel.rotate().await.is_ok() });
    let stalled = blocked_on(&pool, "hosts").await;
    println!("  .4.2.1 rotation stalled at its host lookup, pid {stalled}");

    // The whole revocation now runs and commits inside that gap.
    let revoked = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "reason": "the operator withdraws this node",
        }))
        .send()
        .await
        .expect("the revocation answers");
    assert_eq!(
        revoked.status().as_u16(),
        200,
        "the revocation completes while the rotation is stalled: {}",
        revoked.text().await.unwrap_or_default()
    );

    sqlx::query("COMMIT")
        .execute(&mut *hold)
        .await
        .expect("release hosts");
    drop(hold);
    let rotated = rotating.await.expect("the rotation task");
    println!(
        "  .4.2.1 rotation resumed after the revocation: {}",
        if rotated { "ALLOWED" } else { "refused" }
    );

    let (live,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM node_certificates \
         WHERE node_id = $1 AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("count the live certificates");
    println!("  .4.2.1 live certificates after the revocation: {live}");

    // THE INVARIANT, and it is the one `.4.1.3`/`.4.1.3.1` rest on: a revoked
    // node holds no usable certificate, whatever raced the revocation.
    assert_eq!(
        live, 0,
        "a revoked node must hold NO usable certificate — one that survives \
         restores its lease renewal and its work delivery"
    );

    // THE OTHER ORDER, asserted rather than assumed: a rotation that COMPLETES
    // before a revocation is not a way to survive it either — the revocation's
    // `WHERE revoked_at IS NULL` covers whatever the rotation just added.
    let other = "nod_00000000-0000-7000-8000-000000000402".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &other).await;
    let ahead = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        other.clone(),
        cert_der,
        key_from_der(&key_der),
    );
    ahead.rotate().await.expect("an unraced rotation succeeds");
    let (before,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL",
    )
    .bind(&other)
    .fetch_one(&pool)
    .await
    .expect("count before the revocation");
    assert_eq!(
        before, 2,
        "the rotation is additive: the old identity stays live"
    );
    let revoked = client
        .post(format!("{}/v1/nodes/revoke", server.base_url()))
        .header(PRINCIPAL_HEADER, &alice)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": other,
            "reason": "withdrawn after a completed rotation",
        }))
        .send()
        .await
        .expect("the revocation answers");
    assert_eq!(revoked.status().as_u16(), 200, "the revocation succeeds");
    let (after,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL",
    )
    .bind(&other)
    .fetch_one(&pool)
    .await
    .expect("count after the revocation");
    assert_eq!(
        after, 0,
        "the revocation covers BOTH identities — a completed rotation is not a \
         way to outlive it"
    );

    // ⚠️ ARM 3 — THE LOCK ITSELF, and it is here because the first arm does NOT
    // discriminate it. Removing `FOR UPDATE OF n` leaves arm 1 green: that arm
    // stalls the rotation at the host lookup, which the repair made its FIRST
    // statement, so moving the proof check behind it is enough on its own THERE.
    // It is not enough in general — the proof check and the insert are separate
    // statements, and READ COMMITTED gives each its own snapshot, so a
    // revocation can still commit between them. No fixture can stall the
    // rotation in that gap, because nothing between those two statements touches
    // the database at all.
    //
    // So the lock is asserted DIRECTLY: hold the node row, and the rotation must
    // wait for it. Without `FOR UPDATE OF n` the rotation sails past and nothing
    // is ever observed waiting, so this arm times out and fails — which is the
    // discrimination arm 1 lacks (`docs/knowledge/proving-a-race-is-closed.md`:
    // a control that passes against the superseded design is not testing the
    // repair).
    let third = "nod_00000000-0000-7000-8000-000000000403".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &third).await;
    let serialized = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        third.clone(),
        cert_der,
        key_from_der(&key_der),
    );
    let mut node_row = pool.acquire().await.expect("a connection for the node row");
    sqlx::query("BEGIN")
        .execute(&mut *node_row)
        .await
        .expect("begin");
    sqlx::query("SELECT 1 FROM nodes WHERE node_id = $1 FOR UPDATE")
        .bind(&third)
        .execute(&mut *node_row)
        .await
        .expect("hold the node row a revocation would lock");
    let rotating = tokio::spawn(async move { serialized.rotate().await.is_ok() });
    let waiting = blocked_on(&pool, "FOR UPDATE OF n").await;
    println!("  .4.2.1 rotation waits on the node row a revocation locks, pid {waiting}");
    sqlx::query("COMMIT")
        .execute(&mut *node_row)
        .await
        .expect("release the node row");
    drop(node_row);
    assert!(
        rotating.await.expect("the rotation task"),
        "once the node row is free the rotation completes normally"
    );

    server.crash();
}

/// Register a certificate for a node exactly as the enrollment path stores one,
/// optionally already revoked. Returns its fingerprint.
async fn register_certificate(
    pool: &PgPool,
    node_id: &str,
    cert_der: &[u8],
    key_der: &[u8],
    revoked: bool,
) -> String {
    let fingerprint = reasonbraid_server::ca::cert_fingerprint(cert_der);
    sqlx::query(
        "INSERT INTO node_certificates \
         (cert_fingerprint, node_id, cert_der, key_der, issued_at, expires_at, revoked_at) \
         VALUES ($1, $2, $3, $4, now(), now() + interval '10 minutes', \
                 CASE WHEN $5 THEN now() ELSE NULL END)",
    )
    .bind(&fingerprint)
    .bind(node_id)
    .bind(cert_der)
    .bind(key_der)
    .bind(revoked)
    .execute(pool)
    .await
    .expect("register the certificate");
    fingerprint
}

/// `SIGNOFF-REPAIR.4.2.6` — each rung of the certificate-proof ladder has its
/// own negative, and each one is proved to REACH the rung it names.
///
/// The control this replaces presents `cert_der: "00"`. That decodes, fails the
/// chain check, and stops — so what looked like coverage of "a bad proof is
/// refused" was coverage of "an unparseable certificate is refused". The
/// signature check, which is the one a forger has to beat, had no negative at
/// all.
///
/// ⚠️ **Every rung answers the same `401` on the wire, deliberately** (a node
/// with no certificate and a node with a bad proof must fail identically — no
/// existence leak). So the wire cannot say which rung refused, and these
/// fixtures prove it by CONSTRUCTION instead: each one satisfies every rung
/// except the one it targets, and the POSITIVE control below differs from the
/// signature negative in exactly one factor — the signing key — so its success
/// proves every earlier rung was satisfied by that fixture too.
#[tokio::test]
async fn every_rung_of_the_proof_ladder_has_its_own_negative() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (tenant, _alice) = bootstrap_admin(&reqwest::Client::new(), &server.base_url()).await;
    let ca = ensure_server_ca(&pool).await.expect("server CA");

    let node_id = "nod_00000000-0000-7000-8000-000000000501".to_string();
    let other_id = "nod_00000000-0000-7000-8000-000000000502".to_string();
    // `seed_node_in_tenant` already registers ONE live certificate; these
    // fixtures add their own, so the node's own is revoked first and the ladder
    // is exercised against exactly the certificate each rung presents.
    let _ = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let _ = seed_node_in_tenant(&pool, &tenant, &other_id).await;
    sqlx::query("UPDATE node_certificates SET revoked_at = now() WHERE node_id = ANY($1)")
        .bind(vec![node_id.clone(), other_id.clone()])
        .execute(&pool)
        .await
        .expect("clear the seeded certificates");

    let attempt = |cert_der: Vec<u8>, key: rcgen::KeyPair, as_node: String| {
        let base = server.base_url();
        async move {
            let channel = reasonbraid_node::NodeChannel::new(base, as_node.clone(), cert_der, key);
            channel
                .handshake(&reasonbraid_node::HandshakeRequest {
                    channel_version: reasonbraid_node::CHANNEL_VERSION,
                    node_id: as_node,
                    last_acked_cursor: 0,
                    pending_operations: vec![],
                    ambiguous_attempts: vec![],
                    cert_der: String::new(),
                    proof_signature: String::new(),
                    nonce: String::new(),
                    extensions: None,
                })
                .await
        }
    };
    fn refused(
        r: &Result<reasonbraid_node::HandshakeResponse, reasonbraid_node::ChannelError>,
    ) -> bool {
        matches!(
            r,
            Err(reasonbraid_node::ChannelError::Server { status: 401, .. })
        )
    }

    // ── Rung 1: the certificate does not parse. The rung the old fixture tested.
    let junk = reasonbraid_server::ca::issue_node_leaf(&ca, &node_id, "ladder-host")
        .expect("the fixture host claim is a valid SAN");
    let unparseable = attempt(vec![0x00], key_from_der(&junk.key_der), node_id.clone()).await;
    assert!(refused(&unparseable), "unparseable: {unparseable:?}");

    // ── Rung 2: well-formed, but chains to nobody. Its fingerprint IS registered
    // and live, so every LATER rung would pass — only the chain can refuse it.
    let foreign_key = rcgen::KeyPair::generate().expect("a foreign key");
    let mut params =
        rcgen::CertificateParams::new(vec!["ladder-host".to_string()]).expect("foreign params");
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, format!("node:{node_id}"));
    let foreign = params
        .self_signed(&foreign_key)
        .expect("a self-signed foreign leaf");
    register_certificate(
        &pool,
        &node_id,
        foreign.der(),
        &foreign_key.serialize_der(),
        false,
    )
    .await;
    let unchained = attempt(
        foreign.der().to_vec(),
        key_from_der(&foreign_key.serialize_der()),
        node_id.clone(),
    )
    .await;
    assert!(
        refused(&unchained),
        "a well-formed certificate that chains to nobody is refused even though \
         its fingerprint is registered and live: {unchained:?}"
    );

    // ── Rung 3: issued by the REAL CA, never registered. Chain passes; the row
    // lookup finds nothing.
    let stranger = reasonbraid_server::ca::issue_node_leaf(&ca, &node_id, "ladder-host")
        .expect("the fixture host claim is a valid SAN");
    let unregistered = attempt(
        stranger.cert_der.clone(),
        key_from_der(&stranger.key_der),
        node_id.clone(),
    )
    .await;
    assert!(refused(&unregistered), "unregistered: {unregistered:?}");

    // ── Rung 4a: registered, live, real CA — but to a DIFFERENT node.
    let others = reasonbraid_server::ca::issue_node_leaf(&ca, &other_id, "ladder-host")
        .expect("the fixture host claim is a valid SAN");
    register_certificate(&pool, &other_id, &others.cert_der, &others.key_der, false).await;
    let borrowed = attempt(
        others.cert_der.clone(),
        key_from_der(&others.key_der),
        node_id.clone(),
    )
    .await;
    assert!(
        refused(&borrowed),
        "another node's live certificate is refused: {borrowed:?}"
    );

    // ── Rung 4b: this node's own, real CA, registered — and REVOKED.
    let dead = reasonbraid_server::ca::issue_node_leaf(&ca, &node_id, "ladder-host")
        .expect("the fixture host claim is a valid SAN");
    register_certificate(&pool, &node_id, &dead.cert_der, &dead.key_der, true).await;
    let revoked = attempt(
        dead.cert_der.clone(),
        key_from_der(&dead.key_der),
        node_id.clone(),
    )
    .await;
    assert!(refused(&revoked), "a revoked certificate: {revoked:?}");

    // ── Rung 5: THE ONE THAT HAD NO NEGATIVE. Everything above is satisfied —
    // real CA, registered, this node, live — and only the signature is wrong.
    let live = reasonbraid_server::ca::issue_node_leaf(&ca, &node_id, "ladder-host")
        .expect("the fixture host claim is a valid SAN");
    register_certificate(&pool, &node_id, &live.cert_der, &live.key_der, false).await;
    let impostor = rcgen::KeyPair::generate().expect("an impostor key");
    let forged = attempt(
        live.cert_der.clone(),
        key_from_der(&impostor.serialize_der()),
        node_id.clone(),
    )
    .await;
    assert!(
        refused(&forged),
        "a live, registered, correctly-chained certificate presented with \
         someone else's signature is refused: {forged:?}"
    );

    // ── The POSITIVE control: the same certificate, the same node, the same
    // everything — and its OWN key. Its success is what proves the fixture above
    // reached the signature rung rather than failing earlier for a reason the
    // identical `401` would have hidden.
    let genuine = attempt(
        live.cert_der.clone(),
        key_from_der(&live.key_der),
        node_id.clone(),
    )
    .await;
    assert!(
        genuine.is_ok(),
        "the SAME certificate with its own key must succeed — otherwise the \
         signature negative above proved nothing: {genuine:?}"
    );

    server.crash();
}

/// `SIGNOFF-REPAIR.4.2.2` — REPRODUCTION: what does replaying a captured proof do?
///
/// Measured rather than reasoned about (`.3.4.3.1.3`). Both proofs are computed
/// with the node crate's OWN public helpers, so the bytes are the real node's
/// canonicalization and not a third hand-written copy of the wire contract —
/// which is precisely why `.4.2.6` left this fixture to this leaf.
///
/// The coverage each proof signs is:
///
/// * handshake — `{channel_version, node_id, last_acked_cursor, pending_operations, ambiguous_attempts}`
/// * rotate — `{channel_version, node_id, cert_der}`, which is **entirely static**
///   for a given node and certificate
///
/// each now carrying a `nonce` the node chooses per request. Before that field
/// existed the rotate coverage was ENTIRELY STATIC for a given node and
/// certificate, and the measurement was:
///
/// ```text
/// handshake, legitimate  200
/// handshake, REPLAYED    200   the replay took a NEW lease
///                              the original node's next heartbeat: 401
/// rotate,    legitimate  200
/// rotate,    REPLAYED    200   two DISTINCT private keys from one captured request
/// ```
///
/// The legitimate node was fenced out of its own session by a replay of its own
/// bytes, and one captured rotate yielded a second private key.
#[tokio::test]
async fn a_captured_proof_cannot_be_replayed() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();
    let (tenant, _alice) = bootstrap_admin(&client, &base).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000601".to_string();
    let (cert_der, key_der) = seed_node_in_tenant(&pool, &tenant, &node_id).await;
    let key = key_from_der(&key_der);
    let cert_hex = reasonbraid_server::ca::to_hex(&cert_der);

    // ── The captured HANDSHAKE: one body, computed once, sent twice.
    let nonce = reasonbraid_node::fresh_proof_nonce();
    let proof = reasonbraid_node::compute_cert_proof(
        &key,
        reasonbraid_node::CHANNEL_VERSION,
        &node_id,
        0,
        &[],
        &[],
        &nonce,
    );
    let captured = json!({
        "channel_version": reasonbraid_node::CHANNEL_VERSION,
        "node_id": node_id,
        "last_acked_cursor": 0,
        "pending_operations": [],
        "ambiguous_attempts": [],
        "cert_der": cert_hex,
        "proof_signature": proof,
        "nonce": nonce,
    });
    let send = |body: Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            let r = client
                .post(format!("{base}/v1/nodes/handshake"))
                .json(&body)
                .send()
                .await
                .expect("the handshake answers");
            (
                r.status().as_u16(),
                r.json::<Value>().await.unwrap_or_default(),
            )
        }
    };
    let (first_status, first) = send(captured.clone()).await;
    assert_eq!(
        first_status, 200,
        "the legitimate handshake succeeds: {first}"
    );
    let (replay_status, replayed) = send(captured.clone()).await;
    assert_eq!(
        replay_status, 401,
        "the SAME bytes a second time are refused: {replayed}"
    );

    // ⛔ And the refusal must not have cost the legitimate node anything: its
    // lease is untouched and its heartbeat still works. A replay defence that
    // fenced the real session would be worse than the defect.
    let token = first["fencing_token"].as_str().expect("a fencing token");
    let beat = client
        .post(format!("{base}/v1/nodes/heartbeat"))
        .json(&json!({
            "channel_version": reasonbraid_node::CHANNEL_VERSION,
            "node_id": node_id,
            "fencing_token": token,
            "lease_epoch": first["lease_epoch"],
        }))
        .send()
        .await
        .expect("the heartbeat answers");
    assert_eq!(
        beat.status().as_u16(),
        200,
        "the legitimate node keeps its session — before the repair the replay \
         took the lease and this answered 401"
    );

    // A FRESH nonce over the same facts is admitted: this refuses replays, not
    // reconnects. A node whose response was lost retries and is served.
    let retry_nonce = reasonbraid_node::fresh_proof_nonce();
    let retry_proof = reasonbraid_node::compute_cert_proof(
        &key,
        reasonbraid_node::CHANNEL_VERSION,
        &node_id,
        0,
        &[],
        &[],
        &retry_nonce,
    );
    let mut retry = captured.clone();
    retry["proof_signature"] = json!(retry_proof);
    retry["nonce"] = json!(retry_nonce);
    let (retry_status, retry_body) = send(retry).await;
    assert_eq!(
        retry_status, 200,
        "a reconnect with a fresh nonce is still served: {retry_body}"
    );

    // ── The captured ROTATE: the severe one, because each answer carries a key.
    let rotate_nonce = reasonbraid_node::fresh_proof_nonce();
    let rotate_proof = reasonbraid_node::compute_rotate_proof(
        &key,
        reasonbraid_node::CHANNEL_VERSION,
        &node_id,
        &cert_hex,
        &rotate_nonce,
    );
    let captured_rotate = json!({
        "channel_version": reasonbraid_node::CHANNEL_VERSION,
        "node_id": node_id,
        "cert_der": cert_hex,
        "proof_signature": rotate_proof,
        "nonce": rotate_nonce,
    });
    let rotate = |body: Value| {
        let client = client.clone();
        let base = base.clone();
        async move {
            let r = client
                .post(format!("{base}/v1/nodes/rotate"))
                .json(&body)
                .send()
                .await
                .expect("the rotate answers");
            (
                r.status().as_u16(),
                r.json::<Value>().await.unwrap_or_default(),
            )
        }
    };
    let (r1_status, r1) = rotate(captured_rotate.clone()).await;
    assert_eq!(r1_status, 200, "the legitimate rotation succeeds: {r1}");
    let (r2_status, r2) = rotate(captured_rotate.clone()).await;
    assert_eq!(
        r2_status, 401,
        "THE SEVERE ARM: the same captured rotate a second time must not answer \
         with a second private key: {r2}"
    );
    assert!(
        r2["key_der"].is_null(),
        "and no key material comes back at all: {r2}"
    );

    // The certificates the node holds are the count the repair implies: the one
    // it was seeded with, plus exactly ONE from the single admitted rotation.
    let (issued,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM node_certificates WHERE node_id = $1 AND revoked_at IS NULL",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("count the live certificates");
    assert_eq!(
        issued, 2,
        "one seeded certificate plus one rotation — before the repair the replay \
         made this 3"
    );

    server.crash();
}

/// `SIGNOFF-REPAIR.4.2.3` — a heartbeat whose pre-check passed cannot revive a
/// lease that lapsed before its write landed.
///
/// The window is between two STATEMENTS on the pool: `verify_fencing` reads
/// `lease_expires_at` and refuses an expired lease, then `renew_lease` writes a
/// fresh expiry with a `WHERE` that names the node, the epoch and the
/// certificate — and never the expiry. The `.2.2` rule (fold the condition into
/// the write) was applied to the epoch, and `.4.1.3` applied it to the
/// credential; the expiry was the one the pre-check still owned alone.
///
/// ⚠️ **The pause is artificial; the ordering is not.** The lease row is held by
/// a control transaction, so the renewal's `UPDATE` blocks on the row lock while
/// its pre-check has already passed — and `blocked_on` proves it is waiting
/// there rather than assuming it (`authority_transaction`'s rule). The lapse is
/// then a real committed expiry, not a mocked clock. In production the same gap
/// is scheduler latency, a saturated pool or a slow statement, and the lease only
/// has to reach its own expiry inside it.
///
/// 🔴 Why a revived lease matters: presence, delivery and every fenced write are
/// functions of the lease clock. `lease_expiry_flips_presence_offline_and_refuses_channel_traffic`
/// asserts a heartbeat cannot resurrect an expired lease — but only in the
/// SEQUENTIAL order, where `verify_fencing` refuses first. That control passes
/// against the unrepaired code, which is precisely why the race shipped.
#[tokio::test]
async fn a_heartbeat_cannot_revive_a_lease_that_lapsed_mid_request() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let node_id = "nod_00000000-0000-7000-8000-000000000404".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("handshake");

    let presence = async || -> Value {
        client
            .get(format!(
                "{}/v1/nodes/presence?node_id={node_id}",
                server.base_url()
            ))
            .header(PRINCIPAL_HEADER, SEED_READER)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    };
    assert_eq!(
        presence().await["online"],
        json!(true),
        "the handshake made the node online"
    );

    // Hold the lease row. `verify_fencing` is a plain `SELECT` and walks
    // straight through it; `renew_lease`'s `UPDATE` cannot.
    let mut hold = pool
        .acquire()
        .await
        .expect("a connection for the lease row");
    sqlx::query("BEGIN")
        .execute(&mut *hold)
        .await
        .expect("begin");
    sqlx::query("SELECT 1 FROM node_leases WHERE node_id = $1 FOR UPDATE")
        .bind(&node_id)
        .execute(&mut *hold)
        .await
        .expect("hold the lease row");

    let beating = {
        let channel = channel.clone();
        tokio::spawn(async move { channel.heartbeat().await })
    };
    let stalled = blocked_on(&pool, "UPDATE node_leases").await;
    println!(
        "  .4.2.3 renewal stalled at its UPDATE, pid {stalled} — its pre-check has already passed"
    );

    // The lease reaches its expiry INSIDE that gap, and commits. The holder
    // already owns the row, so this write is free and the renewal stays queued.
    sqlx::query(
        "UPDATE node_leases SET lease_expires_at = now() - interval '1 second' WHERE node_id = $1",
    )
    .bind(&node_id)
    .execute(&mut *hold)
    .await
    .expect("the lease lapses while the renewal waits");
    sqlx::query("COMMIT")
        .execute(&mut *hold)
        .await
        .expect("release the lease row");
    drop(hold);

    let renewed = beating.await.expect("the heartbeat task");
    println!(
        "  .4.2.3 renewal resumed after the lease lapsed: {}",
        match &renewed {
            Ok(r) => format!("ALLOWED, new expiry {}", r.lease_expires_at.to_rfc3339()),
            Err(e) => format!("refused ({e})"),
        }
    );

    // THE INVARIANT: the lease was dead at the instant of the write, so the
    // write must not have happened. Asserted on the STORE as well as the wire —
    // a refusal that still moved the row would be the same defect with a
    // politer answer.
    let (live,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM node_leases WHERE node_id = $1 AND lease_expires_at > now()",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("count the live leases");
    assert_eq!(
        live, 0,
        "a lease that lapsed before the write landed must stay lapsed — a \
         revived one restores presence, delivery and every fenced write"
    );
    let refusal = renewed
        .expect_err("and the node is told so, rather than handed an expiry it does not hold");
    // ⚠️ The WORDING is its own claim, and its own repair part. The UPDATE now
    // has three ways to match no row — fenced epoch, withdrawn credential,
    // lapsed lease — and `classify_renewal_refusal` has to name the third or a
    // node whose lease simply ran out is told its token was refused. The same
    // request in the SEQUENTIAL order (below) is answered by `verify_fencing`
    // with "expired"; the raced order must not answer differently, or the wire
    // contract is a function of the timing.
    assert!(
        refusal.to_string().contains("expired"),
        "the refusal must name the LAPSE, not blame a token that is perfectly \
         good — the sequential order answers `expired` and the raced order must \
         agree; got: {refusal}"
    );
    assert_eq!(
        presence().await["online"],
        json!(false),
        "presence stays offline: the write and the published fact read the same \
         column on the same clock"
    );

    // The node's remedy is unchanged and still works: only a fresh key-proof
    // restores the channel.
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.clone(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("re-handshake");
    assert_eq!(presence().await["online"], json!(true));
    channel.heartbeat().await.expect("the fresh lease renews");

    server.crash();
}

const PROCESS_LEASE_SKEW: time::Duration = time::Duration::minutes(10);

fn skewed_lease_observation() -> UtcTimestamp {
    let skewed = OffsetDateTime::now_utc() + PROCESS_LEASE_SKEW;
    let fraction = skewed.nanosecond() / 1_000 * 1_000 + 123;
    UtcTimestamp::from_unix_parts(skewed.unix_timestamp(), fraction)
        .expect("the skewed observation is in the UTC calendar")
}

/// `SIGNOFF-REPAIR.4.2.3.1` — a lease lasts `LEASE_TTL` of DATABASE time
/// whatever the server process believes the time is.
///
/// The defect this closes: the column had readers on two clocks.
/// `node_presence.online` — the product's published answer to "is this node
/// online?" — and `renew_lease`'s own `WHERE` compared it against the database's
/// `now()`, while both admission checks compared it against the process's
/// process clock. Whichever clock read it, the value was written as the process
/// clock plus `LEASE_TTL`. With the process clock ahead of the database by
/// `S`, the lease was observably live for `LEASE_TTL + S`, and behind, for
/// `LEASE_TTL - S`. The published 60 s was a nominal TTL, not one any reader
/// was given.
///
/// ⚠️ **The two clocks are the same host in every fixture this project has**, so
/// a control has to DRIVE one of them or it measures nothing (`.3.4.3.1.3`'s
/// prohibition on writing up an unreproduced skew). `issue_lease` takes the
/// server's own instant as a parameter, and that parameter is the seam: it is
/// what a process whose clock is wrong would pass. The control passes an
/// instant ten minutes ahead and then reads the row back on the database clock.
/// Against the unrepaired product it reported `660.0 s of lease left`.
///
/// ⭐ `last_seen_at` is asserted FIRST, and it is not decoration: it is the
/// server's own observation instant, so it carries the full injected skew and
/// proves the injection LANDED. Without it a repair that silently ignored the
/// parameter and a fixture that silently passed the right one would look
/// identical.
#[tokio::test]
async fn an_issued_lease_lasts_one_ttl_of_database_time() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let node_id = "nod_00000000-0000-7000-8000-000000000431".to_string();
    seed_node(&pool, &node_id).await;

    let skewed = skewed_lease_observation();
    let (_token, _epoch, handed_to_the_node) = state
        .issue_lease(&node_id, skewed)
        .await
        .expect("a lease issues under a skewed process clock");

    let (last_seen, issued, stored, remaining): (
        OffsetDateTime,
        OffsetDateTime,
        OffsetDateTime,
        f64,
    ) = sqlx::query_as(
        "SELECT last_seen_at, issued_at, lease_expires_at, \
                    EXTRACT(EPOCH FROM (lease_expires_at - now()))::float8 \
             FROM node_leases WHERE node_id = $1",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("read the lease row back");

    assert_eq!(
        last_seen.unix_timestamp_nanos() + 123,
        skewed.unix_nanoseconds(),
        "the stored observation preserves the skew at microsecond precision"
    );
    assert_eq!(last_seen.nanosecond() % 1_000, 0);
    assert_eq!(issued, last_seen);
    println!(
        "  .4.2.3.1 issue_lease with the process clock {} min ahead: stored expiry {stored}, \
         {remaining:.1} s of lease left on the DATABASE clock",
        PROCESS_LEASE_SKEW.whole_minutes()
    );

    assert_eq!(LEASE_TTL, std::time::Duration::from_secs(60));
    let ttl = LEASE_TTL.as_secs_f64();
    assert!(
        remaining > ttl - 5.0 && remaining <= ttl,
        "a lease must last {ttl} s on the clock its readers use; this one has \
         {remaining:.1} s left, so its real duration is the TTL plus the \
         process↔database skew and the published TTL is nominal"
    );
    assert_eq!(
        handed_to_the_node.unix_nanoseconds(),
        stored.unix_timestamp_nanos(),
        "the handshake must hand the node the expiry the store actually holds"
    );
}

/// `SIGNOFF-REPAIR.4.2.3.1`, the second writer — a RENEWED lease lasts
/// `LEASE_TTL` of database time too.
///
/// Separate from the issue control rather than a second arm of it: they are two
/// statements and a repair to one is not evidence about the other, so each has
/// to be able to go red on its own. The lease here is issued on an HONEST clock
/// so the renewal is the only skewed writer in the fixture.
#[tokio::test]
async fn a_renewed_lease_lasts_one_ttl_of_database_time() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let node_id = "nod_00000000-0000-7000-8000-000000000432".to_string();
    seed_node(&pool, &node_id).await;

    let (_token, epoch, _issued) = state
        .issue_lease(&node_id, UtcTimestamp::now())
        .await
        .expect("the session opens on an honest clock");

    let skewed = skewed_lease_observation();
    let handed_to_the_node = state
        .renew_lease(&node_id, epoch, skewed)
        .await
        .expect("the heartbeat renews under a skewed process clock");

    let (last_seen, stored, remaining): (OffsetDateTime, OffsetDateTime, f64) = sqlx::query_as(
        "SELECT last_seen_at, lease_expires_at, \
                    EXTRACT(EPOCH FROM (lease_expires_at - now()))::float8 \
             FROM node_leases WHERE node_id = $1",
    )
    .bind(&node_id)
    .fetch_one(&pool)
    .await
    .expect("read the lease row back");

    assert_eq!(
        last_seen.unix_timestamp_nanos() + 123,
        skewed.unix_nanoseconds(),
        "the stored observation preserves the skew at microsecond precision"
    );
    assert_eq!(last_seen.nanosecond() % 1_000, 0);
    println!(
        "  .4.2.3.1 renew_lease with the process clock {} min ahead: stored expiry {stored}, \
         {remaining:.1} s of lease left on the DATABASE clock",
        PROCESS_LEASE_SKEW.whole_minutes()
    );

    let ttl = LEASE_TTL.as_secs_f64();
    assert!(
        remaining > ttl - 5.0 && remaining <= ttl,
        "a renewal must grant {ttl} s on the clock its readers use; this one \
         granted {remaining:.1} s, so a heartbeat from a process whose clock \
         runs ahead extends the session further than the contract allows"
    );
    assert_eq!(
        handed_to_the_node.unix_nanoseconds(),
        stored.unix_timestamp_nanos(),
        "the heartbeat must hand the node the expiry the store actually holds"
    );
}

/// `SIGNOFF-REPAIR.4.2.4` — a fenced session's `ack` cannot mark another
/// session's delivery acknowledged.
///
/// `ack` ran as THREE separate pool statements: `verify_fencing`, the cursor
/// read, and the `UPDATE` that marks inbox rows terminal. `events` closed the
/// same window in `.2.2` by re-verifying INSIDE its transaction with the lease
/// row locked; `ack` never got that treatment, so a handshake landing between
/// the admission check and the write rotated the lease under a write that then
/// committed anyway.
///
/// 🔴 Why an ack is the one to care about: `acknowledged_at` is the retention
/// prune's DELETE predicate (`authority/node_admin.rs`, `AND acknowledged_at IS
/// NOT NULL AND acknowledged_at <= cutoff`). A stale ack does not merely record
/// a wrong fact — it makes work the new session is still holding eligible for
/// deletion, and the node's ledger and the server's then disagree permanently.
///
/// ⚠️ **The pause is artificial; the ordering is not.** The lease row is held by
/// a control transaction. Unrepaired, `verify_fencing` is a plain `SELECT` that
/// walks straight through it and the ack completes while the lease is being
/// rotated out from under it. Repaired, `verify_fencing_in_tx` takes that row
/// `FOR UPDATE` and waits, so the rotation is observed rather than lost.
#[tokio::test]
async fn a_fenced_acknowledgement_cannot_mark_another_sessions_delivery() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000000405".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;

    for i in 1..=3 {
        enqueue(&state, &node_id, &format!("cmd_fenced_ack_{i}")).await;
    }
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let handshake_req = reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node_id.clone(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    };
    channel
        .handshake(&handshake_req)
        .await
        .expect("session A handshakes");
    assert_eq!(
        acked_rows(&pool, &node_id).await,
        0,
        "nothing is acknowledged yet"
    );

    // Hold the lease row — the row a handshake rotates and, after the repair,
    // the row the ack must take before it writes.
    let mut hold = pool
        .acquire()
        .await
        .expect("a connection for the lease row");
    sqlx::query("BEGIN")
        .execute(&mut *hold)
        .await
        .expect("begin");
    sqlx::query("SELECT 1 FROM node_leases WHERE node_id = $1 FOR UPDATE")
        .bind(&node_id)
        .execute(&mut *hold)
        .await
        .expect("hold the lease row");

    let mut acking = {
        let channel = channel.clone();
        tokio::spawn(async move { channel.acknowledge(3).await })
    };

    // Unrepaired the ack does not touch this row at all and finishes here;
    // repaired it is waiting on it. Which of the two happened is the finding.
    // ⚠️ The handle is polled to completion by this timeout when it finishes,
    // so the result is KEPT here rather than awaited a second time below.
    let early = tokio::time::timeout(std::time::Duration::from_secs(3), &mut acking)
        .await
        .ok();
    println!(
        "  .4.2.4 ack with the lease row held: {}",
        if early.is_some() {
            "COMPLETED — it never asked about the lease it was writing under"
        } else {
            "waiting on the lease row"
        }
    );

    // The session is fenced WHILE that ack is in flight: a fresh token and a
    // bumped epoch, the same row `issue_lease` rewrites at every handshake.
    // Driven from the holder's own transaction because the real route would
    // queue behind the very row this control is holding.
    sqlx::query(
        "UPDATE node_leases \
         SET fencing_token = 'fnc_' || gen_random_uuid()::text, \
             lease_epoch = lease_epoch + 1, \
             lease_expires_at = now() + interval '60 seconds' \
         WHERE node_id = $1",
    )
    .bind(&node_id)
    .execute(&mut *hold)
    .await
    .expect("a newer handshake fences session A");
    sqlx::query("COMMIT")
        .execute(&mut *hold)
        .await
        .expect("release the lease row");
    drop(hold);

    let acked = match early {
        Some(joined) => joined.expect("the ack task"),
        None => acking.await.expect("the ack task"),
    };
    println!(
        "  .4.2.4 ack resumed after the fence: {}",
        match &acked {
            Ok(r) => format!("ALLOWED, {} rows marked", r.acknowledged),
            Err(e) => format!("refused ({e})"),
        }
    );

    // THE INVARIANT, asserted on the STORE: the rows belong to whoever holds
    // the lease now, and a session that lost it may not mark them terminal —
    // `acknowledged_at` is what the retention prune deletes on.
    assert_eq!(
        acked_rows(&pool, &node_id).await,
        0,
        "a fenced session's ack must mark NOTHING — an acknowledged row is a \
         row the prune may delete out from under the session still holding it"
    );
    assert!(
        acked.is_err(),
        "and the fenced session is told, rather than reporting work it did not \
         acknowledge"
    );

    // ⚠️ ARM 2 — THE LOCK ITSELF, because arm 1 above is a race whose timing a
    // future change could alter. Hold the lease row and require the ack to be
    // OBSERVED waiting on it. Unrepaired nothing ever blocks, so this arm fails
    // by timeout naming the statement that is missing
    // (`docs/knowledge/proving-a-race-is-closed.md`: assert the mechanism, not
    // only the outcome).
    let fresh = channel
        .handshake(&handshake_req)
        .await
        .expect("session B handshakes");
    assert!(!fresh.fencing_token.is_empty());
    let mut hold = pool
        .acquire()
        .await
        .expect("a connection for the lease row");
    sqlx::query("BEGIN")
        .execute(&mut *hold)
        .await
        .expect("begin");
    sqlx::query("SELECT 1 FROM node_leases WHERE node_id = $1 FOR UPDATE")
        .bind(&node_id)
        .execute(&mut *hold)
        .await
        .expect("hold the lease row");
    let acking = {
        let channel = channel.clone();
        tokio::spawn(async move { channel.acknowledge(3).await })
    };
    let waiting = blocked_on(&pool, "FOR UPDATE").await;
    println!("  .4.2.4 ack waits on the lease row a handshake rotates, pid {waiting}");
    sqlx::query("COMMIT")
        .execute(&mut *hold)
        .await
        .expect("release the lease row");
    drop(hold);
    let marked = acking
        .await
        .expect("the ack task")
        .expect("once the lease row is free the ack completes normally");
    assert_eq!(
        marked.acknowledged, 3,
        "and the LIVE session's ack still marks its rows — the repair orders \
         the ack, it does not refuse it"
    );

    server.crash();
}

/// `SIGNOFF-REPAIR.11.24.1.2` — §10.2's sixth state, driven through a REAL
/// held command rather than through the derivation's arguments.
///
/// 🔴 **THE DEFECT.** `PresenceState::Busy` was declared, rendered as the wire
/// string `"busy"`, and constructed nowhere, so a client branching on §10.2's
/// published vocabulary had one value that could never arrive. ⛔ Deleting the
/// variant was not available: §10.2 says *a role can be `available`, `busy`,
/// `draining`, `offline`, `suspended`, or `unknown`*, so removing it would
/// leave §10.2 conformance in order to make a vocabulary honest.
///
/// ⭐ **The in-flight input is the ladder's own rung**, not a new count:
/// `node_inbox_state.delivery_state = 'transport_received'` — the node holds
/// this command and has not finished it. `migrations/0079` puts that on
/// `node_presence` so one definition serves all five readers.
///
/// The arms, and what each would miss alone:
///
///   * **available with capacity declared** — the negative arm the acceptance
///     demands. Without it, a derivation that reported `busy` the moment a
///     concurrency existed would pass everything below;
///   * **busy on a real held command** — the state is reachable at all, which
///     is the whole finding;
///   * **available again once the work is consumed** — `busy` is a state the
///     node LEAVES, not a latch. A count that included finished rows would
///     hold the node at capacity forever and still pass the arm above.
#[tokio::test]
async fn a_node_holding_its_declared_capacity_reads_busy_and_leaves_it() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let tenant = "ten_00000000-0000-7000-8000-0000000000c2";
    let role_id = "rol_00000000-0000-7000-8000-0000000000c2".to_string();

    sqlx::query("INSERT INTO tenants (tenant_id, name) VALUES ($1, 'busy')")
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed tenant");
    sqlx::query(
        "INSERT INTO hosts (host_id, tenant_id, name) VALUES ('hst_busy_c2', $1, 'busy-host')",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("seed host");
    sqlx::query("INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ($1, 'hst_busy_c2', $2)")
        .bind(&role_id)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed node");
    sqlx::query("INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, 'busy-role')")
        .bind(&role_id)
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("seed role");
    sqlx::query("INSERT INTO agent_profiles (role_id, current_version) VALUES ($1, 1)")
        .bind(&role_id)
        .execute(&pool)
        .await
        .expect("seed profile pointer");
    // ONE declared slot, so a single held command is exactly at capacity.
    sqlx::query(
        "INSERT INTO profile_versions (version_id, role_id, version, content_hash, profile, written_by) \
         VALUES ('pver_busy_1', $1, 1, 'h', $2, 'agt_busy')",
    )
    .bind(&role_id)
    .bind(serde_json::json!({
        "display_label": "busy",
        "purpose": "probe",
        "conversation_modes": [],
        "capabilities": [],
        "interests": [],
        "languages": [],
        "structured_output_formats": [],
        "scopes": [],
        "confidentiality_classes": [],
        "availability": { "concurrency": 1, "operating_hours": null, "wake_policy": null },
        "resolver_tool_capabilities": [],
        "cost_latency_class": null,
        "resource_ceilings": null,
        "visibility": {},
        "grants_by_reference": [],
        "incarnation_id": null,
    }))
    .execute(&pool)
    .await
    .expect("seed the one-slot profile");
    // A live lease, so the states above `busy` do not claim the answer.
    sqlx::query(
        "INSERT INTO node_leases \
         (node_id, fencing_token, last_seen_at, lease_expires_at, issued_at, lease_epoch) \
         VALUES ($1, 'fnc_busy_c2', now(), now() + interval '10 minutes', now(), 1)",
    )
    .bind(&role_id)
    .execute(&pool)
    .await
    .expect("seed a live lease");

    let presence = |node: String| {
        let pool = pool.clone();
        async move {
            let row: (String, i64) = sqlx::query_as(
                "SELECT np.in_flight::text, np.in_flight FROM node_presence np WHERE np.node_id = $1",
            )
            .bind(&node)
            .fetch_one(&pool)
            .await
            .expect("the node has a presence row");
            row.1
        }
    };

    // ── ARM 1: capacity declared, nothing held. NOT busy.
    assert_eq!(presence(role_id.clone()).await, 0, "nothing is held yet");
    let state_now = |node: String| {
        let pool = pool.clone();
        async move {
            let (suspended, online, concurrency, in_flight): (bool, bool, Option<i64>, i64) =
                sqlx::query_as(
                    "SELECT np.suspended, np.online, \
                            (SELECT (v.profile->'availability'->>'concurrency')::bigint \
                             FROM profile_versions v JOIN agent_profiles p ON p.role_id = v.role_id \
                             WHERE v.role_id = np.node_id AND v.version = p.current_version), \
                            np.in_flight \
                     FROM node_presence np WHERE np.node_id = $1",
                )
                .bind(&node)
                .fetch_one(&pool)
                .await
                .expect("presence inputs");
            reasonbraid_server::presence_internal::presence_state(
                true,
                false,
                suspended,
                online,
                concurrency,
                in_flight,
                None,
            )
            .as_str()
            .to_string()
        }
    };
    assert_eq!(
        state_now(role_id.clone()).await,
        "available",
        "a declared capacity alone must not report `busy`"
    );

    // ── ARM 2: one real command, held by the node. AT capacity.
    let command_id = "cmd_busy_1".to_string();
    state
        .enqueue(
            &role_id,
            &command_id,
            tenant,
            "thr_00000000-0000-7000-8000-000000000000",
            &json!({ "operation": "contribute", "command_id": command_id }),
        )
        .await
        .expect("enqueue the command");
    // The node holds it: `transport_received` is the rung the count reads.
    sqlx::query(
        "UPDATE node_inbox SET offered_at = now(), acknowledged_at = now() WHERE command_id = $1",
    )
    .bind(&command_id)
    .execute(&pool)
    .await
    .expect("the node durably holds the command");
    assert_eq!(presence(role_id.clone()).await, 1, "one command is held");
    assert_eq!(
        state_now(role_id.clone()).await,
        "busy",
        "a node holding its declared capacity reads §10.2's `busy`"
    );

    // ── ARM 3: the work finishes. `busy` is a state the node LEAVES.
    // A node's operation id is its own (`op_…`), never the command id; the
    // result names its command in the payload (`SIGNOFF-REPAIR.4.4.9`).
    sqlx::query(
        "INSERT INTO node_events (event_id, node_id, operation_id, payload) \
         VALUES ('evt_busy_1', $1, 'op_busy_1', \
                 jsonb_build_object('kind', 'work_result', 'command_id', $2::text, 'content', 'synthetic completion'))",
    )
    .bind(&role_id)
    .bind(&command_id)
    .execute(&pool)
    .await
    .expect("the work result lands");
    seed_final_work_result(&pool, tenant, &role_id, &command_id).await;
    assert_eq!(
        presence(role_id.clone()).await,
        0,
        "a consumed row is not in flight — `consumed` outranks `transport_received`"
    );
    assert_eq!(
        state_now(role_id.clone()).await,
        "available",
        "`busy` is a state the node leaves, not a latch"
    );
}

/// A channel for one seeded node with a live lease: the authenticated
/// handshake, reporting nothing pending, so the events route admits it.
async fn leased_channel(
    server: &TestServer,
    node_id: &str,
    cert_der: &[u8],
    key_der: &[u8],
) -> reasonbraid_node::NodeChannel {
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.to_string(),
        cert_der.to_vec(),
        key_from_der(key_der),
    );
    channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: node_id.to_string(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .expect("handshake");
    channel
}

/// `SIGNOFF-REPAIR.4.3.1` — an event id is deduplicated PER NODE. Event ids are
/// node-chosen strings the server never namespaces, so with `event_id` as the
/// receipt table's whole key a node recording an id first made another node's
/// submission of it `accepted: false`, and the events handler then skipped that
/// node's fold. Node B holds `evt_shared`; node A's own `evt_shared` is a NEW
/// receipt, and only A's re-emission of it is the duplicate.
#[tokio::test]
async fn a_colliding_event_id_from_another_node_does_not_suppress_this_nodes_receipt() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let node_a = "nod_00000000-0000-7000-8000-000000004311".to_string();
    let node_b = "nod_00000000-0000-7000-8000-000000004312".to_string();
    let (cert_a, key_a) = seed_node(&pool, &node_a).await;
    let (cert_b, key_b) = seed_node(&pool, &node_b).await;
    let channel_a = leased_channel(&server, &node_a, &cert_a, &key_a).await;
    let channel_b = leased_channel(&server, &node_b, &cert_b, &key_b).await;
    let payload = json!({ "event_type": "ready" });

    // B records the id first.
    let b_first = channel_b
        .send_event("evt_shared", "op_b", &payload)
        .await
        .expect("B's event");
    assert!(b_first.accepted, "B's first emission is a new receipt");

    // A's own event under the SAME id is A's first, not B's second.
    let a_first = channel_a
        .send_event("evt_shared", "op_a", &payload)
        .await
        .expect("A's event");
    assert!(
        a_first.accepted,
        "another node's receipt for this id must not make A's own emission a duplicate"
    );

    // A's re-emission IS the duplicate: dedup still holds, per node.
    let a_again = channel_a
        .send_event("evt_shared", "op_a", &payload)
        .await
        .expect("A's re-emission");
    assert!(
        !a_again.accepted,
        "A's re-emission of its own id is a duplicate"
    );

    // One receipt per node for the id, each naming its own operation.
    let receipts: Vec<(String, String)> = sqlx::query_as(
        "SELECT node_id, operation_id FROM node_events WHERE event_id = 'evt_shared' \
         ORDER BY node_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        receipts,
        vec![
            (node_a.clone(), "op_a".to_string()),
            (node_b.clone(), "op_b".to_string())
        ]
    );
    server.crash();
}

/// `SIGNOFF-REPAIR.4.3.1` — the reconciliation lookup is bound to the node.
/// Without a node predicate the server answered the handshake's directives and
/// `known_events` from ANY node's receipts: a receipt node B held for an
/// operation id adjudicated node A's ambiguous attempt on that id `reconciled`,
/// and disclosed B's event id to A. Now a foreign receipt neither adjudicates
/// nor is disclosed, and A's own receipt for the same operation id does both.
#[tokio::test]
async fn a_foreign_receipt_neither_adjudicates_nor_is_disclosed() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_a = "nod_00000000-0000-7000-8000-000000004313".to_string();
    let node_b = "nod_00000000-0000-7000-8000-000000004314".to_string();
    let (cert_a, key_a) = seed_node(&pool, &node_a).await;
    seed_node(&pool, &node_b).await;
    // A result for the attempt id A will name — attempt ids are per node too, so
    // B's result under the same ids is still B's (`SIGNOFF-REPAIR.4.4.1` made the
    // adjudicating receipt the attempt's own result).
    let payload = json!({ "kind": "work_result", "command_id": "cmd_shared",
                          "attempt_id": "patt_foreign", "content": "an answer" });
    let first_receive = UtcTimestamp::parse_rfc3339("2026-01-15T12:00:00.123456789Z").unwrap();
    let later_receive = UtcTimestamp::parse_rfc3339("2026-01-15T12:00:00.123458789Z").unwrap();

    // B holds a receipt for an operation id A also uses (ids are per node).
    state
        .record_event(&node_b, "evt_foreign", "op_shared", &payload, first_receive)
        .await
        .unwrap();

    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_a.clone(),
        cert_a.clone(),
        key_from_der(&key_a),
    );
    let req = reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node_a.clone(),
        last_acked_cursor: 0,
        pending_operations: vec!["op_shared".to_string()],
        ambiguous_attempts: vec![reasonbraid_node::AmbiguousAttempt {
            attempt_id: "patt_foreign".to_string(),
            operation_id: "op_shared".to_string(),
        }],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    };
    let first = channel.handshake(&req).await.expect("handshake");
    assert!(
        first.known_events.is_empty(),
        "another node's receipt is not disclosed: {:?}",
        first.known_events
    );
    assert!(
        matches!(
            first.directives.as_slice(),
            [reasonbraid_node::Directive::NeedsAdjudication { attempt_id, .. }]
                if attempt_id == "patt_foreign"
        ),
        "another node's receipt does not adjudicate: {:?}",
        first.directives
    );

    // Record A's later receipt first so insertion order cannot satisfy the lookup.
    state
        .record_event(
            &node_a,
            "evt_own_later",
            "op_shared",
            &payload,
            later_receive,
        )
        .await
        .unwrap();
    state
        .record_event(&node_a, "evt_own", "op_shared", &payload, first_receive)
        .await
        .unwrap();
    assert!(
        !state
            .record_event(&node_a, "evt_own", "op_shared", &payload, later_receive)
            .await
            .unwrap(),
        "repeating the event does not replace its first receive time"
    );
    let second = channel.handshake(&req).await.expect("second handshake");
    assert_eq!(
        second.known_events,
        vec![reasonbraid_node::KnownEvent {
            operation_id: "op_shared".to_string(),
            event_id: "evt_own".to_string(),
        }]
    );
    assert!(
        matches!(
            second.directives.as_slice(),
            [reasonbraid_node::Directive::Adjudicated { attempt_id, terminal, evidence }]
                if attempt_id == "patt_foreign"
                    && terminal == "reconciled"
                    && evidence.contains("evt_own")
                    && !evidence.contains("evt_foreign")
        ),
        "A's own receipt adjudicates, naming A's event: {:?}",
        second.directives
    );

    let holders: Vec<(String, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT node_id, event_id, received_at FROM node_events \
         WHERE operation_id = 'op_shared' ORDER BY node_id, received_at",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let stored_first = DateTime::from_timestamp(first_receive.unix_seconds(), 123_456_000).unwrap();
    let stored_later = DateTime::from_timestamp(later_receive.unix_seconds(), 123_458_000).unwrap();
    assert_eq!(
        holders,
        vec![
            (node_a.clone(), "evt_own".to_string(), stored_first),
            (node_a.clone(), "evt_own_later".to_string(), stored_later),
            (node_b.clone(), "evt_foreign".to_string(), stored_first),
        ]
    );
    server.crash();
}

/// `SIGNOFF-REPAIR.4.3.3` — the `consumed` rung is bound to the node. Command
/// ids are unique per node (`UNIQUE (node_id, command_id)`), so two nodes in a
/// tenant can hold one id, and the rung used to join the work-result receipt on
/// the operation id alone: another node's result read THIS node's row as
/// consumed. Now only this node's own receipt does.
#[tokio::test]
async fn a_foreign_nodes_result_does_not_read_this_nodes_row_consumed() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base_url();
    let client = reqwest::Client::new();
    let (tenant, admin_id) = bootstrap_admin(&client, &base).await;
    let node_a = "nod_00000000-0000-7000-8000-000000004331".to_string();
    let node_b = "nod_00000000-0000-7000-8000-000000004332".to_string();
    seed_node_in_tenant(&pool, &tenant, &node_a).await;
    seed_node_in_tenant(&pool, &tenant, &node_b).await;

    // One command id on both nodes, both durably held (acknowledged).
    sqlx::query(
        "INSERT INTO node_inbox (node_id, cursor, command_id, tenant_id, thread_id, payload, \
                                 acknowledged_at) \
         VALUES ($1, 1, 'cmd_twin', $3, 'thr_00000000-0000-7000-8000-000000000001', '{}', now()), \
                ($2, 1, 'cmd_twin', $3, 'thr_00000000-0000-7000-8000-000000000001', '{}', now())",
    )
    .bind(&node_a)
    .bind(&node_b)
    .bind(&tenant)
    .execute(&pool)
    .await
    .expect("seed the twin rows");
    // Only node B's result came back.
    sqlx::query(
        "INSERT INTO node_events (event_id, node_id, operation_id, payload) \
         VALUES ('evt_twin_b', $1, 'op_twin_b', \
                 '{\"kind\":\"work_result\",\"command_id\":\"cmd_twin\",\"content\":\"synthetic completion\"}')",
    )
    .bind(&node_b)
    .execute(&pool)
    .await
    .expect("B's receipt");

    seed_final_work_result(&pool, &tenant, &node_b, "cmd_twin").await;

    let state_of = |node_id: String| {
        let client = client.clone();
        let base = base.clone();
        let tenant = tenant.clone();
        let admin_id = admin_id.clone();
        async move {
            let body: Value = client
                .get(format!(
                    "{base}/v1/nodes/inbox?tenant_id={tenant}&node_id={node_id}"
                ))
                .header(PRINCIPAL_HEADER, &admin_id)
                .send()
                .await
                .expect("inspection request")
                .json()
                .await
                .expect("inspection json");
            let rows = body["rows"].as_array().expect("the rows").clone();
            assert_eq!(rows.len(), 1, "{body}");
            rows[0]["delivery_state"].as_str().unwrap().to_string()
        }
    };
    assert_eq!(
        state_of(node_a.clone()).await,
        "transport_received",
        "another node's result does not consume this node's row"
    );
    assert_eq!(
        state_of(node_b.clone()).await,
        "consumed",
        "the node whose result came back reads consumed"
    );
    server.crash();
}

/// `SIGNOFF-REPAIR.4.3.4` — enqueue is serialized per node. DOC-0152 found two
/// concurrent `COALESCE(MAX(cursor), 0) + 1` allocations computing one cursor,
/// the loser's dispatch rolling back on the `(node_id, cursor)` key. Since
/// `SIGNOFF-REPAIR.4.3.2` every writer allocates through the node's durable
/// mark row (`node_inbox_cursors`), and that upsert takes the row's lock: a
/// second concurrent allocation WAITS on the first and reads the bumped value.
///
/// Observed, not argued: a transaction holds the node's mark row the way an
/// allocation in flight does; an enqueue spawned meanwhile is reported BLOCKED
/// by PostgreSQL on a statement naming that row, and has written nothing;
/// released, it lands with the next cursor. Then eight enqueues at once all
/// land, with eight distinct consecutive cursors.
///
/// ⚠️ Written GREEN against the `.4.3.2` allocator, so what makes it a control
/// is the mutant: with the pre-0456 allocation (`MAX + 1`, no mark row) the
/// spawned enqueue never blocks — this control refuses that.
#[tokio::test(flavor = "multi_thread")]
async fn concurrent_enqueues_to_one_node_serialize_on_its_mark() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = Arc::new(NodeChannelState::new(pool.clone(), ca));
    let node_id = "nod_00000000-0000-7000-8000-000000004341".to_string();
    seed_node(&pool, &node_id).await;
    assert_eq!(enqueue(&state, &node_id, "cmd_serial_1").await, 1);

    // Hold the node's mark row, as an allocation in flight holds it. The row is
    // seeded idempotently first, so this control is about whether an enqueue
    // WAITS on the row and never about which writer created it: against the
    // pre-0456 allocation the row would otherwise not exist, and the control
    // would refuse at its own precondition instead of at the property.
    let mut holder = pool.begin().await.expect("the holder's transaction");
    sqlx::query(
        "INSERT INTO node_inbox_cursors (node_id, high_water) VALUES ($1, 1) \
         ON CONFLICT (node_id) DO NOTHING",
    )
    .bind(&node_id)
    .execute(&mut *holder)
    .await
    .expect("the mark row exists");
    let held: i64 = sqlx::query_scalar(
        "SELECT high_water FROM node_inbox_cursors WHERE node_id = $1 FOR UPDATE",
    )
    .bind(&node_id)
    .fetch_one(&mut *holder)
    .await
    .expect("the mark row is held");
    assert_eq!(held, 1, "sanity: the mark is the first cursor");

    let racer = {
        let state = state.clone();
        let node_id = node_id.clone();
        tokio::spawn(async move { enqueue(&state, &node_id, "cmd_serial_2").await })
    };
    let pid = blocked_on(&pool, "node_inbox_cursors").await;
    assert!(
        !racer.is_finished(),
        "the second enqueue waits on the node's mark row (pid {pid})"
    );
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM node_inbox WHERE node_id = $1")
        .bind(&node_id)
        .fetch_one(&pool)
        .await
        .expect("count the rows");
    assert_eq!(rows, 1, "it wrote nothing while it waited");

    holder.commit().await.expect("the holder releases the row");
    let second = tokio::time::timeout(std::time::Duration::from_secs(5), racer)
        .await
        .expect("the second enqueue completes once the row is released")
        .expect("the racer joins");
    assert_eq!(second, 2, "released, it takes the next cursor");

    // Eight at once: every one lands, with distinct consecutive cursors.
    let mut burst = tokio::task::JoinSet::new();
    for i in 0..8 {
        let state = state.clone();
        let node_id = node_id.clone();
        burst.spawn(async move { enqueue(&state, &node_id, &format!("cmd_burst_{i}")).await });
    }
    let mut cursors = Vec::with_capacity(8);
    while let Some(landed) = burst.join_next().await {
        cursors.push(landed.expect("a burst enqueue joins"));
    }
    cursors.sort_unstable();
    assert_eq!(
        cursors,
        (3..=10).collect::<Vec<i64>>(),
        "eight distinct consecutive cursors"
    );
}

/// `SIGNOFF-REPAIR.4.4.1` — the receipt that adjudicates an ambiguous attempt
/// is THIS attempt's own result. The handshake used to answer `adjudicated`
/// for any event the server held under the attempt's operation: the node's
/// own `work_dead_lettered` report — emitted after it refused an unauthorized
/// retry of that very attempt — or a later attempt's result, so the ambiguity
/// closed with no evidence for it at all. Three receipts under one operation:
/// a dead letter and another attempt's result leave the attempt open; the
/// attempt's own result adjudicates it, and the evidence names both.
#[tokio::test]
async fn a_receipt_that_is_not_this_attempts_result_does_not_adjudicate_it() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let ca = Arc::new(ensure_server_ca(&pool).await.expect("server CA"));
    let state = NodeChannelState::new(pool.clone(), ca);
    let server = TestServer::start(&pool).await;
    let node_id = "nod_00000000-0000-7000-8000-000000004351".to_string();
    let (cert_der, key_der) = seed_node(&pool, &node_id).await;
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node_id.clone(),
        cert_der.clone(),
        key_from_der(&key_der),
    );
    let req = reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node_id.clone(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![reasonbraid_node::AmbiguousAttempt {
            attempt_id: "patt_amb".to_string(),
            operation_id: "op_amb".to_string(),
        }],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    };
    let still_open = |directives: &[reasonbraid_node::Directive]| {
        matches!(
            directives,
            [reasonbraid_node::Directive::NeedsAdjudication { attempt_id, .. }]
                if attempt_id == "patt_amb"
        )
    };

    // (1) The node's own dead letter under the operation is not evidence.
    state
        .record_event(
            &node_id,
            "evt_dead_letter",
            "op_amb",
            &json!({ "kind": "work_dead_lettered", "command_id": "cmd_amb",
                     "reason": "retry_requires_authorization" }),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let answer = channel.handshake(&req).await.expect("handshake");
    assert!(
        still_open(&answer.directives),
        "a dead letter is not evidence for the attempt: {:?}",
        answer.directives
    );

    // (2) Another attempt's result under the same operation is not evidence.
    state
        .record_event(
            &node_id,
            "evt_later_attempt",
            "op_amb",
            &json!({ "kind": "work_result", "command_id": "cmd_amb",
                     "attempt_id": "patt_later", "content": "a later attempt's answer" }),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let answer = channel.handshake(&req).await.expect("handshake");
    assert!(
        still_open(&answer.directives),
        "another attempt's result is not evidence for this one: {:?}",
        answer.directives
    );

    // (3) THIS attempt's own result adjudicates it, and the evidence names both.
    state
        .record_event(
            &node_id,
            "evt_own_result",
            "op_amb",
            &json!({ "kind": "work_result", "command_id": "cmd_amb",
                     "attempt_id": "patt_amb", "content": "this attempt's answer" }),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let answer = channel.handshake(&req).await.expect("handshake");
    assert!(
        matches!(
            answer.directives.as_slice(),
            [reasonbraid_node::Directive::Adjudicated { attempt_id, terminal, evidence }]
                if attempt_id == "patt_amb"
                    && terminal == "reconciled"
                    && evidence.contains("evt_own_result")
                    && evidence.contains("patt_amb")
        ),
        "the attempt's own result adjudicates it: {:?}",
        answer.directives
    );
    server.crash();
}

// PEER-COLLAB.4.3.2.2.2.3.6.2.2: delivery is the conservative exposure
// boundary. These controls seed channel identities through this suite's normal
// fixture and use the public replay/reservation functions. SQL changes below
// are deliberate adversarial or expiry fixtures, never production repair paths.
struct BudgetOfferFixture {
    state: NodeChannelState,
    node: String,
    reservation: reasonbraid_server::Reservation,
}

async fn budget_offer_fixture(pool: &PgPool, label: &str) -> BudgetOfferFixture {
    let node = format!("nod_offer_{label}");
    seed_node(pool, &node).await;
    let state = NodeChannelState::new(
        pool.clone(),
        Arc::new(ensure_server_ca(pool).await.unwrap()),
    );
    let tenant = "ten_00000000-0000-7000-8000-000000000000";
    let thread = format!("thr_offer_{label}");
    let ceiling = format!("ceil_offer_{label}");
    let dimensions = reasonbraid_core::BudgetDimensions {
        calls: Some(1),
        input_tokens: Some(100),
        output_tokens: Some(100),
        wall_clock_seconds: Some(60),
    };
    reasonbraid_server::create_ceiling(pool, &ceiling, tenant, &thread, &dimensions)
        .await
        .unwrap();
    let reservation = reasonbraid_server::create_reservation(
        pool,
        &ceiling,
        tenant,
        &thread,
        &dimensions,
        time::Duration::minutes(5),
        UtcTimestamp::now(),
    )
    .await
    .unwrap();
    state
        .enqueue(
            &node,
            &format!("cmd_offer_{label}"),
            tenant,
            &thread,
            &json!({"kind": "contribute", "agent_role": node,
                "reservation": reservation.reference}),
        )
        .await
        .unwrap();
    BudgetOfferFixture {
        state,
        node,
        reservation,
    }
}

async fn offer_mark(pool: &PgPool, reservation: &str) -> Option<chrono::DateTime<Utc>> {
    sqlx::query_scalar(
        "SELECT potentially_consumed_at FROM budget_reservations WHERE reservation_id = $1",
    )
    .bind(reservation)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn an_offer_retains_unreceipted_usage_and_replay_preserves_both_first_stamps() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "retained").await;
    assert!(offer_mark(&pool, &f.reservation.reference.reservation_id)
        .await
        .is_none());
    let first = f.state.replay(&f.node, 0).await.unwrap();
    assert_eq!(first.len(), 1);
    let stamp = offer_mark(&pool, &f.reservation.reference.reservation_id)
        .await
        .unwrap();
    let offered: chrono::DateTime<Utc> =
        sqlx::query_scalar("SELECT offered_at FROM node_inbox WHERE node_id = $1")
            .bind(&f.node)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        stamp, offered,
        "the offer and exposure commit at one database instant"
    );
    assert_eq!(f.state.replay(&f.node, 0).await.unwrap(), first);
    assert_eq!(
        offer_mark(&pool, &f.reservation.reference.reservation_id).await,
        Some(stamp)
    );
    let after: chrono::DateTime<Utc> =
        sqlx::query_scalar("SELECT offered_at FROM node_inbox WHERE node_id = $1")
            .bind(&f.node)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after, offered);
    let unknown: Option<chrono::DateTime<Utc>> = sqlx::query_scalar(
        "SELECT outcome_unknown_at FROM budget_reservations WHERE reservation_id = $1",
    )
    .bind(&f.reservation.reference.reservation_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        unknown.is_none(),
        "an offer is not an unknown provider outcome"
    );
    let admission = reasonbraid_server::create_reservation(
        &pool,
        &f.reservation.ceiling_id,
        &f.reservation.tenant_id,
        &f.reservation.thread_id,
        &f.reservation.reference.dimensions,
        time::Duration::minutes(1),
        f.reservation
            .expires_at
            .checked_add_duration(std::time::Duration::from_secs(1))
            .unwrap(),
    )
    .await;
    assert!(matches!(
        admission,
        Err(reasonbraid_core::BudgetError::Unavailable { .. })
    ));
}

#[tokio::test]
async fn a_never_offered_expired_hold_is_withheld_and_frees_its_allowance() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "unoffered").await;
    sqlx::query("UPDATE budget_reservations SET expires_at = clock_timestamp() - interval '1 second' WHERE reservation_id = $1")
        .bind(&f.reservation.reference.reservation_id).execute(&pool).await.unwrap();
    assert!(f.state.replay(&f.node, 0).await.unwrap().is_empty());
    assert!(offer_mark(&pool, &f.reservation.reference.reservation_id)
        .await
        .is_none());
    let offered: Option<chrono::DateTime<Utc>> =
        sqlx::query_scalar("SELECT offered_at FROM node_inbox WHERE node_id = $1")
            .bind(&f.node)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(offered.is_none());
    reasonbraid_server::create_reservation(
        &pool,
        &f.reservation.ceiling_id,
        &f.reservation.tenant_id,
        &f.reservation.thread_id,
        &f.reservation.reference.dimensions,
        time::Duration::minutes(1),
        UtcTimestamp::now(),
    )
    .await
    .expect("expiry still frees a never-offered reservation");
}

#[tokio::test]
async fn closed_and_misbound_holds_are_withheld_while_generic_and_denied_work_are_delivered() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "binding").await;
    for (status, tenant, thread) in [
        (
            "released",
            f.reservation.tenant_id.as_str(),
            f.reservation.thread_id.as_str(),
        ),
        (
            "settled",
            f.reservation.tenant_id.as_str(),
            f.reservation.thread_id.as_str(),
        ),
        (
            "active",
            "ten_00000000-0000-7000-8000-000000000999",
            f.reservation.thread_id.as_str(),
        ),
        ("active", f.reservation.tenant_id.as_str(), "thr_foreign"),
    ] {
        sqlx::query("UPDATE budget_reservations SET status = $2, tenant_id = $3, thread_id = $4 WHERE reservation_id = $1")
            .bind(&f.reservation.reference.reservation_id).bind(status).bind(tenant).bind(thread)
            .execute(&pool).await.unwrap();
        assert!(
            f.state.replay(&f.node, 0).await.unwrap().is_empty(),
            "{status}/{tenant}/{thread}"
        );
        assert!(offer_mark(&pool, &f.reservation.reference.reservation_id)
            .await
            .is_none());
    }
    for (id, payload) in [
        ("cmd_generic", json!({"operation": "keep-alive"})),
        (
            "cmd_denied",
            json!({"kind": "revise", "reservation": null,
                               "reservation_reason": "budget_unavailable"}),
        ),
    ] {
        f.state
            .enqueue(
                &f.node,
                id,
                &f.reservation.tenant_id,
                &f.reservation.thread_id,
                &payload,
            )
            .await
            .unwrap();
    }
    let rows = f.state.replay(&f.node, 0).await.unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r.command_id.as_str())
            .collect::<Vec<_>>(),
        ["cmd_generic", "cmd_denied"]
    );
    assert!(offer_mark(&pool, &f.reservation.reference.reservation_id)
        .await
        .is_none());
}

// Observe a real database lock wait. A finished job or a timeout is failure,
// rather than inferring serialization from a delay.
async fn wait_for_offer_lock<T>(
    pool: &PgPool,
    holder: i32,
    query: &str,
    job: &tokio::task::JoinHandle<T>,
) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(4), async {
        loop {
            assert!(
                !job.is_finished(),
                "job finished before its lock wait was observed"
            );
            let pid: Option<i32> = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE datname = current_database() \
                 AND wait_event_type = 'Lock' AND query LIKE $1 \
                 AND $2 = ANY(pg_blocking_pids(pid)) ORDER BY pid LIMIT 1",
            )
            .bind(format!("%{query}%"))
            .bind(holder)
            .fetch_optional(pool)
            .await
            .unwrap();
            if let Some(pid) = pid {
                return pid;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("observe the actual lock wait")
}

#[tokio::test]
async fn an_offer_orders_expiry_time_after_its_ceiling_lock_wait() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "wait_expiry").await;
    let mut holder = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT ceiling_id FROM budget_ceilings WHERE ceiling_id = $1 FOR UPDATE")
        .bind(&f.reservation.ceiling_id)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let state = f.state.clone();
    let node = f.node.clone();
    let offer = tokio::spawn(async move { state.replay(&node, 0).await });
    wait_for_offer_lock(&pool, pid, "SELECT c.ceiling_id", &offer).await;
    let deadline: chrono::DateTime<Utc> = sqlx::query_scalar(
        "UPDATE budget_reservations SET expires_at = clock_timestamp() + interval '100 milliseconds' \
         WHERE reservation_id = $1 RETURNING expires_at",
    ).bind(&f.reservation.reference.reservation_id).fetch_one(&mut *holder).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let elapsed: bool = sqlx::query_scalar("SELECT clock_timestamp() > $1")
                .bind(deadline)
                .fetch_one(&mut *holder)
                .await
                .unwrap();
            if elapsed {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    holder.commit().await.unwrap();
    assert!(
        offer.await.unwrap().unwrap().is_empty(),
        "BEGIN time would return the now-expired hold"
    );
    assert!(offer_mark(&pool, &f.reservation.reference.reservation_id)
        .await
        .is_none());
}

#[tokio::test]
async fn an_offer_commits_protection_before_a_waiting_admission_can_borrow() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "wait_admission").await;
    let mut holder = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT ceiling_id FROM budget_ceilings WHERE ceiling_id = $1 FOR UPDATE")
        .bind(&f.reservation.ceiling_id)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let state = f.state.clone();
    let node = f.node.clone();
    let offer = tokio::spawn(async move { state.replay(&node, 0).await });
    let offer_pid = wait_for_offer_lock(&pool, pid, "SELECT c.ceiling_id", &offer).await;
    let admission_pool = pool.clone();
    let reservation = f.reservation.clone();
    let admission = tokio::spawn(async move {
        reasonbraid_server::create_reservation(
            &admission_pool,
            &reservation.ceiling_id,
            &reservation.tenant_id,
            &reservation.thread_id,
            &reservation.reference.dimensions,
            time::Duration::minutes(1),
            reservation
                .expires_at
                .checked_add_duration(std::time::Duration::from_secs(1))
                .unwrap(),
        )
        .await
    });
    wait_for_offer_lock(
        &pool,
        offer_pid,
        "SELECT ceiling_id, tenant_id, dimensions",
        &admission,
    )
    .await;
    holder.commit().await.unwrap();
    assert_eq!(offer.await.unwrap().unwrap().len(), 1);
    assert!(matches!(
        admission.await.unwrap(),
        Err(reasonbraid_core::BudgetError::Unavailable { .. })
    ));
    assert!(offer_mark(&pool, &f.reservation.reference.reservation_id)
        .await
        .is_some());
}

#[tokio::test]
async fn delivery_guard_batches_preserve_cursor_prefixes_and_pass_empty_evaluated_prefixes() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "guard_prefix").await;
    for n in 1..=8 {
        let tenant = format!("ten_00000000-0000-7000-8000-0000000000{n:02}");
        f.state
            .enqueue(
                &f.node,
                &format!("cmd_other_{n}"),
                &tenant,
                &f.reservation.thread_id,
                &json!({"operation": "held"}),
            )
            .await
            .unwrap();
        sqlx::query("UPDATE node_inbox SET quarantined_at = clock_timestamp(), quarantine_reason = 'fixture' WHERE node_id = $1 AND command_id = $2")
            .bind(&f.node).bind(format!("cmd_other_{n}"))
            .execute(&pool).await.unwrap();
    }
    f.state
        .enqueue(
            &f.node,
            "cmd_after_guard_cap",
            &f.reservation.tenant_id,
            &f.reservation.thread_id,
            &json!({"operation": "generic"}),
        )
        .await
        .unwrap();
    let first = f.state.replay(&f.node, 0).await.unwrap();
    assert_eq!(
        first.len(),
        1,
        "the later generic row lies beyond an undeclared tenant"
    );
    assert_eq!(first[0].payload["kind"], "contribute");
    let next = f.state.replay(&f.node, first[0].cursor).await.unwrap();
    assert_eq!(
        next.len(),
        1,
        "fully evaluated quarantined prefixes do not strand later work"
    );
    assert_eq!(next[0].command_id, "cmd_after_guard_cap");
}

#[tokio::test]
async fn imported_execution_guards_actual_federation_routes_and_rechecks_expiry_after_wait() {
    let _g = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let f = budget_offer_fixture(&pool, "foreign_execution").await;
    let importing = "ten_00000000-0000-7000-8000-000000000601";
    let origin = "ten_00000000-0000-7000-8000-000000000602";
    for tenant in [importing, origin] {
        sqlx::query("INSERT INTO tenants (tenant_id) VALUES ($1)")
            .bind(tenant)
            .execute(&pool)
            .await
            .unwrap();
    }
    let role = "rol_imported_offer";
    sqlx::query(
        "INSERT INTO agent_roles (role_id, tenant_id, name) VALUES ($1, $2, 'imported-offer')",
    )
    .bind(role)
    .bind(importing)
    .execute(&pool)
    .await
    .unwrap();
    // Deliberately store an origin namespace distinct from the node owner.
    // Replay must guard the actual route the resolver reads, rather than infer
    // that origin and node owner are interchangeable. This is a binding fixture,
    // not qualification of the signed public card-import workflow.
    sqlx::query("INSERT INTO card_imports (role_id, tenant_id, origin_tenant_id, origin_role_id, card_digest, record_id, imported_at, executes_on) VALUES ($1, $2, $3, 'rol_origin', 'fixture', 'authz_fixture', clock_timestamp(), $4)")
        .bind(role).bind(importing).bind(origin).bind(&f.node)
        .execute(&pool).await.unwrap();
    for (label, local, remote) in [
        ("forward", importing, origin),
        ("reverse", origin, importing),
    ] {
        sqlx::query("INSERT INTO federation_agreements (agreement_id, tenant_id, remote_tenant_id, recruitment, status, terms_digest) VALUES ($1, $2, $3, true, 'accepted', 'fixture')")
            .bind(format!("fa_offer_{label}")).bind(local).bind(remote)
            .execute(&pool).await.unwrap();
    }
    f.state
        .enqueue(
            &f.node,
            "cmd_imported_denied",
            importing,
            "thr_imported",
            &json!({"kind": "contribute", "agent_role": role, "reservation": null}),
        )
        .await
        .unwrap();
    let before = f.state.replay(&f.node, 0).await.unwrap();
    assert_eq!(
        before.len(),
        2,
        "both live directions resolve the imported role to this node"
    );
    let mut holder = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT tenant_id FROM tenant_authority_guards WHERE tenant_id = $1 FOR SHARE")
        .bind(origin)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let state = f.state.clone();
    let node = f.node.clone();
    let offer = tokio::spawn(async move { state.replay(&node, 0).await });
    wait_for_offer_lock(&pool, pid, "tenant_authority_guards", &offer).await;
    let deadline: chrono::DateTime<Utc> = sqlx::query_scalar(
        "UPDATE federation_agreements SET expires_at = clock_timestamp() + interval '100 milliseconds' \
         WHERE agreement_id = 'fa_offer_forward' RETURNING expires_at",
    ).fetch_one(&mut *holder).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            let elapsed: bool = sqlx::query_scalar("SELECT clock_timestamp() > $1")
                .bind(deadline)
                .fetch_one(&mut *holder)
                .await
                .unwrap();
            if elapsed {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    holder.commit().await.unwrap();
    let after = offer.await.unwrap().unwrap();
    assert_eq!(
        after.len(),
        1,
        "a transaction-start view would reoffer expired foreign work"
    );
    assert_eq!(after[0].payload["kind"], "contribute");
    assert_ne!(after[0].command_id, "cmd_imported_denied");
}
