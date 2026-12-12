//! WP6 node-wiring integration tests (`PHASE-0.6.2`): the two-host demo's contract
//! over a live PostgreSQL — an accepted invite dispatches a work item (with a
//! reservation against the thread ceiling) into the invited role's inbox; a
//! node-emitted `work_result` folds into the thread through the SAME
//! claim → authorize → validate → apply flow a CLI command rides; duplicate
//! transport produces one domain effect; a challenge dispatches revise work; a
//! budget denial enqueues the work item WITHOUT a reservation (the node's budget
//! gate refuses the dispatch); and a result arriving after close is stored as the
//! work command's idempotent rejection.
//!
//! All channel traffic uses the PUBLIC surface (`handshake` reads the inbox —
//! inspection never needs database surgery). Direct SQL inspects facts or sets
//! explicitly described adversarial/expiry fixtures.
//!
//! Run with `scripts/run_pg_tests.sh` locally or the `pg-tests` CI job. Without
//! `DATABASE_URL` these skip, so `make check` stays green offline.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_core::{CommandEnvelope, RequestId, PROTOCOL_VERSION};
use reasonbraid_server::{
    api_router, ca::ensure_server_ca, node_router, CHANNEL_VERSION, PREVIOUS_CHANNEL_VERSION,
    PRINCIPAL_HEADER,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

/// The wiring tests own the thread/channel/authority/budget tables: tests never
/// run concurrently against the same PG database.
static WIRING_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    WIRING_LOCK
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
    // Purge in FK order: this suite exclusively owns these tables for its duration.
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

/// The running server half: control API and node channel on one listener.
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

async fn enroll(client: &reqwest::Client, base: &str, body: Value) -> (u16, Value) {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&body)
        .send()
        .await
        .expect("enroll request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("enroll json"))
}

async fn command(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    env: &CommandEnvelope,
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

async fn get(client: &reqwest::Client, base: &str, path: &str, principal: &str) -> (u16, Value) {
    let response = client
        .get(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .send()
        .await
        .expect("get request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("get json"))
}

/// The admin revocation verb (`.1.3.2`; the `.1.5.2` test uses it to bump the
/// tenant epoch).
async fn admin_revoke(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    tenant: &str,
) -> (u16, Value) {
    let response = client
        .post(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .json(&json!({ "tenant_id": tenant, "reason": "test revocation" }))
        .send()
        .await
        .expect("revoke request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("revoke json"))
}

/// Enroll a node through the PUBLIC surface (`.1.2.1`): this fixture's human
/// administrator issues a one-time token and the node consumes it with its dev
/// secret. ⚠️ A human is what THIS fixture uses, not what the route requires —
/// issuance gates on the `TenantAdmin` grant, which an agent role may also hold
/// (`SIGNOFF-REPAIR.4.1.4`). The
/// dev wiring collapses node==role: the node id IS the role wire id.
async fn enroll_node(
    client: &reqwest::Client,
    base: &str,
    human: &str,
    tenant: &str,
    node_id: &str,
) -> (String, String) {
    let response = client
        .post(format!("{base}/v1/nodes/enroll-tokens"))
        .header(PRINCIPAL_HEADER, human)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "host_claim": "seed-host",
        }))
        .send()
        .await
        .expect("issue-token request");
    assert_eq!(response.status().as_u16(), 200, "the token issues");
    let issued: Value = response.json().await.expect("issue-token json");

    let response = client
        .post(format!("{base}/v1/nodes/enroll"))
        .json(&json!({
            "token_id": issued["token_id"],
            "node_id": node_id,
            "host_claim": "seed-host",
            "nonce": issued["nonce"],
            "channel_version": reasonbraid_server::CHANNEL_VERSION,
        }))
        .send()
        .await
        .expect("enroll request");
    assert_eq!(response.status().as_u16(), 200, "the node enrolls");
    let body: Value = response.json().await.expect("enroll json");
    (
        body["cert_der"].as_str().unwrap().to_string(),
        body["key_der"].as_str().unwrap().to_string(),
    )
}

/// The authenticated public channel path (`.1.2.2`): the node reports holding
/// nothing, proves its key over the reported fields, and receives its inbox
/// replay + a fresh lease. Returns the response, the fencing token, and the
/// lease epoch.
async fn handshake(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    cert_hex: &str,
    key_hex: &str,
) -> (Value, String, i64) {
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
    let body: Value = response.json().await.expect("handshake json");
    let token = body["fencing_token"]
        .as_str()
        .expect("the handshake returns a fencing token")
        .to_string();
    let epoch = body["lease_epoch"]
        .as_i64()
        .expect("the handshake returns the lease epoch");
    (body, token, epoch)
}

#[allow(clippy::too_many_arguments)]
async fn submit_event(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    fencing_token: &str,
    lease_epoch: i64,
    event_id: &str,
    operation_id: &str,
    payload: &Value,
) -> (u16, Value) {
    submit_event_at_version(
        client,
        base,
        node_id,
        fencing_token,
        lease_epoch,
        event_id,
        operation_id,
        payload,
        CHANNEL_VERSION,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn submit_event_at_version(
    client: &reqwest::Client,
    base: &str,
    node_id: &str,
    fencing_token: &str,
    lease_epoch: i64,
    event_id: &str,
    operation_id: &str,
    payload: &Value,
    channel_version: u32,
) -> (u16, Value) {
    let response = client
        .post(format!("{base}/v1/nodes/events"))
        .json(&json!({
            "channel_version": channel_version,
            "node_id": node_id,
            "event_id": event_id,
            "operation_id": operation_id,
            "payload": payload,
            "fencing_token": fencing_token,
            "lease_epoch": lease_epoch,
        }))
        .send()
        .await
        .expect("event request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("event json"))
}

/// The explicit accept (`.1.3.1`): the invited ROLE accepts through the control
/// API — the transaction that dispatches the work item (an accepted invitation
/// exists iff its work does).
async fn accept_invitation(
    client: &reqwest::Client,
    base: &str,
    role: &str,
    thread: &str,
    tenant: &str,
    key: &str,
) {
    let (status, accepted) = command(
        client,
        base,
        &format!("/v1/threads/{thread}/commands"),
        role,
        &envelope(
            "thread.accept_invitation",
            key,
            json!({ "tenant_id": tenant }),
        ),
    )
    .await;
    assert_eq!(status, 200, "the invited role accepts: {accepted}");
    assert_eq!(accepted["event_type"], json!("thread.invitation_accepted"));
}

/// The events of one thread, in order (the API inspection surface).
async fn thread_events(
    client: &reqwest::Client,
    base: &str,
    thread_id: &str,
    tenant: &str,
    principal: &str,
) -> Vec<Value> {
    let (status, body) = get(
        client,
        base,
        &format!("/v1/threads/{thread_id}/events?tenant_id={tenant}"),
        principal,
    )
    .await;
    assert_eq!(status, 200, "events view succeeds");
    body["events"].as_array().expect("events array").clone()
}

/// A full bootstrap: human (tenant owner) + one role, and a created thread.
/// Returns (tenant, human, role, thread).
async fn bootstrap(
    client: &reqwest::Client,
    base: &str,
) -> (String, String, String, String, String, String) {
    let (status, human) = enroll(
        client,
        base,
        json!({ "kind": "human", "name": "organizer" }),
    )
    .await;
    assert_eq!(status, 200, "human enrolls");
    let tenant = human["tenant_id"].as_str().unwrap().to_string();
    let human_id = human["principal_id"].as_str().unwrap().to_string();

    let (status, role) = enroll(
        client,
        base,
        json!({ "kind": "role", "name": "agent-a", "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "role enrolls");
    let role_id = role["principal_id"].as_str().unwrap().to_string();

    // The dev wiring's node IS the role: enroll it (`.1.2.1`) so the `.1.2.2`
    // authenticated handshake has a key to verify.
    let (cert_hex, key_hex) = enroll_node(client, base, &human_id, &tenant, &role_id).await;

    let (status, created) = command(
        client,
        base,
        "/v1/threads",
        &human_id,
        &envelope(
            "thread.create",
            "key-create",
            json!({
                "tenant_id": tenant,
                "subject": "two-host demo",
                "objective": "prove delivery survives crashes",
            }),
        ),
    )
    .await;
    assert_eq!(status, 200, "thread creates: {created:?}");
    let thread = created["thread_id"].as_str().unwrap().to_string();
    (tenant, human_id, role_id, thread, cert_hex, key_hex)
}

/// A `work_result` payload as the node emits it (`.6.2` contract).
fn work_result(command_id: &str, content: &str, attempt_id: &str) -> Value {
    json!({
        "kind": "work_result",
        "command_id": command_id,
        "attempt_id": attempt_id,
        "content": content,
        "usage": { "input_tokens": 41, "output_tokens": 17 },
    })
}

/// THE `.6.2` contract: an accepted invite dispatches work into the invited
/// role's inbox in the SAME transaction as the invite event, and the work item
/// carries a reservation against the thread ceiling.
#[tokio::test]
async fn invite_dispatches_work_with_a_reservation() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");

    // THE `.1.3.1` contract: the invite recorded a PENDING invitation and
    // enqueued NOTHING — the work item exists only after the explicit accept.
    let (pre_handshake, _token, _ep1) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    assert_eq!(
        pre_handshake["replay"].as_array().unwrap().len(),
        0,
        "a pending invitation enqueues no work"
    );
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-invite",
    )
    .await;

    // The node reads its inbox through the PUBLIC channel surface.
    let (handshake, _token, _ep6) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let replay = handshake["replay"].as_array().expect("replay array");
    assert_eq!(
        replay.len(),
        1,
        "the invitation produced exactly one work item"
    );
    let work = &replay[0];
    assert_eq!(work["tenant_id"].as_str().unwrap(), tenant);
    assert_eq!(work["thread_id"].as_str().unwrap(), thread);
    assert!(
        work["command_id"]
            .as_str()
            .unwrap()
            .starts_with("work_evt_"),
        "the work command id correlates with its trigger event"
    );
    let payload = &work["payload"];
    assert_eq!(payload["kind"].as_str().unwrap(), "contribute");
    assert_eq!(payload["agent_role"].as_str().unwrap(), role);
    assert!(
        payload["reservation"]["reservation_id"].as_str().is_some(),
        "the work item carries a reservation"
    );
    assert!(
        payload["reservation"]["dimensions"]["calls"]
            .as_u64()
            .unwrap()
            >= 1,
        "the reservation covers a dispatch"
    );

    // ⭐ `SIGNOFF-REPAIR.11.24.1.1.2.2` — THE PROOF AND THE LEDGER READ ONE
    // CLOCK. The held-amount query stops counting an active reservation the
    // instant `budget_reservations.expires_at` passes, so the reference the node
    // verifies under §14.3 step 4 must carry that same instant; carrying only
    // `issued_at` left the node unable to date a proof the ceiling had already
    // re-lent. The equality is asserted against the ROW rather than recomputed
    // from a duration, because a second derivation of one value is how the two
    // halves drift apart.
    let reservation_id = payload["reservation"]["reservation_id"].as_str().unwrap();
    let row_expires_at: OffsetDateTime =
        sqlx::query_scalar("SELECT expires_at FROM budget_reservations WHERE reservation_id = $1")
            .bind(reservation_id)
            .fetch_one(&pool)
            .await
            .expect("the issued reservation row");
    let carried = payload["reservation"]["expires_at"]
        .as_str()
        .expect("the work item's reservation carries its hold window");
    assert_eq!(
        UtcTimestamp::parse_rfc3339(carried)
            .expect("an RFC 3339 instant")
            .unix_nanoseconds(),
        row_expires_at.unix_timestamp_nanos(),
        "the reference's window is the ledger's own, not a second clock"
    );
    let issued_at = payload["reservation"]["issued_at"]
        .as_str()
        .expect("the work item's reservation carries its issue instant");
    assert!(
        UtcTimestamp::parse_rfc3339(issued_at)
            .expect("an RFC 3339 instant")
            .unix_nanoseconds()
            < row_expires_at.unix_timestamp_nanos(),
        "a hold that expires at or before it was issued would refuse every delivery"
    );

    let active: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM budget_reservations WHERE status = 'active'")
            .fetch_one(&pool)
            .await
            .expect("count active reservations");
    assert_eq!(active, 1, "exactly one active reservation was issued");
}

/// `SIGNOFF-REPAIR.11.48` — which incarnation a run names. `authority.md` said a
/// run links its attempt to the incarnation that RAN it. The run writer links it
/// to the role's incarnation current when the result FOLDS, and a result
/// carries nothing that says which incarnation ran it. The two differ when the
/// role's incarnation changes between the offer and the result, as a
/// re-enrollment on a machine whose journal survives does: the run names the
/// new incarnation. This pins the behaviour the book now states, so the
/// sentence cannot drift from the code again.
#[tokio::test]
async fn a_run_names_the_incarnation_current_when_its_result_folds() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;
    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite-inc",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-inc",
    )
    .await;
    let (handshake, token, ep7) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let work = handshake["replay"][0].clone();
    let command_id = work["command_id"].as_str().unwrap().to_string();

    // The incarnation the work was offered under…
    let offered_under: String = sqlx::query_scalar(
        "SELECT incarnation_id FROM incarnations WHERE role_id = $1 AND valid_to IS NULL",
    )
    .bind(&role)
    .fetch_one(&pool)
    .await
    .expect("the role's incarnation");
    // …ends, and another begins, before the result arrives.
    let ended_at: time::OffsetDateTime = sqlx::query_scalar(
        "UPDATE incarnations SET valid_to = now() WHERE incarnation_id = $1 \
         RETURNING valid_to",
    )
    .bind(&offered_under)
    .fetch_one(&pool)
    .await
    .expect("the incarnation ends");
    let began_at: time::OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO incarnations (incarnation_id, role_id, tenant_id, valid_from, node_id) \
         VALUES ('inc_after_the_offer', $1, $2, now(), $1) \
         RETURNING valid_from",
    )
    .bind(&role)
    .bind(&tenant)
    .fetch_one(&pool)
    .await
    .expect("the next incarnation begins");

    let (status, list) = get(
        &client,
        &server.base(),
        &format!("/v1/admin/incarnations?tenant_id={tenant}"),
        &human,
    )
    .await;
    assert_eq!(status, 200, "incarnation inventory: {list}");
    let incarnations = list["incarnations"].as_array().expect("incarnations array");
    assert_eq!(incarnations.len(), 2);
    assert_eq!(incarnations[0]["incarnation_id"], "inc_after_the_offer");
    assert_eq!(incarnations[0].get("valid_to"), Some(&Value::Null));
    assert_eq!(incarnations[1]["incarnation_id"], offered_under);
    for (field, stored) in [
        (&incarnations[0]["valid_from"], began_at),
        (&incarnations[1]["valid_to"], ended_at),
    ] {
        let wire = field.as_str().expect("inventory date");
        assert!(wire.ends_with("+00:00"), "{wire}");
        let decoded = time::OffsetDateTime::parse(wire, &Rfc3339).expect("valid RFC 3339 date");
        assert_eq!(decoded, stored);
    }

    let attempt = "att_00000000-0000-7000-8000-00000000004a";
    let result = work_result(&command_id, "an answer", attempt);
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep7,
        "evt_00000000-0000-7000-8000-00000000004a",
        "op_00000000-0000-7000-8000-00000000004a",
        &result,
    )
    .await;
    assert_eq!(status, 200, "event accepted: {receipt}");
    let named: String = sqlx::query_scalar("SELECT incarnation_id FROM runs WHERE attempt_id = $1")
        .bind(attempt)
        .fetch_one(&pool)
        .await
        .expect("the run row");
    assert_eq!(
        named, "inc_after_the_offer",
        "the run names the incarnation current when the result folded, not {offered_under}, \
         the one the work was offered under"
    );
}

/// A node-emitted work result folds into the thread as a contribution — and
/// duplicate transport produces exactly ONE domain effect at both layers (the
/// receipt dedupe and the idempotency claim).
#[tokio::test]
async fn node_result_becomes_one_contribution_despite_duplicates() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-result",
    )
    .await;

    let (handshake, token, ep7) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let work = handshake["replay"][0].clone();
    let command_id = work["command_id"].as_str().unwrap().to_string();
    let reservation_id = work["payload"]["reservation"]["reservation_id"]
        .as_str()
        .unwrap()
        .to_string();
    let result = work_result(
        &command_id,
        "the agent's independent answer",
        "att_00000000-0000-7000-8000-000000000001",
    );

    // First delivery: accepted, and the thread gains exactly one contribution.
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep7,
        "evt_00000000-0000-7000-8000-000000000001",
        "op_00000000-0000-7000-8000-000000000001",
        &result,
    )
    .await;
    assert_eq!(status, 200, "event accepted");
    assert_eq!(receipt["accepted"], json!(true));

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let contributions: Vec<&Value> = events
        .iter()
        .filter(|e| e["event_type"] == "thread.contribution_submitted")
        .collect();
    assert_eq!(contributions.len(), 1, "exactly one contribution exists");
    assert_eq!(
        contributions[0]["body"]["author"].as_str().unwrap(),
        role,
        "the contribution's author is the node's role"
    );
    assert_eq!(
        contributions[0]["body"]["content"].as_str().unwrap(),
        "the agent's independent answer",
        "the adapter content landed verbatim"
    );

    // The reservation settled with the reported usage.
    let settled: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM budget_reservations WHERE reservation_id = $1 AND status = 'settled'",
    )
    .bind(&reservation_id)
    .fetch_one(&pool)
    .await
    .expect("count settled");
    assert_eq!(settled, 1, "the reservation settled with the result");

    // THE `.1.6.2` run writer: the result's attempt id linked the run to the
    // role's CURRENT incarnation, in the same transaction as the fold.
    let run: (String, String, String, String, String, time::OffsetDateTime) = sqlx::query_as(
        "SELECT r.run_id, r.attempt_id, r.incarnation_id, i.role_id, r.tenant_id, r.created_at \
         FROM runs r JOIN incarnations i ON i.incarnation_id = r.incarnation_id",
    )
    .fetch_one(&pool)
    .await
    .expect("the run row");
    assert!(
        run.0.starts_with("run_"),
        "the run id is branded: {}",
        run.0
    );
    assert_eq!(
        run.1, "att_00000000-0000-7000-8000-000000000001",
        "the run links the result's attempt"
    );
    assert_eq!(run.3, role, "the run links the role's incarnation");
    assert_eq!(run.4, tenant, "the run belongs to the tenant");

    // The inspection surface shows the chain (no database surgery).
    let response = client
        .get(format!(
            "{}/v1/admin/runs?tenant_id={tenant}",
            server.base()
        ))
        .header(PRINCIPAL_HEADER, &human)
        .send()
        .await
        .expect("runs list");
    assert_eq!(response.status().as_u16(), 200);
    let runs: Value = response.json().await.expect("runs json");
    let listed = runs["runs"].as_array().expect("runs array");
    assert_eq!(listed.len(), 1, "exactly one run: {runs}");
    assert_eq!(
        listed[0]["attempt_id"],
        json!("att_00000000-0000-7000-8000-000000000001")
    );
    assert_eq!(listed[0]["role_id"], json!(role));
    assert_eq!(listed[0]["incarnation_id"], run.2);
    let wire = listed[0]["created_at"].as_str().expect("run creation date");
    assert!(wire.ends_with("+00:00"), "{wire}");
    let created_at = time::OffsetDateTime::parse(wire, &Rfc3339).expect("valid RFC 3339 date");
    assert_eq!(created_at, run.5);

    // Duplicate transport #1: the SAME event id → the receipt dedupe says no.
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep7,
        "evt_00000000-0000-7000-8000-000000000001",
        "op_00000000-0000-7000-8000-000000000001",
        &result,
    )
    .await;
    assert_eq!(status, 200, "duplicate event answered");
    assert_eq!(
        receipt["accepted"],
        json!(false),
        "the duplicate was refused"
    );

    // Duplicate transport #2: a NEW event id re-delivering the SAME work result →
    // the idempotency claim replays the original application.
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep7,
        "evt_00000000-0000-7000-8000-000000000002",
        "op_00000000-0000-7000-8000-000000000002",
        &result,
    )
    .await;
    assert_eq!(status, 200, "redelivered work result answered");
    assert_eq!(
        receipt["accepted"],
        json!(true),
        "the new receipt is recorded"
    );

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let contributions: Vec<&Value> = events
        .iter()
        .filter(|e| e["event_type"] == "thread.contribution_submitted")
        .collect();
    assert_eq!(
        contributions.len(),
        1,
        "the redelivered result produced NO second domain effect"
    );

    // Neither duplicate produced a second run: one result = one run, ever.
    let run_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM runs")
        .fetch_one(&pool)
        .await
        .expect("count runs");
    assert_eq!(run_count, 1, "the duplicates wrote no second run");

    // The audit trail records the role's authorized application.
    let (status, audit) = get(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/audit?tenant_id={tenant}"),
        &human,
    )
    .await;
    assert_eq!(status, 200, "audit view succeeds");
    let applied: Vec<&Value> = audit["records"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["action"] == "thread_contribute" && r["decision"] == "allowed")
        .collect();
    assert!(!applied.is_empty(), "the node's application is audited");
}

/// A challenge of a role's contribution dispatches revise work to that role's
/// node; the node's revision folds in and answers the challenge.
#[tokio::test]
async fn challenge_dispatches_revise_work_and_the_revision_lands() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-challenge",
    )
    .await;

    let (first_view, first_token, ep4) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let command_id = first_view["replay"][0]["command_id"]
        .as_str()
        .unwrap()
        .to_string();
    let reservation_id = first_view["replay"][0]["payload"]["reservation"]["reservation_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = submit_event(
        &client,
        &server.base(),
        &role,
        &first_token,
        ep4,
        "evt_00000000-0000-7000-8000-000000000011",
        "op_00000000-0000-7000-8000-000000000011",
        &work_result(
            &command_id,
            "answer one",
            "att_00000000-0000-7000-8000-000000000011",
        ),
    )
    .await;
    assert_eq!(status, 200, "contribution lands");
    let settled: String =
        sqlx::query_scalar("SELECT status FROM budget_reservations WHERE reservation_id = $1")
            .bind(&reservation_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(settled, "settled", "the landed invite closed its hold");

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let contribution_id = events
        .iter()
        .find(|e| e["event_type"] == "thread.contribution_submitted")
        .expect("the contribution exists")["event_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.challenge",
            "key-challenge",
            json!({
                "tenant_id": tenant,
                "target_event_id": contribution_id,
                "content": "is this justified?",
            }),
        ),
    )
    .await;
    assert_eq!(status, 200, "challenge succeeds");

    // The challenge dispatched revise work to the contribution's author (the role).
    let (replay_view, replay_token, ep5) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let replay = replay_view["replay"].as_array().expect("replay array");
    assert_eq!(
        replay.len(),
        1,
        "settled invite withheld; new revision delivered"
    );
    assert_ne!(replay[0]["command_id"], json!(command_id));
    let revise = replay
        .iter()
        .find(|c| c["payload"]["kind"] == "revise")
        .expect("the revise work item exists");
    assert_ne!(
        revise["payload"]["reservation"]["reservation_id"],
        json!(reservation_id),
        "revision work has its own hold"
    );
    let challenge_id = thread_events(&client, &server.base(), &thread, &tenant, &human)
        .await
        .iter()
        .find(|e| e["event_type"] == "thread.challenge_posted")
        .expect("the challenge event exists")["event_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        revise["payload"]["target_event_id"].as_str().unwrap(),
        challenge_id,
        "the revise work targets the challenge (the domain's revise target)"
    );

    let (status, _) = submit_event(
        &client,
        &server.base(),
        &role,
        &replay_token,
        ep5,
        "evt_00000000-0000-7000-8000-000000000012",
        "op_00000000-0000-7000-8000-000000000012",
        &work_result(
            revise["command_id"].as_str().unwrap(),
            "the revision",
            "att_00000000-0000-7000-8000-000000000012",
        ),
    )
    .await;
    assert_eq!(status, 200, "revision lands");

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert!(
        events
            .iter()
            .any(|e| e["event_type"] == "thread.revision_submitted"),
        "the revision is in the timeline"
    );
    let (status, body) = get(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}?tenant_id={tenant}"),
        &human,
    )
    .await;
    assert_eq!(status, 200, "state view succeeds");
    assert_eq!(
        body["state"]["open_challenges"].as_u64().unwrap(),
        0,
        "the revision answered the challenge"
    );
    assert_eq!(body["state"]["revisions"].as_u64().unwrap(), 1);
}

/// A ceiling that cannot cover the work reservation denies the dispatch AT THE
/// INVITE — the work item is still enqueued (without a reservation), so the
/// node's budget gate refuses `failed_before_dispatch` instead of calling a
/// provider.
#[tokio::test]
async fn budget_denial_enqueues_work_without_a_reservation() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, _thread, cert_hex, key_hex) =
        bootstrap(&client, &server.base()).await;

    let (status, created) = command(
        &client,
        &server.base(),
        "/v1/threads",
        &human,
        &envelope(
            "thread.create",
            "key-create-tight",
            json!({
                "tenant_id": tenant,
                "subject": "tight budget",
                "objective": "deny the dispatch",
                "budget": { "calls": 0 },
            }),
        ),
    )
    .await;
    assert_eq!(status, 200, "the tight thread creates");
    let thread = created["thread_id"].as_str().unwrap().to_string();

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite-tight",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(
        status, 200,
        "the invite itself succeeds (dispatch is denied, not the invite)"
    );
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-tight",
    )
    .await;

    let (handshake, _token, _ep6) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let work = &handshake["replay"][0];
    assert_eq!(work["payload"]["kind"].as_str().unwrap(), "contribute");
    assert!(
        work["payload"]["reservation"].is_null(),
        "no reservation: the ceiling refused"
    );
    assert!(
        work["payload"]["reservation_reason"]
            .as_str()
            .unwrap()
            .contains("budget"),
        "the denial reason rides with the work item"
    );

    let denied: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM budget_reservations WHERE status = 'denied'")
            .fetch_one(&pool)
            .await
            .expect("count denials");
    assert_eq!(denied, 1, "the denial is itself a recorded row");
}

/// A work result arriving after the thread closed is stored as the work
/// command's idempotent REJECTION — the receipt still stands (the node did emit
/// it), and a re-delivery reproduces the rejection without a domain effect.
#[tokio::test]
async fn result_after_close_is_stored_as_a_rejection() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-close",
    )
    .await;
    let (handshake, token, ep7) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let command_id = handshake["replay"][0]["command_id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.close",
            "key-close",
            json!({ "tenant_id": tenant, "reason": "time" }),
        ),
    )
    .await;
    assert_eq!(status, 200, "thread closes");

    let result = work_result(
        &command_id,
        "too late",
        "att_00000000-0000-7000-8000-000000000021",
    );
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep7,
        "evt_00000000-0000-7000-8000-000000000021",
        "op_00000000-0000-7000-8000-000000000021",
        &result,
    )
    .await;
    assert_eq!(status, 200, "the receipt stands");
    assert_eq!(receipt["accepted"], json!(true));

    // The rejection is stored: a re-delivery (new event id, same work) replays it.
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep7,
        "evt_00000000-0000-7000-8000-000000000022",
        "op_00000000-0000-7000-8000-000000000022",
        &result,
    )
    .await;
    assert_eq!(status, 200, "redelivery answered");
    assert_eq!(receipt["accepted"], json!(true));

    // The fold's row is keyed by the work item — the node and its command id
    // (`SIGNOFF-REPAIR.4.3.3`), and under the dev rule the node id is the role's.
    let stored: (Value,) = sqlx::query_as(
        "SELECT response_result FROM idempotency WHERE tenant_id = $1 AND idempotency_key = $2",
    )
    .bind(&tenant)
    .bind(format!("{role}:{command_id}"))
    .fetch_one(&pool)
    .await
    .expect("the stored result");
    assert_eq!(stored.0["ok"], json!(false), "the rejection was stored");
    assert_eq!(
        stored.0["error"]["code"].as_str().unwrap(),
        "invalid_transition",
        "the stored code names the transition refusal"
    );

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert!(
        !events
            .iter()
            .any(|e| e["event_type"] == "thread.contribution_submitted"),
        "no contribution entered the closed thread"
    );
    // Closure preserved the timeline as-is: the close event is last.
    assert_eq!(
        events.last().unwrap()["event_type"].as_str().unwrap(),
        "thread.closed"
    );
}

/// Ordinary channel events (WP3 traffic without a work payload) stay receipts:
/// no domain effect, no idempotency claim.
#[tokio::test]
async fn ordinary_channel_events_stay_receipts_only() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    // The `.1.2.2` contract: authenticate (handshake → fencing token) before any
    // channel traffic, even a receipt-only event.
    let (_handshake, token, ep8) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        ep8,
        "evt_00000000-0000-7000-8000-000000000031",
        "op_00000000-0000-7000-8000-000000000031",
        &json!({ "kind": "some_other_signal", "value": 1 }),
    )
    .await;
    assert_eq!(status, 200, "the event is accepted");
    assert_eq!(receipt["accepted"], json!(true));

    let claims: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM idempotency WHERE tenant_id = $1")
        .bind(&tenant)
        .fetch_one(&pool)
        .await
        .expect("count claims");
    assert_eq!(claims, 1, "only the thread-create command claimed a key");
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert_eq!(events.len(), 1, "the thread timeline is untouched");
}

/// A temporary journal path under the repo's build dir (same-volume locality, §13).
/// A fixture directory for one control, created exclusively on the repository's
/// own volume and REMOVED when the control passes (`SIGNOFF-REPAIR.11.2.1.3.2.5`).
/// A failing control keeps its fixture, and its WAL, as the diagnostic.
///
/// ⚠️ The guard must be BOUND to a local: as a temporary it would be dropped at
/// the end of its statement, taking the journal out from under the node.
fn journal_fixture(name: &str) -> Fixture {
    Fixture::create("cached-decision-live", name).expect("the fixture directory is new")
}

/// THE `.1.5.2` acceptance leg (ADR-008), measured end-to-end: the delivery
/// carries the admission decision; a FRESH, epoch-current cached allow drives
/// the REAL node worker to completion (the contribution lands); a revocation
/// bumps the tenant epoch; and the NEXT dispatch — of work delivered BEFORE the
/// revocation — is refused at the dispatch boundary WITHOUT a re-ask (the
/// adapter never runs, the refusal is journaled, no contribution lands).
#[tokio::test]
async fn a_revocation_invalidates_the_cached_decision_at_the_next_dispatch() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    // The invitation rides the accept; the work item carries the admission decision.
    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-cd-inv",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-cd-acc",
    )
    .await;

    // THE delivery carries the decision: the handshake replay names the admitting
    // record + digest + decision time + the epoch at decision time (0 — no
    // revocation yet), and the response carries the current epoch.
    let (view, _token, _ep9) = handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    // Per tenant since `SIGNOFF-REPAIR.5.3.5.3.2`: the node's own tenant is
    // the only one it holds work for here.
    assert_eq!(
        view["revocation_epochs"],
        json!({ tenant.clone(): 0 }),
        "fresh tenant epoch"
    );
    let work = &view["replay"][0];
    assert!(
        work["authz_ref"]
            .as_str()
            .is_some_and(|s| s.starts_with("authz_")),
        "the delivery names the admitting record: {work}"
    );
    assert!(
        work["policy_digest"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "the delivery carries the policy digest"
    );
    let (inbox_decided_at, recorded_decided_at): (OffsetDateTime, OffsetDateTime) = sqlx::query_as(
        "SELECT i.decided_at, a.decided_at
           FROM node_inbox i
           JOIN authorization_records a ON a.record_id = i.authz_ref
                                      AND a.tenant_id = i.tenant_id
          WHERE i.node_id = $1 AND i.command_id = $2",
    )
    .bind(&role)
    .bind(work["command_id"].as_str().expect("delivered command ID"))
    .fetch_one(&pool)
    .await
    .expect("original admission and inbox row");
    assert_eq!(inbox_decided_at, recorded_decided_at);
    let expected = UtcTimestamp::from_unix_parts(
        recorded_decided_at.unix_timestamp(),
        recorded_decided_at.nanosecond(),
    )
    .expect("original admission instant is in range");
    assert_eq!(
        work["decided_at"],
        expected.to_rfc3339().replace("+00:00", "Z"),
        "the replay carries the original stored admission time"
    );
    assert_eq!(work["revocation_epoch"], json!(0), "decided under epoch 0");

    // Drive the REAL node worker against the live server: the fresh, epoch-
    // current cached allow dispatches and the contribution lands.
    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let cert_der = from_hex(&cert_hex).expect("cert hex");
    let fixture = journal_fixture("revoked-cache");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        cert_der,
        key,
    )
    .await
    .expect("open node");
    node.reconcile()
        .await
        .expect("reconcile journals the delivery");
    // The adapter completes whatever it is handed, so the ONLY thing that can
    // keep the revise from dispatching below is the gate; its counter is how
    // the control sees that the provider was never reached (`SIGNOFF-REPAIR.4.4.3`).
    let adapter = reasonbraid_adapter::FakeAdapter::new(
        vec![reasonbraid_adapter::ScriptStep::Complete { usage: None }],
        reasonbraid_adapter::StatusLookupSpec::Unsupported,
        reasonbraid_adapter::AdapterCapabilities {
            streaming: false,
            cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
        },
    );
    let invocations = adapter.invocation_counter();
    let worker = reasonbraid_node::Worker::new(
        node.clone(),
        adapter,
        reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        std::time::Duration::from_millis(50),
    );
    worker.tick().await.expect("the fresh allow dispatches");
    assert_eq!(
        invocations.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the fresh allow reached the provider once"
    );

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let contribution_id = events
        .iter()
        .find(|e| e["event_type"] == "thread.contribution_submitted")
        .expect("the contribution exists")["event_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Second work item, delivered BEFORE the revocation (the epoch is still 0):
    // the human challenges the contribution, the revise work rides the
    // challenge transaction.
    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.challenge",
            "key-cd-chl",
            json!({
                "tenant_id": tenant,
                "target_event_id": contribution_id,
                "content": "justify",
            }),
        ),
    )
    .await;
    assert_eq!(status, 200, "challenge succeeds");
    let epoch_after_delivery: i64 =
        sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id = $1")
            .bind(&tenant)
            .fetch_one(&pool)
            .await
            .expect("epoch");
    assert_eq!(epoch_after_delivery, 0, "still no revocation yet");

    // Revoke the role's grant — the epoch bump is the cache-invalidation signal.
    let role_grant: String = sqlx::query_scalar(
        "SELECT grant_id FROM authority_grants WHERE tenant_id = $1 AND status = 'active' \
         AND subject_kind = 'role'",
    )
    .bind(&tenant)
    .fetch_one(&pool)
    .await
    .expect("the role's active grant");
    let (status, revoked) = admin_revoke(
        &client,
        &server.base(),
        &format!("/v1/admin/grants/{role_grant}/revoke"),
        &human,
        &tenant,
    )
    .await;
    assert_eq!(status, 200, "the revocation succeeds: {revoked}");
    let epoch_after_revocation: i64 =
        sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id = $1")
            .bind(&tenant)
            .fetch_one(&pool)
            .await
            .expect("epoch");
    assert_eq!(
        epoch_after_revocation, 1,
        "the revocation bumped the tenant epoch (measured)"
    );

    // THE next dispatch refuses WITHOUT a re-ask: the revise work was decided
    // under epoch 0, the node now knows epoch 1 — the cached decision is stale,
    // so the dispatch boundary refuses it and the adapter never runs.
    worker
        .tick()
        .await
        .expect("the tick journals the refusal, no error");
    let refused = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .find(|w| w.latest_attempt_status.as_deref() == Some("failed_before_dispatch"))
        .expect("the revise dispatch was refused");
    let attempts = node
        .journal()
        .attempts_for_operation(refused.operation_id.as_deref().expect("operation"))
        .await
        .expect("attempt list");
    assert_eq!(attempts.len(), 1, "exactly one attempt — the refusal");
    let evidence = attempts[0].evidence.clone().unwrap_or_default();
    assert!(
        evidence.contains("cached admission decision is stale")
            && evidence.contains("recorded epoch 0")
            && evidence.contains("current epoch 1"),
        "the refusal is the stale-decision gate's own (recorded epoch 0 vs current 1): {evidence}"
    );
    assert_eq!(attempts[0].status, "failed_before_dispatch");
    assert_eq!(
        invocations.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the refused revise never reached the provider"
    );

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert_eq!(
        events
            .iter()
            .filter(|e| e["event_type"] == "thread.contribution_submitted")
            .count(),
        1,
        "exactly the one contribution the fresh allow produced"
    );
    // A revise lands as `thread.revision_submitted`, never as a contribution, so
    // counting contributions alone could not see a revise that slipped through.
    assert_eq!(
        events
            .iter()
            .filter(|e| e["event_type"] == "thread.revision_submitted")
            .count(),
        0,
        "the refused revise dispatched nothing — no revision landed"
    );
}

/// Lowercase-hex decode (the enroll response ships DER as hex).
fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    if !s.len().is_multiple_of(2) {
        return Err("odd-length hex".to_string());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

/// THE `.2.4` acceptance leg, measured end-to-end: a node whose adapter keeps
/// refusing re-dispatches bounded, then reports the DEAD LETTER — the server
/// auto-quarantines the inbox row with the reason. The operator REPLAYS the
/// command (the quarantine clears, the admission decision refreshes, the row
/// re-sequences), and the node's NEXT tick re-delivers it under the fresh
/// decision — the re-dispatch completes and the contribution lands.
#[tokio::test]
async fn a_dead_lettered_command_replays_and_redispatches() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;

    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-dl-inv",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-dl-acc",
    )
    .await;

    let cert_der = from_hex(&cert_hex).expect("cert hex");
    let fixture = journal_fixture("dead-letter-live");
    let journal = fixture.join("node.db");

    // Phase 1: a worker whose adapter ALWAYS refuses before dispatch. Three
    // bounded attempts (`.2.3`), then the retry gate's terminal refusal
    // reports the dead letter — the server auto-quarantines the inbox row.
    let command_id = {
        let key_der = from_hex(&key_hex).expect("key hex");
        let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
        let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
            .expect("key parses");
        let node = reasonbraid_node::Node::open(
            journal.clone(),
            server.base(),
            role.clone(),
            cert_der.clone(),
            key,
        )
        .await
        .expect("open node");
        node.reconcile().await.expect("reconcile");
        let work = node.journal().work_items().await.expect("work items");
        let command_id = work[0].command_id.clone();
        let worker = reasonbraid_node::Worker::new(
            node.clone(),
            reasonbraid_adapter::FakeAdapter::new(
                vec![reasonbraid_adapter::ScriptStep::FailBeforeDispatch {
                    reason: "provider unavailable".to_string(),
                }],
                reasonbraid_adapter::StatusLookupSpec::Unsupported,
                reasonbraid_adapter::AdapterCapabilities {
                    streaming: false,
                    cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                    provider_idempotency: false,
                    status_lookup: false,
                    tool_support: false,
                    policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
                },
            ),
            reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
                calls: Some(100),
                input_tokens: Some(100_000),
                output_tokens: Some(100_000),
                wall_clock_seconds: Some(10_000),
            }),
            std::time::Duration::from_millis(50),
        );
        // Four ticks: 3 bounded attempts + the terminal refusal (the report).
        for _ in 0..4 {
            worker.tick().await.expect("tick");
        }
        command_id
    };

    // The server auto-quarantined the row with the refusal reason.
    let (quarantined_at, reason): (time::OffsetDateTime, String) = sqlx::query_as(
        "SELECT quarantined_at, quarantine_reason FROM node_inbox \
             WHERE node_id = $1 AND command_id = $2",
    )
    .bind(&role)
    .bind(&command_id)
    .fetch_one(&pool)
    .await
    .expect("the row");
    assert!(
        reason.contains("bounded retry budget is exhausted"),
        "the quarantine carries the terminal reason (why re-dispatch stopped): {reason}"
    );
    let (status, inspection) = get(
        &client,
        &server.base(),
        &format!("/v1/nodes/inbox?tenant_id={tenant}&node_id={role}"),
        &human,
    )
    .await;
    assert_eq!(status, 200, "{inspection}");
    let row = &inspection["rows"][0];
    assert_eq!(row["command_id"], command_id);
    assert_eq!(row["delivery_state"], "dead_lettered");
    assert_eq!(row["quarantine_reason"], reason);
    let wire = row["quarantined_at"].as_str().expect("quarantine date");
    assert!(wire.ends_with('Z'), "{wire}");
    let read_at = time::OffsetDateTime::parse(wire, &Rfc3339).expect("valid RFC 3339 date");
    assert_eq!(read_at, quarantined_at);

    // THE operator replay: the quarantine clears, the admission decision
    // refreshes, the row re-sequences to the delivery tail.
    let response = client
        .post(format!("{}/v1/nodes/replay", server.base()))
        .header(PRINCIPAL_HEADER, &human)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": role,
            "command_id": command_id,
        }))
        .send()
        .await
        .expect("replay request");
    assert_eq!(response.status().as_u16(), 200, "the replay succeeds");

    // Phase 2: a worker over the SAME journal with a COMPLETING adapter —
    // the re-delivered command refreshes its cached decision, the retry gate
    // re-arms (the old refusals precede the fresh decision), and the
    // re-dispatch completes: the contribution lands.
    {
        let key_der = from_hex(&key_hex).expect("key hex");
        let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
        let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
            .expect("key parses");
        let node = reasonbraid_node::Node::open(
            journal,
            server.base(),
            role.clone(),
            cert_der.clone(),
            key,
        )
        .await
        .expect("open node");
        node.reconcile().await.expect("reconcile");
        let worker = reasonbraid_node::Worker::new(
            node.clone(),
            reasonbraid_adapter::FakeAdapter::new(
                vec![reasonbraid_adapter::ScriptStep::Complete { usage: None }],
                reasonbraid_adapter::StatusLookupSpec::Unsupported,
                reasonbraid_adapter::AdapterCapabilities {
                    streaming: false,
                    cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                    provider_idempotency: false,
                    status_lookup: false,
                    tool_support: false,
                    policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
                },
            ),
            reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
                calls: Some(100),
                input_tokens: Some(100_000),
                output_tokens: Some(100_000),
                wall_clock_seconds: Some(10_000),
            }),
            std::time::Duration::from_millis(50),
        );
        worker.tick().await.expect("the replayed dispatch");
    }

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert_eq!(
        events
            .iter()
            .filter(|e| e["event_type"] == "thread.contribution_submitted")
            .count(),
        1,
        "the replayed command dispatched exactly once — one contribution landed"
    );
}

/// The delivery state of one node's single inbox row, read through the view the
/// `GET /v1/nodes/inbox` and MCP `list_inbox` surfaces both publish.
///
/// Assertion-only SQL, which this suite permits: the fact under test IS the
/// derivation, so reading it at its source is the honest measurement.
async fn delivery_state(pool: &PgPool, node_id: &str) -> String {
    sqlx::query_scalar("SELECT delivery_state FROM node_inbox_state WHERE node_id = $1")
        .bind(node_id)
        .fetch_one(pool)
        .await
        .expect("the node has exactly one inbox row")
}

/// The role's active grant — the one that admitted the ACCEPT transaction, and
/// therefore the authority the dispatched work item carries.
async fn role_grant(pool: &PgPool, tenant: &str) -> String {
    sqlx::query_scalar(
        "SELECT grant_id FROM authority_grants WHERE tenant_id = $1 AND status = 'active' \
         AND subject_kind = 'role'",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
    .expect("the role's active grant")
}

/// The node still holds a usable certificate — the OTHER reason `replay` can
/// return an empty tail (`SIGNOFF-REPAIR.4.1.3.1`). Asserting it stays true is
/// what makes an empty tail attributable to the authority predicate rather than
/// to the credential one: a control must prove the RIGHT thing happened, not
/// merely that the wrong number is absent (`.6.2.1`, `.6.2.2`, `.6.2.4`).
async fn credential_is_usable(pool: &PgPool, node_id: &str) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM node_certificates \
         WHERE node_id = $1 AND revoked_at IS NULL AND expires_at > now())",
    )
    .bind(node_id)
    .fetch_one(pool)
    .await
    .expect("certificate probe")
}

/// Dispatch one work item into the role's inbox and return the fixture around it.
async fn dispatch_one_work_item(
    client: &reqwest::Client,
    base: &str,
    key: &str,
) -> (String, String, String, String, String, String) {
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(client, base).await;
    let (status, _) = command(
        client,
        base,
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            &format!("{key}-inv"),
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(client, base, &role, &thread, &tenant, &format!("{key}-acc")).await;
    (tenant, human, role, thread, cert_hex, key_hex)
}

/// THE §10.6 `revoked` TERMINAL (`SIGNOFF-REPAIR.11.24.1.1.2`).
///
/// An undelivered command whose ADMITTING grant is revoked reaches §10.6's
/// `revoked` terminal, stops being offered, and — the arm that decided the
/// view's precedence — stays there when a later cursor acknowledgement sweeps
/// past it.
#[tokio::test]
async fn a_revoked_grant_makes_its_undelivered_command_revoked_and_withholds_it() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, _thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-rvk").await;

    // THE POSITIVE CONTROL FIRST: before the revocation the row is `queued` and
    // the tail actually carries it. Without this, an empty tail after the
    // revocation would prove nothing — the suite would pass on a delivery path
    // that never worked.
    assert_eq!(
        delivery_state(&pool, &role).await,
        "queued",
        "the dispatched row starts queued"
    );
    let (view, _token, _epoch) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    assert_eq!(
        view["replay"].as_array().map(Vec::len),
        Some(1),
        "the tail carries the work item while its authority stands: {view}"
    );

    // Revoke the grant that admitted the ACCEPT — the transaction the work item
    // rides — through the PUBLIC route. The human keeps its own admin grant.
    let grant = role_grant(&pool, &tenant).await;
    let (status, revoked) = admin_revoke(
        &client,
        &server.base(),
        &format!("/v1/admin/grants/{grant}/revoke"),
        &human,
        &tenant,
    )
    .await;
    assert_eq!(status, 200, "the revocation succeeds: {revoked}");

    assert_eq!(
        delivery_state(&pool, &role).await,
        "revoked",
        "the undelivered command reads §10.6's `revoked` once its grant is withdrawn"
    );
    assert!(
        credential_is_usable(&pool, &role).await,
        "the node's certificate is still usable, so an empty tail is the AUTHORITY \
         predicate's doing and not the credential one's"
    );
    let (view, token, epoch) = handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    assert_eq!(
        view["replay"].as_array().map(Vec::len),
        Some(0),
        "a revoked command is withheld from the tail: {view}"
    );

    // THE ARM THAT DECIDED THE PRECEDENCE. `acknowledge` marks every row up to
    // the acked cursor, withheld rows included, so a terminal placed BELOW
    // `transport_received` would be a terminal this ack pops the row out of.
    //
    // The token is THIS handshake's — a re-handshake bumps the lease epoch and
    // fences the previous one — and the cursor is the ledger's own high-water
    // mark, because the channel refuses an ack AHEAD of it (`cursor_ahead`).
    // The sweep under test is the ack's `cursor <= $2` predicate, not an
    // out-of-range number.
    let high_water: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(cursor), 0) FROM node_inbox WHERE node_id = $1")
            .bind(&role)
            .fetch_one(&pool)
            .await
            .expect("the node's ledger high-water cursor");
    let response = client
        .post(format!("{}/v1/nodes/ack", server.base()))
        .json(&json!({
            "channel_version": CHANNEL_VERSION,
            "node_id": role,
            "ack_cursor": high_water,
            "fencing_token": token,
            "lease_epoch": epoch,
        }))
        .send()
        .await
        .expect("ack request");
    let ack_status = response.status().as_u16();
    let ack_body: Value = response.json().await.expect("ack json");
    assert_eq!(
        ack_status, 200,
        "the ack is accepted (cursor {high_water}): {ack_body}"
    );
    assert_eq!(
        delivery_state(&pool, &role).await,
        "revoked",
        "a cursor acknowledgement does not move a revoked row into `transport_received` — \
         the row was never offered, and a terminal a sweep can leave is not a terminal"
    );

    // ⭐ AND THE COLUMN UNDERNEATH IT NOW RECORDS THE TRUTH, WHICH IS THE
    // REPAIR AND NOT A REGRESSION (`SIGNOFF-REPAIR.11.24.1.1.1.1`).
    //
    // 🔴 This assertion used to read `receipt.is_none()`, and it passed for the
    // WRONG REASON. The ack's superseded predicate excluded the row because it
    // was authority-ended AT ACK TIME — not because the transport never carried
    // it. But this control's own positive arm above HANDED THE ROW TO THE NODE
    // before the revocation: the tail carried it, and `acknowledged_at` means
    // *the node process durably holds this command*, which is true of this row.
    // The control asserted the node never received a row it had just watched the
    // node receive.
    //
    // ⛔ The guarantee that assertion was protecting is unchanged and is driven
    // where it can be stated exactly — on rows the tail NEVER carried, in
    // `node_inbox`'s `an_acknowledgement_receipts_what_was_offered_and_nothing_else`
    // (a node acking PAST a row it was never offered) and
    // `a_cursor_ack_does_not_receipt_a_row_the_tail_withheld`. Here the receipt
    // is asserted TOGETHER with the offer that earns it, so the pair cannot come
    // apart: a receipt without a recorded offer is the defect, not a receipt.
    let (offered, receipt): (Option<OffsetDateTime>, Option<OffsetDateTime>) =
        sqlx::query_as("SELECT offered_at, acknowledged_at FROM node_inbox WHERE node_id = $1")
            .bind(&role)
            .fetch_one(&pool)
            .await
            .expect("read the row's offer and receipt");
    let offered = offered.expect("the positive arm above offered this row to the node");
    let receipt = receipt.expect("a row the tail carried earns its receipt");
    assert!(
        offered <= receipt,
        "the receipt cannot precede the offer that earns it: offered {offered}, acked {receipt}"
    );
}

/// THE §10.6 `expired` TERMINAL (`SIGNOFF-REPAIR.11.24.1.1.2`).
///
/// The ceiling is the admitting grant's OWN `expires_at` — a bound the issuing
/// tenant set, never a number this project chose (`.11.6`). A command cannot
/// outlive the authority that admitted it.
///
/// ⚠️ The grant is aged with direct SQL, the one fixture mutation this suite
/// makes: the alternative is waiting out the dev grant's 365-day lifetime, and
/// the aged column is the FIXTURE's fact (when the tenant's grant ends), not the
/// fact under test (what the view derives from it).
#[tokio::test]
async fn an_expired_grant_makes_its_undelivered_command_expired_and_withholds_it() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _human, role, _thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-exp").await;

    assert_eq!(
        delivery_state(&pool, &role).await,
        "queued",
        "the dispatched row starts queued"
    );
    let (view, _token, _epoch) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    assert_eq!(
        view["replay"].as_array().map(Vec::len),
        Some(1),
        "the tail carries the work item while its authority stands: {view}"
    );

    let grant = role_grant(&pool, &tenant).await;
    sqlx::query(
        "UPDATE authority_grants SET expires_at = now() - interval '1 hour' WHERE grant_id = $1",
    )
    .bind(&grant)
    .execute(&pool)
    .await
    .expect("age the admitting grant past its own expiry");

    assert_eq!(
        delivery_state(&pool, &role).await,
        "expired",
        "the undelivered command reads §10.6's `expired` once its grant's own window closes"
    );
    assert!(
        credential_is_usable(&pool, &role).await,
        "the node's certificate is still usable, so an empty tail is the AUTHORITY \
         predicate's doing and not the credential one's"
    );
    let (view, _token2, _epoch2) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    assert_eq!(
        view["replay"].as_array().map(Vec::len),
        Some(0),
        "an expired command is withheld from the tail: {view}"
    );
}

/// `POST /v1/nodes/inbox/prune` as the operator calls it.
async fn prune_inbox(
    client: &reqwest::Client,
    base: &str,
    principal: &str,
    tenant: &str,
    node_id: &str,
    min_age_seconds: i64,
) -> (u16, Value) {
    let response = client
        .post(format!("{base}/v1/nodes/inbox/prune"))
        .header(PRINCIPAL_HEADER, principal)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": node_id,
            "min_age_seconds": min_age_seconds,
        }))
        .send()
        .await
        .expect("prune request");
    let status = response.status().as_u16();
    (status, response.json().await.expect("prune json"))
}

/// THE RETENTION ANSWER FOR §10.6's `expired` (`SIGNOFF-REPAIR.11.24.1.1.2.1.1`).
///
/// A row that reached `expired` was never delivered, so it carries no
/// `acknowledged_at` and the prune's delivered predicate could never reach it —
/// which left it permanently unprunable once `.11.24.1.1.2.1` stopped the cursor
/// ack writing a receipt it had not earned. The window that reaches it is the
/// admitting grant's OWN `expires_at`: the exact instant the row entered the
/// terminal, so `min_age_seconds` measures time IN that state.
///
/// ⚠️ The grant is aged with direct SQL, this suite's one fixture mutation: the
/// alternative is waiting out the dev grant's 365-day lifetime.
#[tokio::test]
async fn an_expired_undelivered_command_prunes_on_its_own_window_and_the_receipt_says_so() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, _thread, _cert_hex, _key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-prn").await;

    let grant = role_grant(&pool, &tenant).await;
    sqlx::query(
        "UPDATE authority_grants SET expires_at = now() - interval '2 hours' WHERE grant_id = $1",
    )
    .bind(&grant)
    .execute(&pool)
    .await
    .expect("age the admitting grant two hours past its own expiry");
    assert_eq!(
        delivery_state(&pool, &role).await,
        "expired",
        "the undelivered command is in the terminal this prune is about"
    );

    // THE WINDOW IS RESPECTED, and this arm comes FIRST: without it a deletion
    // below would prove only that the row can be destroyed, not that the
    // operator's retention window governs when.
    let (status, held) = prune_inbox(&client, &server.base(), &human, &tenant, &role, 86_400).await;
    assert_eq!(status, 200, "the prune is admitted: {held}");
    assert_eq!(
        held["deleted"],
        json!(0),
        "a row whose grant expired two hours ago is NOT old enough for a one-day \
         window — the age measured is time in the terminal: {held}"
    );
    assert_eq!(held["after"], json!(1), "the row is still there: {held}");

    // Inside the window it goes, and the receipt names WHICH class it removed.
    let (status, pruned) = prune_inbox(&client, &server.base(), &human, &tenant, &role, 60).await;
    assert_eq!(status, 200, "the prune is admitted: {pruned}");
    assert_eq!(pruned["deleted"], json!(1), "the row is removed: {pruned}");
    assert_eq!(
        pruned["deleted_expired"],
        json!(1),
        "and the receipt attributes it to the EXPIRED class: {pruned}"
    );
    assert_eq!(
        pruned["deleted_delivered"],
        json!(0),
        "⛔ the operator is NOT told a never-delivered command was delivered: {pruned}"
    );
    assert_eq!(pruned["after"], json!(0), "the inbox is empty: {pruned}");
}

/// THE REVOCATION INSTANT, AND THE TWO ANSWERS IT SEPARATES
/// (`SIGNOFF-REPAIR.11.24.1.1.2.1.1.1`).
///
/// A `revoked` row is prunable on the instant of the revocation — the clock
/// `migrations/0077` gave it — and a row whose grant carries NO recoverable
/// instant is still retained. Both arms run here, because the second is the one
/// that keeps the first from becoming "delete every revoked row".
#[tokio::test]
async fn a_revoked_command_prunes_on_the_revocation_instant_and_is_retained_without_one() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, _thread, _cert_hex, _key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-prv").await;

    let grant = role_grant(&pool, &tenant).await;
    let (status, revoked) = admin_revoke(
        &client,
        &server.base(),
        &format!("/v1/admin/grants/{grant}/revoke"),
        &human,
        &tenant,
    )
    .await;
    assert_eq!(status, 200, "the revocation succeeds: {revoked}");
    assert_eq!(
        delivery_state(&pool, &role).await,
        "revoked",
        "the undelivered command is in the terminal this control is about"
    );

    // ⭐ THE ROW AND THE AUDIT TRAIL AGREE BY CONSTRUCTION, not by two clocks
    // happening to match: the status change and the effect record are stamped
    // with the SAME `at`, sampled once after the guard wait.
    let (revoked_at, effected_at): (Option<OffsetDateTime>, Option<OffsetDateTime>) =
        sqlx::query_as(
            "SELECT g.revoked_at, e.effected_at FROM authority_grants g \
         LEFT JOIN administrative_effects e \
           ON e.operation->>'kind' = 'grant_revoke' \
          AND e.operation->>'grant_id' = g.grant_id \
          AND e.outcome->>'kind' = 'applied' \
        WHERE g.grant_id = $1",
        )
        .bind(&grant)
        .fetch_one(&pool)
        .await
        .expect("read the grant's instant beside its effect record");
    assert!(
        revoked_at.is_some(),
        "the revocation records WHEN it happened, not only that it did"
    );
    assert_eq!(
        revoked_at, effected_at,
        "and it is the same instant the effect record carries"
    );

    // THE WINDOW IS RESPECTED. The revocation just happened, so a one-day window
    // must not reach it — this arm comes first for the same reason the expired
    // one does: a deletion that passes alone proves only that the row can be
    // destroyed.
    let (status, held) = prune_inbox(&client, &server.base(), &human, &tenant, &role, 86_400).await;
    assert_eq!(status, 200, "the prune is admitted: {held}");
    assert_eq!(
        held["deleted"],
        json!(0),
        "a revocation from a moment ago is not a day old: {held}"
    );

    // ⛔ AND WITHOUT AN INSTANT IT IS RETAINED, whatever the window. This is the
    // state of a grant revoked before `migrations/0058` existed to date it — the
    // backfill has nothing to recover, so the row keeps the retention that every
    // revoked row had before this repair.
    sqlx::query("UPDATE authority_grants SET revoked_at = NULL WHERE grant_id = $1")
        .bind(&grant)
        .execute(&pool)
        .await
        .expect("simulate a revocation applied before the audit record existed");
    let (status, undatable) = prune_inbox(&client, &server.base(), &human, &tenant, &role, 0).await;
    assert_eq!(status, 200, "the prune is admitted: {undatable}");
    assert_eq!(
        undatable["deleted"],
        json!(0),
        "a revoked row with no recoverable instant survives even a zero-second \
         window — there is no clock to age it by: {undatable}"
    );
    assert_eq!(
        delivery_state(&pool, &role).await,
        "revoked",
        "and it is still inspectable, still reporting why it was never delivered"
    );

    // Restore the instant: inside the window it goes, attributed to its class.
    sqlx::query(
        "UPDATE authority_grants SET revoked_at = now() - interval '2 hours' WHERE grant_id = $1",
    )
    .bind(&grant)
    .execute(&pool)
    .await
    .expect("restore the instant, aged two hours");
    let (status, pruned) = prune_inbox(&client, &server.base(), &human, &tenant, &role, 60).await;
    assert_eq!(status, 200, "the prune is admitted: {pruned}");
    assert_eq!(pruned["deleted"], json!(1), "the row is removed: {pruned}");
    assert_eq!(
        pruned["deleted_revoked"],
        json!(1),
        "and the receipt attributes it to the REVOKED class: {pruned}"
    );
    assert_eq!(
        pruned["deleted_expired"],
        json!(0),
        "⛔ not to the expired one — the grant's own expiry is still a year away: {pruned}"
    );
    assert_eq!(
        pruned["deleted_delivered"],
        json!(0),
        "⛔ and the operator is not told a never-delivered command was delivered: {pruned}"
    );
}

/// `SIGNOFF-REPAIR.4.4.2` — end to end with the REAL node worker: a result the
/// server refuses is SETTLED against its reservation and the node LEARNS of the
/// refusal. The work is delivered and journaled, then the thread closes, then
/// the worker runs it: the provider completes, the node emits the result, the
/// fold refuses it (`invalid_transition`). The receipt used to say only
/// `accepted: true`, so the node kept a completed attempt and never knew.
#[tokio::test]
async fn a_refused_result_is_settled_and_the_node_journals_the_refusal() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;
    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite-refused",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-refused",
    )
    .await;

    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture("refused-result");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        key,
    )
    .await
    .expect("open node");
    node.reconcile()
        .await
        .expect("reconcile journals the delivery");
    let reservation: String = sqlx::query_scalar(
        "SELECT payload->'reservation'->>'reservation_id' FROM node_inbox WHERE node_id = $1",
    )
    .bind(&role)
    .fetch_one(&pool)
    .await
    .expect("the work item carries a reservation");

    // The thread closes while the work is held.
    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.close",
            "key-close-refused",
            json!({ "tenant_id": tenant, "reason": "time" }),
        ),
    )
    .await;
    assert_eq!(status, 200, "thread closes");

    let worker = reasonbraid_node::Worker::new(
        node.clone(),
        reasonbraid_adapter::FakeAdapter::new(
            vec![reasonbraid_adapter::ScriptStep::Complete { usage: None }],
            reasonbraid_adapter::StatusLookupSpec::Unsupported,
            reasonbraid_adapter::AdapterCapabilities {
                streaming: false,
                cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: false,
                tool_support: false,
                policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
            },
        ),
        reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        std::time::Duration::from_millis(50),
    );
    worker.tick().await.expect("the worker runs the held work");

    // The node LEARNED of the refusal, with its code.
    let refusals = node.journal().event_refusals().await.expect("refusals");
    assert_eq!(
        refusals.len(),
        1,
        "exactly one refused result: {refusals:?}"
    );
    let refusal: Value = serde_json::from_str(&refusals[0].2).expect("refusal JSON");
    assert_eq!(refusal["code"], json!("invalid_transition"), "{refusal}");

    // The attempt's wall-clock time is CHARGED to the reservation
    // (`SIGNOFF-REPAIR.4.4.6.1`): the node measures it and reports it, and the
    // settlement records it, so the ceiling's clock is spent like its tokens.
    let charged: Option<i64> = sqlx::query_scalar(
        "SELECT (usage->>'wall_clock_seconds')::bigint FROM budget_reservations \
         WHERE reservation_id = $1",
    )
    .bind(&reservation)
    .fetch_one(&pool)
    .await
    .expect("the reservation's usage");
    assert!(
        charged.is_some_and(|s| s >= 1),
        "the settlement charges the attempt's wall-clock seconds: {charged:?}"
    );

    // The reservation is SETTLED, not left to expire.
    let status: String =
        sqlx::query_scalar("SELECT status FROM budget_reservations WHERE reservation_id = $1")
            .bind(&reservation)
            .fetch_one(&pool)
            .await
            .expect("the reservation");
    assert_eq!(
        status, "settled",
        "the refused result settles its reservation"
    );
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert!(
        !events
            .iter()
            .any(|e| e["event_type"] == "thread.contribution_submitted"),
        "no contribution entered the closed thread"
    );

    // The OPERATOR sees it too (`SIGNOFF-REPAIR.4.4.2.1`): the row is `consumed`
    // (the agent's result came back, which is what the ladder records), and the
    // inspection names the refusal the fold stored, with its code.
    let (status, inspection) = get(
        &client,
        &server.base(),
        &format!("/v1/nodes/inbox?tenant_id={tenant}&node_id={role}"),
        &human,
    )
    .await;
    assert_eq!(status, 200, "{inspection}");
    let row = &inspection["rows"][0];
    assert_eq!(row["delivery_state"], "consumed", "{row}");
    assert_eq!(
        row["result_refusal"]["code"], "invalid_transition",
        "the inspection names the refusal: {row}"
    );
}

/// `SIGNOFF-REPAIR.4.4.8` — a completed, delivered work item is never
/// dead-lettered, from either side.
///
/// NODE: the ticks after its result was delivered send nothing (the retry gate
/// now calls a completed attempt SETTLED, not refused). SERVER: a dead-letter
/// report for a row whose result this node already delivered is a receipt with
/// no domain effect: the row stays `consumed` and unquarantined. Before the repair
/// the node reported *the attempt is terminal* one tick after success, the
/// server quarantined the row on it, and `node_inbox_state` (which ranks the
/// quarantine first) read every successful item `dead_lettered`.
#[tokio::test]
async fn a_completed_item_is_never_dead_lettered() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_tenant, _human, role, _thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-settled").await;

    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture("settled");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        key,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("reconcile");
    let worker = reasonbraid_node::Worker::new(
        node.clone(),
        reasonbraid_adapter::FakeAdapter::new(
            vec![reasonbraid_adapter::ScriptStep::Complete { usage: None }],
            reasonbraid_adapter::StatusLookupSpec::Unsupported,
            reasonbraid_adapter::AdapterCapabilities {
                streaming: false,
                cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: false,
                tool_support: false,
                policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
            },
        ),
        reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        std::time::Duration::from_millis(50),
    );
    // The first tick completes and delivers; the next two find it finished.
    for tick in 0..3 {
        worker
            .tick()
            .await
            .unwrap_or_else(|e| panic!("tick {tick}: {e}"));
    }
    let quarantine = |pool: PgPool, role: String| async move {
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT quarantine_reason FROM node_inbox WHERE node_id = $1",
        )
        .bind(role)
        .fetch_one(&pool)
        .await
        .expect("the row")
    };
    assert_eq!(
        quarantine(pool.clone(), role.clone()).await,
        None,
        "the node did not dead-letter its own finished work"
    );
    // `consumed`, found by the command the result names: a real node's
    // operation id is its own (`SIGNOFF-REPAIR.4.4.9`, which this control found).
    assert_eq!(delivery_state(&pool, &role).await, "consumed");

    // The server side, on its own: a dead-letter report for the consumed row.
    let item = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .next()
        .expect("the item");
    let operation_id = item.operation_id.expect("an operation");
    node.channel()
        .send_event(
            &reasonbraid_core::EventId::new().to_string(),
            &operation_id,
            &json!({
                "kind": "work_dead_lettered",
                "command_id": item.command_id,
                "reason": "the attempt is terminal",
            }),
        )
        .await
        .expect("the report is received");
    assert_eq!(
        quarantine(pool.clone(), role.clone()).await,
        None,
        "a row whose result was delivered is not quarantined by a later report"
    );
    assert_eq!(delivery_state(&pool, &role).await, "consumed");

    // An APPLIED result carries no refusal on the operator's inspection
    // (`SIGNOFF-REPAIR.4.4.2.1`): the field is present and null.
    let (status, inspection) = get(
        &client,
        &server.base(),
        &format!("/v1/nodes/inbox?tenant_id={_tenant}&node_id={role}"),
        &_human,
    )
    .await;
    assert_eq!(status, 200, "{inspection}");
    let row = &inspection["rows"][0];
    assert!(
        row.get("result_refusal").is_some_and(Value::is_null),
        "an applied result has no refusal: {row}"
    );
}

/// Read the HTTP response independently of a body write the server may cut short.
/// A send error alone is never evidence of a particular refusal status.
async fn post_json_status(addr: SocketAddr, body: Vec<u8>) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    let (mut reader, mut writer) = stream.into_split();
    let header = format!(
        "POST /v1/nodes/events HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    // Keep the write half outside this future: completing the write must not
    // shut down the connection before the response has been read.
    let outgoing = async {
        writer.write_all(header.as_bytes()).await?;
        writer.write_all(&body).await
    };
    let incoming = async move {
        let mut header = Vec::new();
        let mut buffer = [0; 256];
        while !header.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
            let count = reader.read(&mut buffer).await?;
            if count == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "response ended before its HTTP headers",
                ));
            }
            header.extend_from_slice(&buffer[..count]);
            if header.len() > 8192 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "response header exceeds the test bound",
                ));
            }
        }
        Ok(header)
    };
    tokio::pin!(outgoing, incoming);
    let (response, sent) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::select! {
            response = &mut incoming => (response, None),
            sent = &mut outgoing => ((&mut incoming).await, Some(sent)),
        }
    })
    .await
    .expect("the server answers within the outer test bound");
    let response = response.unwrap_or_else(|error| {
        panic!("HTTP response was not observed: {error}; write outcome: {sent:?}")
    });
    let header = std::str::from_utf8(&response).expect("HTTP response is text");
    let mut status = header
        .lines()
        .next()
        .expect("status line")
        .split_whitespace();
    assert_eq!(status.next(), Some("HTTP/1.1"), "{header}");
    status
        .next()
        .expect("status code")
        .parse()
        .expect("numeric HTTP status")
}

/// `SIGNOFF-REPAIR.4.4.10` — the largest result a node can produce is one the
/// control plane accepts, MEASURED rather than derived.
///
/// A result the control plane refused outright would be re-emitted by every
/// reconcile and refused again, so the node could never become schedulable. The
/// one refusal a well-formed node could meet is a body over the framework's
/// limit; `.4.4.6` bounded the output at `MAX_OUTPUT_BYTES` so that even the
/// worst JSON escaping (six bytes per byte: `\u0001`) fits. This sends exactly
/// that worst case and sees it accepted, then sends a body past the limit and
/// sees the refusal, so the limit the bound was derived from is shown to exist.
///
/// ⚠️ The worst case is U+0001, not U+0000. This control's first cut used
/// U+0000 and found a different refusal: PostgreSQL's `jsonb` cannot store the
/// NUL character, and the control plane answered `500 dependency_unavailable`,
/// a transient-looking answer to a permanent property of the input
/// (`SIGNOFF-REPAIR.4.4.10.1`).
#[tokio::test]
async fn the_largest_result_a_node_can_produce_is_accepted() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-largest").await;
    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture("largest");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        key,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("reconcile");
    let item = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .next()
        .expect("the item");
    let operation_id = item.operation_id.expect("an operation");
    let result_of = |content: String| {
        json!({
            "kind": "work_result",
            "command_id": item.command_id,
            "attempt_id": "patt_largest",
            "content": content,
            "usage": null,
        })
    };

    // The worst case the bound allows: every byte escapes to six.
    let worst = "\u{1}".repeat(reasonbraid_node::MAX_OUTPUT_BYTES);
    let receipt = node
        .channel()
        .send_event(
            &reasonbraid_core::EventId::new().to_string(),
            &operation_id,
            &result_of(worst.clone()),
        )
        .await
        .expect("the largest result a node can produce is received");
    assert!(receipt.accepted, "and recorded: {receipt:?}");

    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let contributions: Vec<_> = events
        .iter()
        .filter(|event| event["event_type"] == "thread.contribution_submitted")
        .collect();
    assert_eq!(
        contributions.len(),
        1,
        "transport acknowledgment must produce the actual contribution"
    );
    let content = contributions[0]["body"]["content"]
        .as_str()
        .expect("contribution content");
    assert_eq!(content.len(), worst.len(), "the whole bounded output lands");
    assert!(
        content.bytes().all(|byte| byte == 1),
        "content is unchanged"
    );

    // A small malformed frame reaches JSON validation instead of the body cap.
    assert_eq!(post_json_status(server.addr, b"{}".to_vec()).await, 422);

    // Past the limit, observe the real HTTP response while writing. The server
    // may close before the oversized write finishes; that write error alone
    // cannot prove the body limit or replace the expected 413 response.
    let past = "\u{1}".repeat(2 * reasonbraid_node::MAX_OUTPUT_BYTES);
    let oversized = serde_json::to_vec(&json!({ "payload": result_of(past) })).unwrap();
    assert_eq!(
        post_json_status(server.addr, oversized).await,
        413,
        "the body limit the output bound was derived from"
    );
}

/// `SIGNOFF-REPAIR.4.4.10.1` — input the store cannot hold is refused as the
/// CALLER's, permanently, and nothing of it is kept.
///
/// PostgreSQL holds no U+0000 in `jsonb` or `text`. Such input used to fail its
/// write and come back `500 dependency_unavailable`, which reads as a transient
/// outage: the node reconciled on it, re-emitted the same bytes, met the same
/// 500, and never became schedulable again (measured by `DOC-0154`). It is a
/// `400 unrepresentable_input` now, on the node channel and on the command API.
#[tokio::test]
async fn input_the_store_cannot_hold_is_refused_as_the_callers() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-nul").await;
    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture("nul");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        key,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("reconcile");
    let item = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .next()
        .expect("the item");

    // The node channel.
    let refused = node
        .channel()
        .send_event(
            &reasonbraid_core::EventId::new().to_string(),
            item.operation_id.as_deref().expect("an operation"),
            &json!({
                "kind": "work_result",
                "command_id": item.command_id,
                "attempt_id": "patt_nul",
                "content": "before\u{0}after",
                "usage": null,
            }),
        )
        .await;
    match refused {
        Err(reasonbraid_node::ChannelError::Server { status, code, .. }) => {
            assert_eq!(
                (status, code.as_str()),
                (400, "unrepresentable_input"),
                "a permanent refusal that names the input"
            );
        }
        other => panic!("expected a typed 400, got {other:?}"),
    }
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM node_events WHERE node_id = $1")
        .bind(&role)
        .fetch_one(&pool)
        .await
        .expect("count receipts");
    assert_eq!(receipts, 0, "nothing of the refused event was kept");

    // The same refusal from a `text` column (SQLSTATE 22021), not only `jsonb`
    // (22P05): a well-formed result under an operation id holding U+0000.
    let refused = node
        .channel()
        .send_event(
            &reasonbraid_core::EventId::new().to_string(),
            "op_\u{0}",
            &json!({ "kind": "ready" }),
        )
        .await;
    match refused {
        Err(reasonbraid_node::ChannelError::Server { status, code, .. }) => {
            assert_eq!((status, code.as_str()), (400, "unrepresentable_input"));
        }
        other => panic!("expected a typed 400 for the text column, got {other:?}"),
    }

    // And the line is drawn at the INPUT: a store that genuinely fails a clean
    // write is still the server's `500`, never the caller's permanent `400`. A
    // node reads the two oppositely, so conflating them either way strands it.
    sqlx::raw_sql(
        "CREATE FUNCTION rb_test_events_fault() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'injected store fault'; END $$; \
         CREATE TRIGGER rb_test_events_fault BEFORE INSERT ON node_events \
         FOR EACH ROW EXECUTE FUNCTION rb_test_events_fault()",
    )
    .execute(&pool)
    .await
    .expect("inject the fault");
    let faulted = node
        .channel()
        .send_event(
            &reasonbraid_core::EventId::new().to_string(),
            "op_clean",
            &json!({ "kind": "ready" }),
        )
        .await;
    sqlx::raw_sql(
        "DROP TRIGGER rb_test_events_fault ON node_events; DROP FUNCTION rb_test_events_fault()",
    )
    .execute(&pool)
    .await
    .expect("remove the fault");
    match faulted {
        Err(reasonbraid_node::ChannelError::Server { status, code, .. }) => {
            assert_eq!(
                (status, code.as_str()),
                (500, "dependency_unavailable"),
                "a store fault on clean input stays the server's"
            );
        }
        other => panic!("expected the store fault's 500, got {other:?}"),
    }

    // The command API.
    let (status, body) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.close",
            "key-nul-close",
            json!({ "tenant_id": tenant, "reason": "time\u{0}" }),
        ),
    )
    .await;
    assert_eq!(
        (status, body["code"].as_str()),
        (400, Some("unrepresentable_input")),
        "the command API refuses it the same way: {body}"
    );
}

/// `SIGNOFF-REPAIR.4.4.10.3` / `.4.4.10.3.1`, end to end: a provider whose
/// output holds U+0000 still gets its work into the thread, and the thread's
/// READERS can tell. The node replaces each NUL with U+FFFD and locates it in
/// `nul_positions`; the control plane, which could never store the NUL,
/// stores the contribution with those positions, and a U+FFFD the provider
/// itself emitted stays unmarked, so the original is recoverable exactly.
#[tokio::test]
async fn provider_output_holding_nul_lands_as_a_contribution() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "key-nul-output").await;
    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture("nul-output");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        key,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("reconcile");
    let worker = reasonbraid_node::Worker::new(
        node.clone(),
        reasonbraid_adapter::FakeAdapter::new(
            vec![
                reasonbraid_adapter::ScriptStep::EmitChunk {
                    chunk: "before\u{0}after\u{FFFD}".to_string(),
                },
                reasonbraid_adapter::ScriptStep::Complete { usage: None },
            ],
            reasonbraid_adapter::StatusLookupSpec::Unsupported,
            reasonbraid_adapter::AdapterCapabilities {
                streaming: false,
                cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: false,
                tool_support: false,
                policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
            },
        ),
        reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        std::time::Duration::from_millis(50),
    );
    worker.tick().await.expect("the tick");

    assert!(
        node.journal()
            .event_refusals()
            .await
            .expect("refusals")
            .is_empty(),
        "nothing was refused"
    );
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let contents: Vec<&str> = events
        .iter()
        .filter(|e| e["event_type"] == "thread.contribution_submitted")
        .filter_map(|e| e["body"]["content"].as_str())
        .collect();
    assert_eq!(
        contents,
        ["before\u{FFFD}after\u{FFFD}"],
        "the contribution landed, the NUL visible as U+FFFD"
    );
    let marked: Vec<&Value> = events
        .iter()
        .filter(|e| e["event_type"] == "thread.contribution_submitted")
        .map(|e| &e["body"]["nul_positions"])
        .collect();
    assert_eq!(
        marked,
        [&json!([[6, 1]])],
        "the contribution says where the NUL stood, and only there"
    );
}

/// A worker over `node` whose adapter plays `script`, with a local budget that
/// never binds, so every outcome below is the server's.
fn fake_worker(
    node: &reasonbraid_node::Node,
    script: Vec<reasonbraid_adapter::ScriptStep>,
) -> reasonbraid_node::Worker<reasonbraid_adapter::FakeAdapter> {
    reasonbraid_node::Worker::new(
        node.clone(),
        reasonbraid_adapter::FakeAdapter::new(
            script,
            reasonbraid_adapter::StatusLookupSpec::Unsupported,
            reasonbraid_adapter::AdapterCapabilities {
                streaming: false,
                cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: false,
                tool_support: false,
                policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
            },
        ),
        reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        std::time::Duration::from_millis(50),
    )
}

/// One work item whose provider response was LOST: the node journaled
/// `outcome_unknown`, then on its next tick refused to retry without
/// authorization and dead-lettered the item as `retry_requires_authorization`.
struct UnknownOutcome {
    tenant: String,
    human: String,
    role: String,
    thread: String,
    command_id: String,
    /// The reservation the dispatch made, which the lost call may have consumed.
    original_reservation: String,
    node: reasonbraid_node::Node,
    _fixture: Fixture,
}

async fn lose_one_response(
    client: &reqwest::Client,
    server: &TestServer,
    pool: &PgPool,
    key: &str,
) -> UnknownOutcome {
    let (tenant, human, role, thread, cert_hex, key_hex) =
        dispatch_one_work_item(client, &server.base(), key).await;
    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let signing = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture(key);
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        signing,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("reconcile");

    let losing = fake_worker(&node, vec![reasonbraid_adapter::ScriptStep::LoseResponse]);
    losing
        .tick()
        .await
        .expect("the unknown outcome is journaled");
    losing.tick().await.expect("the refusal is reported");
    let (command_id, original_reservation, reason): (String, String, Option<String>) =
        sqlx::query_as(
            "SELECT command_id, payload->'reservation'->>'reservation_id', quarantine_reason \
             FROM node_inbox WHERE node_id = $1",
        )
        .bind(&role)
        .fetch_one(pool)
        .await
        .expect("the row");
    assert_eq!(
        reason.as_deref(),
        Some("dead-lettered: retry_requires_authorization"),
        "the node asked for the authorization"
    );
    UnknownOutcome {
        tenant,
        human,
        role,
        thread,
        command_id,
        original_reservation,
        node,
        _fixture: fixture,
    }
}

/// `SIGNOFF-REPAIR.4.4.7.2.2` — an operator authorizes the POSSIBLE-DUPLICATE
/// re-run of work whose outcome is unknown (§11.3's third policy; §14.6's only
/// sanctioned retry of `outcome_unknown`).
///
/// The node lost the response, recorded `outcome_unknown`, and on its next tick
/// refused to retry without authorization, dead-lettering the item as
/// `retry_requires_authorization`. The operator replays THAT row with the
/// authorization and a reason: the row carries a FRESH reservation (the original
/// stays held, since the lost attempt may have consumed it) and the flag, and the
/// node re-runs it to a contribution. Before this leaf no verb could re-run it.
#[tokio::test]
async fn a_possible_duplicate_replay_re_runs_an_unknown_outcome() {
    retry_results_keep_their_own_holds(false).await;
    retry_results_keep_their_own_holds(true).await;
}

// R0770 current controls; native execution is scheduled in the later batch.
async fn retry_results_keep_their_own_holds(old_result_first: bool) {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let UnknownOutcome {
        tenant,
        human,
        role,
        thread,
        command_id,
        original_reservation,
        node,
        _fixture,
    } = lose_one_response(&client, &server, &pool, "possible-duplicate").await;

    let old_payload: Value =
        sqlx::query_scalar("SELECT payload FROM node_inbox WHERE node_id=$1 AND command_id=$2")
            .bind(&role)
            .bind(&command_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    // THE authorized replay.
    let response = client
        .post(format!("{}/v1/nodes/replay", server.base()))
        .header(PRINCIPAL_HEADER, &human)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": role,
            "command_id": command_id,
            "allow_possible_duplicate": true,
            "reason": "the provider's own records show no charge for the lost call",
        }))
        .send()
        .await
        .expect("the replay request");
    let status = response.status().as_u16();
    let receipt = response
        .headers()
        .get("x-reasonbraid-authorization")
        .expect("the retry admission receipt")
        .to_str()
        .unwrap()
        .to_owned();
    let body: Value = response.json().await.expect("json");
    assert_eq!(status, 200, "the authorized replay succeeds: {body}");
    let fresh = body["reservation_id"]
        .as_str()
        .expect("a fresh reservation")
        .to_string();
    assert_ne!(
        fresh, original_reservation,
        "a NEW reservation pays for the possible duplicate"
    );
    let retry_command = body["command_id"].as_str().unwrap().to_string();
    assert_ne!(
        retry_command, command_id,
        "a new physical command owns the new hold"
    );
    let (retained_payload, successor): (Value, Option<String>) = sqlx::query_as(
        "SELECT payload, superseded_by_command_id FROM node_inbox WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role).bind(&command_id).fetch_one(&pool).await.unwrap();
    assert_eq!(retained_payload, old_payload);
    assert_eq!(successor.as_deref(), Some(retry_command.as_str()));
    let (flag, carried, decided_at): (Option<bool>, String, time::OffsetDateTime) = sqlx::query_as(
        "SELECT (payload->>'allow_possible_duplicate')::boolean, \
                payload->'reservation'->>'reservation_id', decided_at \
         FROM node_inbox WHERE node_id = $1 AND command_id = $2",
    )
    .bind(&role)
    .bind(&retry_command)
    .fetch_one(&pool)
    .await
    .expect("the retry row");
    assert_eq!((flag, carried.as_str()), (Some(true), fresh.as_str()));
    let admission = reasonbraid_server::load_authorization_record(&pool, &receipt)
        .await
        .unwrap()
        .expect("the retry admission");
    let effect = reasonbraid_server::load_tenant_administrative_effect(
        &pool,
        tenant.parse().unwrap(),
        receipt.parse().unwrap(),
    )
    .await
    .unwrap()
    .expect("the retry effect");
    assert_eq!(effect.effected_at, admission.decided_at);
    assert_eq!(
        decided_at.unix_timestamp_nanos(),
        effect.effected_at.unix_nanoseconds()
    );
    assert_eq!(body["replayed_at"], effect.effected_at.to_rfc3339());
    let held: String =
        sqlx::query_scalar("SELECT status FROM budget_reservations WHERE reservation_id = $1")
            .bind(&original_reservation)
            .fetch_one(&pool)
            .await
            .expect("the original reservation");
    assert_eq!(held, "active", "the lost attempt's reservation stays held");

    // A delayed valid receipt names only its original physical command. The
    // server must select that command's hold, regardless of which answer arrives first.
    let old_result = work_result(&command_id, "delayed original answer", "old-attempt");
    let old_operation = node
        .journal()
        .ensure_operation(&command_id, UtcTimestamp::now())
        .await
        .unwrap()
        .operation_id;
    if old_result_first {
        node.emit_event(
            &old_operation,
            &reasonbraid_core::EventId::new().to_string(),
            &old_result,
        )
        .await
        .unwrap();
        let new_status: String =
            sqlx::query_scalar("SELECT status FROM budget_reservations WHERE reservation_id=$1")
                .bind(&fresh)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            new_status, "active",
            "the old receipt cannot settle the new hold"
        );
    }
    // The node re-runs it.
    let completing = fake_worker(
        &node,
        vec![reasonbraid_adapter::ScriptStep::Complete { usage: None }],
    );
    completing.tick().await.expect("the re-run");
    if !old_result_first {
        node.emit_event(
            &old_operation,
            &reasonbraid_core::EventId::new().to_string(),
            &old_result,
        )
        .await
        .unwrap();
    }
    let old_ledger: (String, Value) =
        sqlx::query_as("SELECT status, usage FROM budget_reservations WHERE reservation_id=$1")
            .bind(&original_reservation)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(old_ledger.0, "settled");
    assert_eq!(old_ledger.1["input_tokens"], 41);
    assert_eq!(old_ledger.1["output_tokens"], 17);
    let fresh_ledger: (String, Value) =
        sqlx::query_as("SELECT status, usage FROM budget_reservations WHERE reservation_id=$1")
            .bind(&fresh)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        fresh_ledger.0, "settled",
        "a refused second answer still pays its own attempt"
    );
    node.emit_event(
        &old_operation,
        &reasonbraid_core::EventId::new().to_string(),
        &old_result,
    )
    .await
    .unwrap();
    let unchanged: (String, Value) =
        sqlx::query_as("SELECT status, usage FROM budget_reservations WHERE reservation_id=$1")
            .bind(&fresh)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        unchanged, fresh_ledger,
        "old redelivery cannot rewrite the successor's usage"
    );
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert_eq!(
        events
            .iter()
            .filter(|e| e["event_type"] == "thread.contribution_submitted")
            .count(),
        1,
        "the logical work produced exactly one contribution in either receipt order"
    );

    let plain = client
        .post(format!("{}/v1/nodes/replay", server.base()))
        .header(PRINCIPAL_HEADER, &human)
        .json(&json!({"tenant_id":tenant,"node_id":role,"command_id":command_id}))
        .send()
        .await
        .unwrap();
    assert_eq!(
        plain.status().as_u16(),
        409,
        "a superseded parent never re-runs"
    );

    // The authorization attaches to nothing else: this row is no longer
    // quarantined for want of it.
    let response = client
        .post(format!("{}/v1/nodes/replay", server.base()))
        .header(PRINCIPAL_HEADER, &human)
        .json(&json!({
            "tenant_id": tenant,
            "node_id": role,
            "command_id": command_id,
            "allow_possible_duplicate": true,
            "reason": "again",
        }))
        .send()
        .await
        .expect("the second request");
    assert_eq!(
        response.status().as_u16(),
        409,
        "only a row awaiting the authorization takes it"
    );
}

/// `SIGNOFF-REPAIR.4.5.1` — the hold of an attempt whose outcome is UNKNOWN
/// stays counted past its ten-minute window (§14.6: *cancellation releases only
/// amounts not potentially consumed*).
///
/// The lost call may have been charged, and no result will ever settle its
/// reservation. The ledger counted an `active` hold only while `expires_at` was
/// ahead, so ten minutes after dispatch the allowance was lent again, and a
/// possible-duplicate re-run fitted under a ceiling that had room for only one
/// call. The window is aged in the store rather than waited out.
#[tokio::test]
async fn an_unknown_outcome_keeps_its_hold_past_its_window() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let lost = lose_one_response(&client, &server, &pool, "uncertain-hold").await;

    let (status, ledger) = get(
        &client,
        &server.base(),
        &format!(
            "/v1/threads/{}/budget?tenant_id={}",
            lost.thread, lost.tenant
        ),
        &lost.human,
    )
    .await;
    assert_eq!(status, 200);
    let held = ledger["reservations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["reservation_id"] == lost.original_reservation)
        .expect("the original reservation");
    let stored: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT outcome_unknown_at FROM budget_reservations WHERE reservation_id = $1",
    )
    .bind(&lost.original_reservation)
    .fetch_one(&pool)
    .await
    .expect("the stored unknown outcome date");
    let stored =
        UtcTimestamp::from_unix_parts(stored.unix_timestamp(), stored.nanosecond()).unwrap();
    assert_eq!(held["outcome_unknown_at"], json!(stored.to_rfc3339()));

    // The ceiling has room for exactly ONE call: the lost one.
    sqlx::query(
        "UPDATE budget_ceilings SET dimensions = jsonb_set(dimensions, '{calls}', '1') \
         WHERE thread_id = $1",
    )
    .bind(&lost.thread)
    .execute(&pool)
    .await
    .expect("the ceiling narrowed");
    // Ten minutes pass.
    sqlx::query(
        "UPDATE budget_reservations SET expires_at = now() - interval '1 second' \
         WHERE reservation_id = $1",
    )
    .bind(&lost.original_reservation)
    .execute(&pool)
    .await
    .expect("the window aged");

    let (status, usage) = get(
        &client,
        &server.base(),
        &format!("/v1/admin/usage?tenant_id={}", lost.tenant),
        &lost.human,
    )
    .await;
    assert_eq!(status, 200, "the usage surface answers: {usage}");
    assert_eq!(
        usage["aggregate"]["held"]["calls"],
        json!(1),
        "the lost call's hold is still counted: {usage}"
    );

    // The admission that would re-lend it: a possible duplicate needs a call
    // of its own, and the ceiling's only call is the lost one's.
    let response = client
        .post(format!("{}/v1/nodes/replay", server.base()))
        .header(PRINCIPAL_HEADER, &lost.human)
        .json(&json!({
            "tenant_id": lost.tenant,
            "node_id": lost.role,
            "command_id": lost.command_id,
            "allow_possible_duplicate": true,
            "reason": "the provider's records are silent on the lost call",
        }))
        .send()
        .await
        .expect("the replay request");
    let status = response.status().as_u16();
    let body: Value = response.json().await.expect("json");
    assert_eq!(
        (status, body["code"].as_str()),
        (409, Some("budget_unavailable")),
        "the ceiling has no room while the lost call may have used it: {body}"
    );

    // The spend breaker reads the same rule: with the ceiling wide again and
    // the breaker armed at one call, the possible duplicate's call fits only if
    // the lost call is NOT counted, so the trip is the lost call's. Every
    // dimension is metered because an unmetered one refuses by itself
    // (`BudgetDimensions::covers` fails closed; `SIGNOFF-REPAIR.4.5.6`).
    sqlx::query(
        "UPDATE budget_ceilings SET dimensions = jsonb_set(dimensions, '{calls}', '100') \
         WHERE thread_id = $1",
    )
    .bind(&lost.thread)
    .execute(&pool)
    .await
    .expect("the ceiling widened");
    sqlx::query("INSERT INTO spend_breakers (tenant_id, threshold) VALUES ($1, $2)")
        .bind(&lost.tenant)
        .bind(json!({
            "calls": 1,
            "input_tokens": 1_000_000,
            "output_tokens": 1_000_000,
            "wall_clock_seconds": 1_000_000,
        }))
        .execute(&pool)
        .await
        .expect("the breaker armed");
    let response = client
        .post(format!("{}/v1/nodes/replay", server.base()))
        .header(PRINCIPAL_HEADER, &lost.human)
        .json(&json!({
            "tenant_id": lost.tenant,
            "node_id": lost.role,
            "command_id": lost.command_id,
            "allow_possible_duplicate": true,
            "reason": "the provider's records are silent on the lost call",
        }))
        .send()
        .await
        .expect("the second replay request");
    let status = response.status().as_u16();
    let body: Value = response.json().await.expect("json");
    assert_eq!(status, 409, "the breaker refuses: {body}");
    assert!(
        body["message"]
            .as_str()
            .is_some_and(|m| m.contains("circuit breaker")),
        "the refusal is the breaker's, which counted the lost call: {body}"
    );
}

/// `SIGNOFF-REPAIR.4.5.4` — a node cannot settle a reservation that is not its
/// work item's, even by naming it.
///
/// Current readers refuse a node-supplied `reservation_id`; retired channel6
/// cannot bypass that rule. A corrected result selects the SERVER's inbox hold.
/// Here node A first names tenant B's reservation, then corrects its report with
/// usage far above the hold. B's hold must stay unchanged throughout, and only
/// the corrected report may settle A's own hold with its reported usage.
#[tokio::test]
async fn a_node_cannot_settle_a_foreign_reservation_by_naming_it() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (_tenant_a, _human_a, role_a, _thread_a, cert_a, key_a) =
        dispatch_one_work_item(&client, &server.base(), "key-own").await;
    let (tenant_b, _human_b, role_b, _thread_b, _cert_b, _key_b) =
        dispatch_one_work_item(&client, &server.base(), "key-foreign").await;
    let reservation_of = |role: String| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT payload->'reservation'->>'reservation_id' FROM node_inbox \
                 WHERE node_id = $1",
            )
            .bind(role)
            .fetch_one(&pool)
            .await
            .expect("the work item's reservation")
        }
    };
    let own = reservation_of(role_a.clone()).await;
    let foreign = reservation_of(role_b.clone()).await;
    assert_ne!(own, foreign, "two work items, two reservations");
    let foreign_tenant: String =
        sqlx::query_scalar("SELECT tenant_id FROM budget_reservations WHERE reservation_id = $1")
            .bind(&foreign)
            .fetch_one(&pool)
            .await
            .expect("the foreign reservation");
    assert_eq!(foreign_tenant, tenant_b, "the foreign hold is tenant B's");

    let (view, token, epoch) = handshake(&client, &server.base(), &role_a, &cert_a, &key_a).await;
    let command_id = view["replay"][0]["command_id"]
        .as_str()
        .expect("A's work item")
        .to_string();
    let mut result = work_result(
        &command_id,
        "an answer whose result names someone else's hold",
        "att_00000000-0000-7000-8000-000000000454",
    );
    result["reservation_id"] = json!(foreign);
    result["usage"] = json!({ "input_tokens": 1_000_000, "output_tokens": 1_000_000 });
    let (status, refused) = submit_event(
        &client,
        &server.base(),
        &role_a,
        &token,
        epoch,
        "evt_00000000-0000-7000-8000-000000000453",
        "op_00000000-0000-7000-8000-000000000453",
        &result,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(refused["refused"]["code"], "invalid_command");

    let settled = |id: String| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (String, Option<Value>)>(
                "SELECT status, usage FROM budget_reservations WHERE reservation_id = $1",
            )
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("the reservation")
        }
    };
    assert_eq!(settled(own.clone()).await, ("active".into(), None));
    assert_eq!(settled(foreign.clone()).await, ("active".into(), None));

    let (status, retired) = submit_event_at_version(
        &client,
        &server.base(),
        &role_a,
        &token,
        epoch,
        "evt_00000000-0000-7000-8000-000000000454",
        "op_00000000-0000-7000-8000-000000000454",
        &result,
        6,
    )
    .await;
    assert_eq!(
        status, 400,
        "retired versions cannot restore legacy reads: {retired}"
    );
    assert_eq!(retired["code"], "protocol_incompatible");
    assert_eq!(settled(own.clone()).await, ("active".into(), None));
    assert_eq!(settled(foreign.clone()).await, ("active".into(), None));

    result.as_object_mut().unwrap().remove("reservation_id");
    let (status, receipt) = submit_event_at_version(
        &client,
        &server.base(),
        &role_a,
        &token,
        epoch,
        "evt_00000000-0000-7000-8000-000000000455",
        "op_00000000-0000-7000-8000-000000000455",
        &result,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "the corrected result is received: {receipt}");
    assert!(receipt["refused"].is_null(), "{receipt}");
    let (foreign_status, foreign_usage) = settled(foreign).await;
    assert_eq!(
        (foreign_status.as_str(), foreign_usage),
        ("active", None),
        "tenant B's hold is untouched by A's result"
    );
    let (own_status, own_usage) = settled(own).await;
    assert_eq!(own_status, "settled", "A's own hold settles");
    assert_eq!(
        own_usage.as_ref().map(|u| &u["input_tokens"]),
        Some(&json!(1_000_000)),
        "with A's reported usage: {own_usage:?}"
    );
}

/// `SIGNOFF-REPAIR.11.62` — a completed attempt whose usage leaves a held
/// dimension unknown settles that dimension at the hold, the rule the product
/// already applies to *"completed, by an amount nobody measured"* (an
/// operator's verdict). The fold read each count with `as_u64()`, so a missing
/// count, or a negative one, settled as `None`, and the ceiling's held sum adds
/// nothing for `None`: the whole token hold went back to the pool, and a thread
/// whose provider reports no usage never ran out of tokens. Both real adapters
/// report no counts when a receipt has no usage block.
#[tokio::test]
async fn an_unknown_count_settles_at_the_hold_never_as_nothing_spent() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    for (n, key, usage, why) in [
        (
            "462",
            "key-no-counts",
            json!({ "wall_clock_seconds": 2 }),
            "a receipt with no token counts",
        ),
        (
            "463",
            "key-negative-count",
            json!({ "input_tokens": -5, "output_tokens": 7, "wall_clock_seconds": 2 }),
            "a negative input count beside a known output count",
        ),
    ] {
        let (_tenant, _human, role, _thread, cert, key_pem) =
            dispatch_one_work_item(&client, &server.base(), key).await;
        let reservation: String = sqlx::query_scalar(
            "SELECT payload->'reservation'->>'reservation_id' FROM node_inbox WHERE node_id = $1",
        )
        .bind(&role)
        .fetch_one(&pool)
        .await
        .expect("the work item's reservation");
        let held: Value = sqlx::query_scalar(
            "SELECT dimensions FROM budget_reservations WHERE reservation_id = $1",
        )
        .bind(&reservation)
        .fetch_one(&pool)
        .await
        .expect("the hold");
        assert!(
            held["input_tokens"].as_u64().is_some() && held["output_tokens"].as_u64().is_some(),
            "the hold meters both token dimensions, or this control measures nothing: {held}"
        );
        let (view, token, epoch) = handshake(&client, &server.base(), &role, &cert, &key_pem).await;
        let command_id = view["replay"][0]["command_id"]
            .as_str()
            .expect("the work item")
            .to_string();
        let mut result = work_result(
            &command_id,
            "an answer whose receipt carries no usable token count",
            &format!("att_00000000-0000-7000-8000-000000000{n}"),
        );
        result["usage"] = usage.clone();
        let (status, receipt) = submit_event(
            &client,
            &server.base(),
            &role,
            &token,
            epoch,
            &format!("evt_00000000-0000-7000-8000-000000000{n}"),
            &format!("op_00000000-0000-7000-8000-000000000{n}"),
            &result,
        )
        .await;
        assert_eq!(status, 200, "{why}: the result is received: {receipt}");
        let (settled_status, settled): (String, Option<Value>) = sqlx::query_as(
            "SELECT status, usage FROM budget_reservations WHERE reservation_id = $1",
        )
        .bind(&reservation)
        .fetch_one(&pool)
        .await
        .expect("the reservation");
        assert_eq!(settled_status, "settled", "{why}");
        let settled = settled.expect("a settled hold records its usage");
        assert_eq!(
            settled["input_tokens"], held["input_tokens"],
            "{why}: an unknown input count is charged at the hold: {settled}"
        );
        let expected_output = if usage["output_tokens"].is_u64() {
            usage["output_tokens"].clone()
        } else {
            held["output_tokens"].clone()
        };
        assert_eq!(
            settled["output_tokens"], expected_output,
            "{why}: a known count is charged as reported, an unknown one at the hold: {settled}"
        );
    }
}

/// `SIGNOFF-REPAIR.4.4.10.3.1` — `nul_positions` is a CLAIM about the content,
/// validated by the server for any author, node or human: canonical runs
/// (ordered, non-empty, non-adjacent), in bounds, and covering only U+FFFD. A
/// valid claim is stored on the contribution; every other shape is the
/// caller's `400 invalid_command`, so a reader can trust that a marked scalar
/// really was a NUL replaced, never text the author chose to disown.
#[tokio::test]
async fn nul_positions_are_validated_and_carried_for_any_author() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, _role, thread, _cert, _key) =
        dispatch_one_work_item(&client, &server.base(), "key-nul-claims").await;
    let contribute = |key: &str, content: &str, positions: Value| {
        envelope(
            "thread.contribute",
            key,
            json!({ "tenant_id": tenant, "content": content, "nul_positions": positions }),
        )
    };
    let path = format!("/v1/threads/{thread}/commands");

    for (key, content, positions, why) in [
        (
            "nul-off",
            "a\u{FFFD}b",
            json!([[0, 1]]),
            "a run over a scalar that is not U+FFFD",
        ),
        (
            "nul-oob",
            "a\u{FFFD}b",
            json!([[3, 1]]),
            "a run past the end",
        ),
        ("nul-empty", "a\u{FFFD}b", json!([[1, 0]]), "an empty run"),
        (
            "nul-adjacent",
            "a\u{FFFD}\u{FFFD}b",
            json!([[1, 1], [2, 1]]),
            "two runs that are one",
        ),
        (
            "nul-order",
            "\u{FFFD}a\u{FFFD}",
            json!([[2, 1], [0, 1]]),
            "runs out of order",
        ),
        (
            "nul-shape",
            "a\u{FFFD}b",
            json!([[1]]),
            "a run that is not [start, len]",
        ),
    ] {
        let (status, body) = command(
            &client,
            &server.base(),
            &path,
            &human,
            &contribute(key, content, positions),
        )
        .await;
        assert_eq!(
            (status, body["code"].as_str()),
            (400, Some("invalid_command")),
            "{why} is refused: {body}"
        );
    }

    let (status, body) = command(
        &client,
        &server.base(),
        &path,
        &human,
        &contribute("nul-valid", "a\u{FFFD}\u{FFFD}b\u{FFFD}", json!([[1, 2]])),
    )
    .await;
    assert_eq!(status, 200, "a true claim is accepted: {body}");
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    let stored: Vec<&Value> = events
        .iter()
        .filter(|e| e["event_type"] == "thread.contribution_submitted")
        .map(|e| &e["body"]["nul_positions"])
        .collect();
    assert_eq!(
        stored,
        [&json!([[1, 2]])],
        "only the valid claim landed, carried as sent; the last U+FFFD is the author's own"
    );
}

/// `SIGNOFF-REPAIR.4.5.1.1` — an operator's verdict on an unknown outcome
/// finally settles its hold. Since `.4.5.1` the hold of a lost response is
/// counted past its window, and nothing ever released it: a verdict closed the
/// register row and left the allowance counted for good. When preparing the
/// verdict directive, the server releases the attempt's hold on `failed_known`
/// or settles it at its full dimensions on `completed`.
/// A lost handshake reply leaves the journal ambiguous and the settlement intact.
#[tokio::test]
async fn an_operator_verdict_releases_or_charges_the_unknown_outcomes_hold() {
    use reasonbraid_node::{AmbiguousAttempt, Directive, HandshakeRequest};

    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();

    for (verdict, status, usage_calls) in [
        ("failed_known", "released", None),
        ("completed", "settled", Some(1)),
    ] {
        let lost = lose_one_response(&client, &server, &pool, &format!("verdict-{verdict}")).await;
        let stamped: Option<OffsetDateTime> = sqlx::query_scalar(
            "SELECT outcome_unknown_at FROM budget_reservations WHERE reservation_id = $1",
        )
        .bind(&lost.original_reservation)
        .fetch_one(&pool)
        .await
        .expect("the hold");
        assert!(
            stamped.is_some(),
            "the lost call's hold is held past its window"
        );

        // The node reports the ambiguous attempt; the operator rules on it.
        lost.node.reconcile().await.expect("the report");
        let attempt = lost
            .node
            .journal()
            .ambiguous_attempts()
            .await
            .expect("attempts");
        assert_eq!(attempt.len(), 1, "one attempt is ambiguous");
        let attempt = &attempt[0];
        let request = HandshakeRequest {
            channel_version: reasonbraid_node::CHANNEL_VERSION,
            node_id: lost.role.clone(),
            last_acked_cursor: lost.node.journal().last_acked_cursor().await.unwrap(),
            pending_operations: lost.node.journal().pending_operations().await.unwrap(),
            ambiguous_attempts: vec![AmbiguousAttempt {
                attempt_id: attempt.attempt_id.clone(),
                operation_id: attempt.operation_id.clone(),
            }],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        };
        let reason = "the provider's billing export settles it";
        let response = client
            .post(format!(
                "{}/v1/admin/nodes/ambiguous-attempts/adjudicate",
                server.base()
            ))
            .header(PRINCIPAL_HEADER, &lost.human)
            .json(&json!({
                "tenant_id": lost.tenant,
                "node_id": lost.role,
                "attempt_id": attempt.attempt_id,
                "verdict": verdict,
                "reason": reason,
            }))
            .send()
            .await
            .expect("the verdict");
        let recorded = response.status().as_u16();
        let admission = response
            .headers()
            .get("x-reasonbraid-authorization")
            .expect("the verdict admission")
            .to_str()
            .unwrap()
            .to_owned();
        let body: Value = response.json().await.expect("json");
        assert_eq!(recorded, 200, "the verdict is recorded: {body}");
        let evidence = format!("operator adjudication {admission}: {reason}");
        let expected = Directive::Adjudicated {
            attempt_id: attempt.attempt_id.clone(),
            terminal: verdict.to_owned(),
            evidence: evidence.clone(),
        };
        let still: (String, Option<time::OffsetDateTime>) = sqlx::query_as(
            "SELECT status, settled_at FROM budget_reservations WHERE reservation_id = $1",
        )
        .bind(&lost.original_reservation)
        .fetch_one(&pool)
        .await
        .expect("the hold");
        assert_eq!(
            still,
            ("active".to_string(), None),
            "recording the verdict leaves the hold active until the adjudicating handshake"
        );

        // Stop at the signed channel exchange so the server commits its answer
        // and the node never applies that reply to the journal.
        let before = UtcTimestamp::now().unix_nanoseconds().div_euclid(1_000) * 1_000;
        let discarded = lost.node.channel().handshake(&request).await.unwrap();
        assert_eq!(
            discarded.directives.as_slice(),
            std::slice::from_ref(&expected)
        );
        drop(discarded);
        assert_eq!(
            lost.node
                .journal()
                .ambiguous_attempts()
                .await
                .unwrap()
                .len(),
            1
        );
        let after = UtcTimestamp::now().unix_nanoseconds();
        let hold = async || {
            sqlx::query_as::<_, (String, Option<Value>, OffsetDateTime)>(
                "SELECT status, usage, settled_at FROM budget_reservations WHERE reservation_id = $1",
            )
            .bind(&lost.original_reservation)
            .fetch_one(&pool)
            .await
            .expect("the hold")
        };
        let register = async || {
            sqlx::query_scalar::<_, Value>(
                "SELECT to_jsonb(a) FROM node_ambiguous_attempts a WHERE node_id = $1 AND attempt_id = $2",
            )
            .bind(&lost.role)
            .bind(&attempt.attempt_id)
            .fetch_one(&pool)
            .await
            .expect("the attempt register")
        };
        let settled = hold().await;
        let (state, usage, settled_at) = &settled;
        assert_eq!(state, status, "{verdict} settles the hold as {status}");
        assert!((before..=after).contains(&settled_at.unix_timestamp_nanos()));
        assert_eq!(settled_at.nanosecond() % 1_000, 0);
        assert_eq!(
            usage.as_ref().map(|u| u["calls"].clone()),
            usage_calls.map(|c: u64| json!(c)),
            "{verdict}: a charge is the full hold, a release charges nothing: {usage:?}"
        );
        let closed = register().await;
        assert_eq!(closed["closure"], "adjudicated");
        assert_eq!(closed["closure_evidence"], evidence);

        let repeated = lost.node.channel().handshake(&request).await.unwrap();
        assert_eq!(
            repeated.directives,
            [expected],
            "redeliver verdict for {verdict}"
        );
        assert_eq!(register().await, closed, "redelivery preserves the closure");
        assert_eq!(hold().await, settled, "redelivery preserves the settlement");

        let mut other_operation = request.clone();
        other_operation.ambiguous_attempts[0].operation_id = "other-operation".to_owned();
        let other = lost
            .node
            .channel()
            .handshake(&other_operation)
            .await
            .unwrap();
        assert!(matches!(
            other.directives.as_slice(),
            [Directive::NeedsAdjudication { attempt_id, .. }] if attempt_id == &attempt.attempt_id
        ));
        assert_eq!(
            register().await,
            closed,
            "another operation cannot rebind the attempt"
        );

        lost.node
            .reconcile()
            .await
            .expect("the redelivered verdict is applied");
        assert!(lost
            .node
            .journal()
            .ambiguous_attempts()
            .await
            .unwrap()
            .is_empty());
        let local = lost
            .node
            .journal()
            .attempts_for_operation(&attempt.operation_id)
            .await
            .unwrap();
        assert_eq!(local[0].status, verdict);
        let local_evidence: Value =
            serde_json::from_str(local[0].evidence.as_deref().unwrap()).unwrap();
        assert_eq!(local_evidence, json!({"adjudication": evidence}));
        assert_eq!(register().await, closed);
        assert_eq!(hold().await, settled);
    }
}

/// `PHASE-8.6.5.2`: a work report is read through the published type. One the
/// type cannot read — an unknown field on a result, a dead letter with no
/// reason — is refused in its receipt and changes NOTHING else: no
/// contribution, no settlement, no quarantine. A corrected report under a new
/// event id then folds. Both served strict readers refuse all four formerly
/// ignored legacy fields without consuming the command or its hold.
#[tokio::test]
async fn an_unreadable_report_is_refused_in_its_receipt_and_changes_nothing() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) = bootstrap(&client, &server.base()).await;
    let (status, _) = command(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/commands"),
        &human,
        &envelope(
            "thread.invite",
            "key-invite",
            json!({ "tenant_id": tenant, "agent_role": role }),
        ),
    )
    .await;
    assert_eq!(status, 200, "invite succeeds");
    accept_invitation(
        &client,
        &server.base(),
        &role,
        &thread,
        &tenant,
        "key-accept-typed",
    )
    .await;
    let (handshake, token, epoch) =
        handshake(&client, &server.base(), &role, &cert_hex, &key_hex).await;
    let work = handshake["replay"][0].clone();
    let command_id = work["command_id"].as_str().unwrap().to_string();
    let reservation_id = work["payload"]["reservation"]["reservation_id"]
        .as_str()
        .unwrap()
        .to_string();
    let reservation_status = || async {
        sqlx::query_scalar::<_, String>(
            "SELECT status FROM budget_reservations WHERE reservation_id = $1",
        )
        .bind(&reservation_id)
        .fetch_one(&pool)
        .await
        .expect("the reservation")
    };
    let contributions = || async {
        thread_events(&client, &server.base(), &thread, &tenant, &human)
            .await
            .iter()
            .filter(|e| e["event_type"] == "thread.contribution_submitted")
            .count()
    };

    let ack = client
        .post(format!("{}/v1/nodes/ack", server.base()))
        .json(&json!({
            "channel_version":CHANNEL_VERSION, "node_id":role, "fencing_token":token,
            "lease_epoch":epoch, "ack_cursor":work["cursor"],
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 200);
    assert_eq!(delivery_state(&pool, &role).await, "transport_received");
    let in_flight = || async {
        sqlx::query_scalar::<_, i64>("SELECT in_flight FROM node_presence WHERE node_id=$1")
            .bind(&role)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    assert_eq!(in_flight().await, 1);

    let unreadable = json!({
        "kind": "work_result", "command_id": command_id, "content": "an answer",
        "usage": { "input_tokens": 41, "output_tokens": 17 }, "colour": "red",
    });
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_00000000-0000-7000-8000-0000000000a1",
        "op_00000000-0000-7000-8000-0000000000a1",
        &unreadable,
    )
    .await;
    assert_eq!(status, 200, "the event is received: {receipt}");
    assert_eq!(receipt["accepted"], json!(true), "{receipt}");
    assert_eq!(receipt["refused"]["code"], "invalid_command", "{receipt}");
    assert!(
        receipt["refused"]["message"]
            .as_str()
            .unwrap()
            .contains("colour"),
        "the refusal names the field: {receipt}"
    );
    assert_eq!(contributions().await, 0, "nothing folded");
    assert_eq!(reservation_status().await, "active", "nothing settled");

    assert_eq!(
        delivery_state(&pool, &role).await,
        "transport_received",
        "a durable malformed receipt is not validated completion"
    );
    assert_eq!(in_flight().await, 1, "malformed bytes do not free capacity");
    let claimed: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM idempotency WHERE tenant_id=$1 AND idempotency_key=$2)",
    )
    .bind(&tenant)
    .bind(format!("{role}:{command_id}"))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!claimed);

    let (_, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_00000000-0000-7000-8000-0000000000a2",
        "op_00000000-0000-7000-8000-0000000000a2",
        &json!({ "kind": "work_dead_lettered", "command_id": command_id }),
    )
    .await;
    assert_eq!(receipt["refused"]["code"], "invalid_command", "{receipt}");
    let quarantined: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT quarantined_at FROM node_inbox WHERE node_id = $1 AND command_id = $2",
    )
    .bind(&role)
    .bind(&command_id)
    .fetch_one(&pool)
    .await
    .expect("the inbox row");
    assert!(
        quarantined.is_none(),
        "a dead letter without a reason quarantines nothing"
    );

    // Both served readers refuse every legacy ignored field. Refusal must keep
    // the actual delivery/hold open so a valid correction can still finish it.
    let corrected = work_result(
        &command_id,
        "an answer",
        "att_00000000-0000-7000-8000-0000000000a3",
    );
    for version in [PREVIOUS_CHANNEL_VERSION, CHANNEL_VERSION] {
        for (field, in_usage, value) in [
            ("work_kind", false, json!("contribute")),
            ("reservation_id", false, json!(reservation_id)),
            ("cost", true, json!(null)),
            ("confidence", true, json!("exact")),
        ] {
            let mut forged = corrected.clone();
            if in_usage {
                forged["usage"][field] = value;
            } else {
                forged[field] = value;
            }
            let (status, receipt) = submit_event_at_version(
                &client,
                &server.base(),
                &role,
                &token,
                epoch,
                &format!("evt_legacy_{version}_{field}"),
                "op_legacy_fields",
                &forged,
                version,
            )
            .await;
            assert_eq!(status, 200, "{receipt}");
            assert_eq!(receipt["accepted"], true, "{receipt}");
            assert_eq!(receipt["refused"]["code"], "invalid_command", "{receipt}");
            assert_eq!(contributions().await, 0);
            assert_eq!(reservation_status().await, "active");
            assert_eq!(delivery_state(&pool, &role).await, "transport_received");
            assert_eq!(in_flight().await, 1);
        }
    }
    let (status, receipt) = submit_event(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_00000000-0000-7000-8000-0000000000a3",
        "op_00000000-0000-7000-8000-0000000000a3",
        &corrected,
    )
    .await;
    assert_eq!(status, 200, "{receipt}");
    assert_eq!(receipt["accepted"], json!(true), "{receipt}");
    assert!(
        receipt["refused"].is_null(),
        "the correction is applied: {receipt}"
    );
    assert_eq!(contributions().await, 1, "the correction folded once");
    assert_eq!(
        reservation_status().await,
        "settled",
        "and settled the reservation"
    );
    assert_eq!(delivery_state(&pool, &role).await, "consumed");
    assert_eq!(
        in_flight().await,
        0,
        "a finalized corrected result frees capacity"
    );
    server._handle.abort();
    assert!(server._handle.await.unwrap_err().is_cancelled());
}

// R0719 reproduced this expiry gap; R0720 protects the offered hold.
#[tokio::test]
async fn ordinary_failure_does_not_lend_its_hold_again_after_expiry() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert_hex, key_hex) =
        dispatch_one_work_item(&client, &server.base(), "central-failure-baseline").await;
    let key_der = from_hex(&key_hex).expect("key hex");
    let der = rustls_pki_types::PrivateKeyDer::try_from(key_der).expect("key DER");
    let key = rcgen::KeyPair::from_der_and_sign_algo(&der, &rcgen::PKCS_ECDSA_P256_SHA256)
        .expect("key parses");
    let fixture = journal_fixture("ordinary-failure-expiry");
    let node = reasonbraid_node::Node::open(
        fixture.join("node.db"),
        server.base(),
        role.clone(),
        from_hex(&cert_hex).expect("cert hex"),
        key,
    )
    .await
    .expect("open node");
    node.reconcile().await.expect("journal the actual delivery");
    let item = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .next()
        .expect("one delivered command");
    let payload: Value = serde_json::from_str(&item.payload).expect("work payload");
    let reservation = payload["reservation"]["reservation_id"]
        .as_str()
        .expect("the actual central reservation")
        .to_string();
    let adapter = reasonbraid_adapter::FakeAdapter::new(
        vec![
            reasonbraid_adapter::ScriptStep::EmitChunk {
                chunk: "output before an ordinary known failure".into(),
            },
            reasonbraid_adapter::ScriptStep::FailKnown {
                reason: "the result failed; token usage is unmeasured".into(),
                usage: None,
            },
        ],
        reasonbraid_adapter::StatusLookupSpec::Unsupported,
        reasonbraid_adapter::AdapterCapabilities {
            streaming: true,
            cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
        },
    );
    let invocations = adapter.invocation_counter();
    let worker = reasonbraid_node::Worker::new(
        node.clone(),
        adapter,
        reasonbraid_node::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        std::time::Duration::from_millis(50),
    );
    worker
        .tick()
        .await
        .expect("dispatch and fail the actual work");
    let original = node.journal().emitted_events().await.unwrap();
    assert_eq!(
        original.len(),
        1,
        "known failure and its receipt commit together"
    );
    worker
        .tick()
        .await
        .expect("terminal failure is not retried");
    assert_eq!(invocations.load(std::sync::atomic::Ordering::SeqCst), 1);
    let operation = node
        .journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|work| work.command_id == item.command_id)
        .unwrap()
        .operation_id
        .expect("the worker prepared the operation at dispatch");
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "failed_known");
    let emitted = node.journal().emitted_events().await.unwrap();
    assert_eq!(
        emitted.len(),
        1,
        "reprocessing a reported failure creates no extra receipt or dead letter"
    );
    assert_eq!(emitted[0].event_id, original[0].event_id);
    assert_eq!(emitted[0].payload, original[0].payload);
    let failure: Value = serde_json::from_str(&emitted[0].payload).unwrap();
    assert_eq!(failure["kind"], "work_failed");
    assert_eq!(failure["command_id"], item.command_id);
    assert_eq!(failure["attempt_id"], attempts[0].attempt_id);
    assert_eq!(
        failure["reason"],
        "the result failed; token usage is unmeasured"
    );
    assert!(failure.get("content").is_none(), "failure is not an answer");
    assert!(failure["usage"].get("input_tokens").is_none());
    assert!(failure["usage"].get("output_tokens").is_none());
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert!(!events
        .iter()
        .any(|e| e["event_type"] == "thread.contribution_submitted"));
    type ReservationStateRow = (
        String,
        OffsetDateTime,
        String,
        Option<Value>,
        Option<OffsetDateTime>,
        Option<OffsetDateTime>,
    );
    let (ceiling, expires, status, usage, unknown, exposed): ReservationStateRow = sqlx::query_as(
        "SELECT ceiling_id, expires_at, status, usage, outcome_unknown_at, potentially_consumed_at \
         FROM budget_reservations WHERE reservation_id = $1",
    )
    .bind(&reservation)
    .fetch_one(&pool)
    .await
    .expect("inspect the server-owned reservation");
    assert_eq!(status, "settled");
    let usage = usage.expect("the accepted known failure settles conservatively");
    let held = &payload["reservation"]["dimensions"];
    assert_eq!(usage["calls"], 1);
    assert_eq!(usage["input_tokens"], held["input_tokens"]);
    assert_eq!(usage["output_tokens"], held["output_tokens"]);
    assert_eq!(
        usage["wall_clock_seconds"],
        failure["usage"]["wall_clock_seconds"]
    );
    assert!(unknown.is_none());
    assert!(
        exposed.is_some(),
        "delivery protects the potentially consumed hold"
    );
    let dimensions: Value =
        sqlx::query_scalar("SELECT dimensions FROM budget_ceilings WHERE ceiling_id = $1")
            .bind(&ceiling)
            .fetch_one(&pool)
            .await
            .unwrap();
    let requested: reasonbraid_core::BudgetDimensions =
        serde_json::from_value(dimensions.clone()).unwrap();
    assert!(requested.input_tokens.is_some() && requested.output_tokens.is_some());
    let expires = UtcTimestamp::from_unix_parts(expires.unix_timestamp(), expires.nanosecond())
        .expect("stored reservation expiry is in range");
    let before_expiry = reasonbraid_server::create_reservation(
        &pool,
        &ceiling,
        &tenant,
        &thread,
        &requested,
        time::Duration::minutes(1),
        expires.checked_add_millis(-1_000).unwrap(),
    )
    .await;
    assert!(matches!(
        before_expiry,
        Err(reasonbraid_core::BudgetError::Unavailable { .. })
    ));
    // Advance ONLY the public ledger's supplied clock. No database mutation or
    // claim that ten minutes elapsed in real time is involved.
    let admission = reasonbraid_server::create_reservation(
        &pool,
        &ceiling,
        &tenant,
        &thread,
        &requested,
        time::Duration::minutes(1),
        expires.checked_add_millis(1_000).unwrap(),
    )
    .await;
    assert!(
        matches!(
            admission,
            Err(reasonbraid_core::BudgetError::Unavailable { .. })
        ),
        "an unmeasured dispatched failure must still count against the ceiling after expiry"
    );
}

#[tokio::test]
async fn offered_expired_work_agrees_with_inspection_and_spend_breaker_accounting() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, _, _) =
        dispatch_one_work_item(&client, &server.base(), "offer-inspection").await;
    let state = reasonbraid_server::NodeChannelState::new(
        pool.clone(),
        Arc::new(ensure_server_ca(&pool).await.unwrap()),
    );
    let rows = state.replay(&role, 0).await.unwrap();
    assert_eq!(rows.len(), 1);
    let reservation = rows[0].payload["reservation"]["reservation_id"]
        .as_str()
        .unwrap();
    let (status, before) = get(
        &client,
        &server.base(),
        &format!("/v1/threads/{thread}/budget?tenant_id={tenant}"),
        &human,
    )
    .await;
    assert_eq!(status, 200);
    let held = before["reservations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["reservation_id"] == reservation)
        .unwrap();
    assert!(held["potentially_consumed_at"].is_string());
    assert!(held.get("outcome_unknown_at").is_none());
    assert!(held.get("usage").is_none());
    // Age the durable store only for this inspection/breaker boundary control.
    // The failed-worker control above independently uses the public supplied clock.
    sqlx::query("UPDATE budget_reservations SET expires_at = clock_timestamp() - interval '1 second' WHERE reservation_id = $1")
        .bind(reservation).execute(&pool).await.unwrap();
    let (status, usage) = get(
        &client,
        &server.base(),
        &format!("/v1/admin/usage?tenant_id={tenant}"),
        &human,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(usage["aggregate"]["held"], held["dimensions"]);
    sqlx::query("INSERT INTO spend_breakers (tenant_id, threshold) VALUES ($1, '{\"calls\":1}')")
        .bind(&tenant)
        .execute(&pool)
        .await
        .unwrap();
    let ceiling = before["ceiling"]["ceiling_id"].as_str().unwrap();
    let request = reasonbraid_core::BudgetDimensions {
        calls: Some(1),
        ..Default::default()
    };
    let refused = reasonbraid_server::create_reservation(
        &pool,
        ceiling,
        &tenant,
        &thread,
        &request,
        time::Duration::minutes(1),
        UtcTimestamp::now(),
    )
    .await;
    assert!(
        matches!(refused, Err(reasonbraid_core::BudgetError::Unavailable { detail })
                    if detail.contains("circuit breaker tripped"))
    );
}

// A guarded replay may probe a foreign identifier's tenant binding to refuse
// it; it must not silently omit the foreign grant from its revocation check.
#[tokio::test]
async fn replay_refuses_misbound_authority_records_and_grants_before_offering_work() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, _, role, _, _, _) =
        dispatch_one_work_item(&client, &server.base(), "offer-authority-binding").await;
    let (record, grant, reservation): (String, String, String) = sqlx::query_as(
        "SELECT i.authz_ref, a.grant_id, i.payload->'reservation'->>'reservation_id' \
         FROM node_inbox i JOIN authorization_records a ON a.record_id = i.authz_ref \
         WHERE i.node_id = $1",
    )
    .bind(&role)
    .fetch_one(&pool)
    .await
    .unwrap();
    let other = "ten_00000000-0000-7000-8000-000000000999";
    sqlx::query("INSERT INTO tenants (tenant_id) VALUES ($1)")
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    let state = reasonbraid_server::NodeChannelState::new(
        pool.clone(),
        Arc::new(ensure_server_ca(&pool).await.unwrap()),
    );
    sqlx::query("UPDATE authority_grants SET status = 'revoked' WHERE grant_id = $1")
        .bind(&grant)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE authorization_records SET tenant_id = $2 WHERE record_id = $1")
        .bind(&record)
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    assert!(state.replay(&role, 0).await.unwrap().is_empty());
    sqlx::query("UPDATE authorization_records SET tenant_id = $2 WHERE record_id = $1")
        .bind(&record)
        .bind(&tenant)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE authority_grants SET tenant_id = $2 WHERE grant_id = $1")
        .bind(&grant)
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    assert!(state.replay(&role, 0).await.unwrap().is_empty());
    let mark: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT potentially_consumed_at FROM budget_reservations WHERE reservation_id = $1",
    )
    .bind(&reservation)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        mark.is_none(),
        "a binding refusal never exposes the reservation"
    );
    sqlx::query(
        "UPDATE authority_grants SET tenant_id = $2, status = 'active' WHERE grant_id = $1",
    )
    .bind(&grant)
    .bind(&tenant)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        state.replay(&role, 0).await.unwrap().len(),
        1,
        "the original bound, active grant is the positive delivery control"
    );
}

#[tokio::test]
async fn previous_channel_known_failure_settles_only_its_physical_work_without_an_answer() {
    let _g = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let (tenant, human, role, thread, cert, key) =
        dispatch_one_work_item(&client, &server.base(), "previous-channel-failure").await;
    let (view, token, epoch) = handshake(&client, &server.base(), &role, &cert, &key).await;
    let command = view["replay"][0]["command_id"].as_str().unwrap();
    let reservation = view["replay"][0]["payload"]["reservation"]["reservation_id"]
        .as_str()
        .unwrap();
    let dimensions = &view["replay"][0]["payload"]["reservation"]["dimensions"];
    let ledger = || async {
        sqlx::query_as::<_, (String, Option<Value>)>(
            "SELECT status,usage FROM budget_reservations WHERE reservation_id=$1",
        )
        .bind(reservation)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let mut failed = json!({"kind":"work_failed","command_id":command,"reason":"definitive failure after output","usage":{"wall_clock_seconds":3}});
    let (status, missing) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_missing",
        "op_failed",
        &failed,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{missing}");
    assert_eq!(missing["refused"]["code"], "invalid_command");
    assert_eq!(ledger().await, ("active".into(), None));
    failed["attempt_id"] = json!("patt_failed");
    let mut no_command = failed.clone();
    no_command.as_object_mut().unwrap().remove("command_id");
    let (status, no_target) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_no_command",
        "op_failed",
        &no_command,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{no_target}");
    assert_eq!(no_target["refused"]["code"], "invalid_command");
    assert_eq!(ledger().await, ("active".into(), None));
    // The channel window rejects the retired version before interpreting the body.
    let (status, old) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_retired",
        "op_failed",
        &failed,
        PREVIOUS_CHANNEL_VERSION - 1,
    )
    .await;
    assert_eq!(status, 400, "{old}");
    assert_eq!(old["code"], "protocol_incompatible");
    assert_eq!(ledger().await, ("active".into(), None));
    failed["reservation_id"] = json!("a-client-cannot-choose-this");
    let (status, forged) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_forged",
        "op_failed",
        &failed,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{forged}");
    assert_eq!(forged["refused"]["code"], "invalid_command");
    assert_eq!(ledger().await, ("active".into(), None));
    failed.as_object_mut().unwrap().remove("reservation_id");
    // Simulate pre-upgrade provenance. Even apparently usable JSON cannot
    // prove that a different reservation was not overwritten while offline.
    let immutable: bool = sqlx::query_scalar(
        "SELECT work_binding_immutable FROM node_inbox WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role)
    .bind(command)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        immutable,
        "newly dispatched commands have prospective provenance"
    );
    sqlx::query(
        "UPDATE node_inbox SET work_binding_immutable=FALSE WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role)
    .bind(command)
    .execute(&pool)
    .await
    .unwrap();
    let (status, unproved) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_legacy_unproved",
        "op_failed",
        &failed,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{unproved}");
    assert_eq!(unproved["refused"]["code"], "invalid_transition");
    assert_eq!(ledger().await, ("active".into(), None));
    let untouched: (bool, bool) = sqlx::query_as(
        "SELECT quarantined_at IS NULL, NOT EXISTS (SELECT 1 FROM idempotency \
         WHERE tenant_id=$3 AND idempotency_key=$4) FROM node_inbox \
         WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role)
    .bind(command)
    .bind(&tenant)
    .bind(format!("{role}:{command}"))
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        untouched,
        (true, true),
        "no speculative quarantine or physical claim"
    );
    // Synthetic control only: a real old row needs retained independent
    // evidence/adjudication, never a node-supplied marker or automatic backfill.
    sqlx::query(
        "UPDATE node_inbox SET work_binding_immutable=TRUE WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role)
    .bind(command)
    .execute(&pool)
    .await
    .unwrap();
    let (status, receipt) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_valid",
        "op_failed",
        &failed,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{receipt}");
    assert!(
        receipt["refused"].is_null(),
        "a failure is an accepted accounting fact: {receipt}"
    );
    let settled = ledger().await;
    assert_eq!(settled.0, "settled");
    let usage = settled.1.as_ref().unwrap();
    assert_eq!(usage["calls"], 1);
    assert_eq!(usage["input_tokens"], dimensions["input_tokens"]);
    assert_eq!(usage["output_tokens"], dimensions["output_tokens"]);
    assert_eq!(usage["wall_clock_seconds"], 3);
    let quarantined: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT quarantined_at FROM node_inbox WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role)
    .bind(command)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(quarantined.is_some());
    // Prior finalized physical outcomes remain replayable even when later
    // provenance is unavailable; the claim still checks the same request hash.
    sqlx::query(
        "UPDATE node_inbox SET work_binding_immutable=FALSE WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&role)
    .bind(command)
    .execute(&pool)
    .await
    .unwrap();
    let (status, again) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_again",
        "op_failed",
        &failed,
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{again}");
    assert!(again["refused"].is_null());
    assert_eq!(
        ledger().await,
        settled,
        "physical redelivery cannot change the charge"
    );
    let (status, contradiction) = submit_event_at_version(
        &client,
        &server.base(),
        &role,
        &token,
        epoch,
        "evt_failed_contradiction",
        "op_failed",
        &work_result(command, "a contradictory success", "patt_failed"),
        PREVIOUS_CHANNEL_VERSION,
    )
    .await;
    assert_eq!(status, 200, "{contradiction}");
    assert_eq!(contradiction["refused"]["code"], "idempotency_mismatch");
    assert_eq!(ledger().await, settled);
    let events = thread_events(&client, &server.base(), &thread, &tenant, &human).await;
    assert_eq!(
        events
            .iter()
            .filter(|e| e["event_type"] == "thread.contribution_submitted")
            .count(),
        0
    );
}
