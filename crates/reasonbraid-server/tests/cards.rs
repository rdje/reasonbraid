//! The portable agent-card proof (`PHASE-8.1.3`, ADR-026/027): the
//! digest-pinned export + the four-rung import ladder. Measured:
//!   - the export mints the card with the `sha256:<hex>` digest;
//!   - the import WITHOUT the agreement refuses (the allowlist rung);
//!   - the import with the EFFECTIVE recruitment agreement lands the
//!     local role + the imported profile;
//!   - a TAMPERED card refuses at the digest rung (the re-derivation);
//!   - an unsupported schema refuses at the compatibility rung;
//!   - the card confers NOTHING beyond the local default grant (the
//!     imported role's grant is the boundary-checked default).
//!
//! Run with `scripts/run_pg_tests.sh` locally or the `pg-tests` CI job.
//! Without `DATABASE_URL` these skip, so `make check` stays green offline.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

#[path = "support/lock_wait.rs"]
mod lock_wait;

// The guard primitive itself, compiled from the exact production source, so the
// ordering control below holds the same key the import takes
// (`SIGNOFF-REPAIR.3.3.4.12.1`).
#[allow(dead_code)]
#[path = "../src/authority/transaction.rs"]
mod tenant_transaction;

use std::net::SocketAddr;
use std::sync::OnceLock;

use reasonbraid_core::UtcTimestamp;
use reasonbraid_server::{api_router, PRINCIPAL_HEADER};
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;

static CARDS_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    CARDS_LOCK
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
    // Preserve the original scope plus its explicit FK dependencies; retain the CA.
    pg_cleanup::delete_tables(
        &pool,
        &[
            "federation_agreements",
            "cross_domain_receipts",
            "quota_events",
            "usage_quotas",
            "outbox_delivery",
            "outbox",
            "node_events",
            "node_inbox_cursors",
            "node_inbox",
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
            "profile_versions",
            "agent_profiles",
            "runs",
            "incarnations",
            "recruitment_offers",
            "card_imports",
            "role_messages",
            "message_refusals",
            "mailbox_broadcast_receipts",
            "agent_roles",
            "human_principals",
            "idempotency",
            "event_log",
            "aggregate_state",
            "tenant_bootstrap_requests",
            "node_certificates",
            "node_keys",
            "node_leases",
            "node_ambiguous_attempts",
            "node_proof_nonces",
            "nodes",
            "hosts",
            "mcp_listen_state",
            "recruitment_panels",
            "recruitment_responses",
            "recruitment_calls",
            "evidence_citations",
            "reference_registrations",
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
        let router = api_router(pool.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral loopback port");
        let addr = listener.local_addr().unwrap();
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

async fn post(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    body: &Value,
) -> (u16, Value) {
    let response = client
        .post(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .json(body)
        .send()
        .await
        .expect("post request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("post body");
    let body = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
    (status, body)
}

async fn put(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    body: &Value,
) -> (u16, Value) {
    let response = client
        .put(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .json(body)
        .send()
        .await
        .expect("put request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("put body");
    let body = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
    (status, body)
}

async fn get(client: &reqwest::Client, base: &str, path: &str, principal: &str) -> (u16, Value) {
    let response = client
        .get(format!("{base}{path}"))
        .header(PRINCIPAL_HEADER, principal)
        .send()
        .await
        .expect("get request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("get body");
    let body = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
    (status, body)
}

fn sample_profile() -> Value {
    json!({
        "display_label": "card-role",
        "purpose": "the imported role",
        "conversation_modes": ["architecture_deliberation"],
        "capabilities": [{ "taxonomy_id": "code_review", "confidence": "self_asserted" }],
        "interests": ["parser trivia"],
        "languages": ["en"],
        "structured_output_formats": ["json"],
        "scopes": ["repo:example/parser"],
        "confidentiality_classes": ["internal"],
        "cost_latency_class": "cheap",
        "resource_ceilings": { "calls": 100 },
    })
}

#[tokio::test]
async fn the_card_import_runs_the_ladder_and_lands_the_local_role() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    // The origin tenant A + the role + the profile.
    let (status, human_a) =
        enroll(&client, &base, json!({ "kind": "human", "name": "card-a" })).await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let a_admin = human_a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "card-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, written) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes: {written}");

    // The importer tenant B.
    let (status, human_b) =
        enroll(&client, &base, json!({ "kind": "human", "name": "card-b" })).await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();

    // 1. The export mints the card + the digest.
    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports: {exported}");
    let card = exported["card"].clone();
    let digest = exported["digest"].as_str().unwrap().to_string();
    assert!(digest.starts_with("sha256:"), "the ADR-011 digest");
    assert_eq!(card["origin_tenant_id"], json!(tenant_a));

    let import_body = |card: Value, digest: &str| json!({ "tenant_id": tenant_b, "card": card, "digest": digest });

    // 2. WITHOUT the agreement: the allowlist rung refuses.
    let (status, refused) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &import_body(card.clone(), &digest),
    )
    .await;
    assert_eq!(status, 403, "the no-agreement import refuses: {refused}");

    // 3. The EFFECTIVE recruitment agreement (both sides).
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, proposed) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose: {proposed}");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, accepted) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept: {accepted}");
    }

    // 4. The tampered card refuses at the digest rung (the re-derivation).
    let mut tampered = card.clone();
    tampered["profile"]["purpose"] = json!("the TAMPERED purpose");
    let (status, refused) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &import_body(tampered, &digest),
    )
    .await;
    assert_eq!(status, 400, "the tampered card refuses: {refused}");

    // 5. The unsupported schema refuses at the compatibility rung.
    // ⛔ `SIGNOFF-REPAIR.11.45`: this sent `sha256:00000000` and asserted only
    // `400`, which the DIGEST rung also answers, so it passed with the schema
    // rung deleted (measured). The digest is recomputed over the wrong-schema
    // card, so only the schema rung can refuse, and its own message is asserted.
    let mut wrong_schema = card.clone();
    wrong_schema["schema_version"] = json!("agent-card/99");
    let typed: reasonbraid_server::cards::AgentCard =
        serde_json::from_value(wrong_schema.clone()).expect("still a card");
    let wrong_digest = reasonbraid_server::cards::digest_of(&typed).expect("its digest");
    let (status, refused) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &import_body(wrong_schema, &wrong_digest),
    )
    .await;
    assert_eq!(status, 400, "the unknown schema refuses: {refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap_or_default()
            .contains("the card schema `agent-card/99` is outside agent-card/1"),
        "and it is the schema rung that refuses: {refused}"
    );

    // A failed grant INSERT is a storage failure, with no imported identity,
    // grant, quota, enrollment, profile or cross-domain receipt left behind.
    let mut before = Vec::new();
    let tables = [
        "authority_grants",
        "card_imports",
        "agent_roles",
        "usage_quotas",
        "enrollments",
        "agent_profiles",
        "profile_versions",
        "cross_domain_receipts",
    ];
    for table in tables {
        before.push(sqlx::query_scalar::<_, Value>(&format!(
            "SELECT coalesce(jsonb_agg(row ORDER BY row::text), '[]'::jsonb) FROM (SELECT to_jsonb(t) AS row FROM {table} t) s"))
            .fetch_one(&pool).await.unwrap());
    }
    sqlx::query("CREATE FUNCTION rb_test_refuse_import_grant() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned import grant fault'; END $$")
        .execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER rb_test_import_grant_fault BEFORE INSERT ON authority_grants FOR EACH ROW EXECUTE FUNCTION rb_test_refuse_import_grant()")
        .execute(&pool).await.unwrap();
    let outcome = client
        .post(format!("{base}/v1/profiles/cards/import"))
        .header(PRINCIPAL_HEADER, &b_admin)
        .json(&import_body(card.clone(), &digest))
        .send()
        .await;
    sqlx::query("DROP TRIGGER rb_test_import_grant_fault ON authority_grants")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION rb_test_refuse_import_grant()")
        .execute(&pool)
        .await
        .unwrap();
    let mut after = Vec::new();
    for table in tables {
        after.push(sqlx::query_scalar::<_, Value>(&format!(
            "SELECT coalesce(jsonb_agg(row ORDER BY row::text), '[]'::jsonb) FROM (SELECT to_jsonb(t) AS row FROM {table} t) s"))
            .fetch_one(&pool).await.unwrap());
    }
    assert_eq!(before, after, "grant failure must leave no partial import");
    let response = outcome.expect("storage faults produce HTTP responses");
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap();
    assert_eq!(
        status, 500,
        "storage failure is not a policy refusal: {body}"
    );
    assert_eq!(
        body,
        json!({"code":"dependency_unavailable", "message":"internal server error"})
    );

    // A structurally valid administrator may still request an import whose
    // default role actions exceed the importing boundary. Preserve that 400.
    let admin_grant = human_b["grant_id"].as_str().unwrap();
    let parent_actions: Value = sqlx::query_scalar(
        "SELECT permitted_actions FROM enrollment_boundaries WHERE tenant_id = $1",
    )
    .bind(&tenant_b)
    .fetch_one(&pool)
    .await
    .unwrap();
    let admin_actions: Value =
        sqlx::query_scalar("SELECT actions FROM authority_grants WHERE grant_id = $1")
            .bind(admin_grant)
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("UPDATE enrollment_boundaries SET permitted_actions = $2 WHERE tenant_id = $1")
        .bind(&tenant_b)
        .bind(json!(["tenant_admin"]))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE authority_grants SET actions = $2 WHERE grant_id = $1")
        .bind(admin_grant)
        .bind(json!(["tenant_admin"]))
        .execute(&pool)
        .await
        .unwrap();
    let outcome = client
        .post(format!("{base}/v1/profiles/cards/import"))
        .header(PRINCIPAL_HEADER, &b_admin)
        .json(&import_body(card.clone(), &digest))
        .send()
        .await;
    sqlx::query("UPDATE enrollment_boundaries SET permitted_actions = $2 WHERE tenant_id = $1")
        .bind(&tenant_b)
        .bind(parent_actions)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE authority_grants SET actions = $2 WHERE grant_id = $1")
        .bind(admin_grant)
        .bind(admin_actions)
        .execute(&pool)
        .await
        .unwrap();
    let mut after = Vec::new();
    for table in tables {
        after.push(sqlx::query_scalar::<_, Value>(&format!(
            "SELECT coalesce(jsonb_agg(row ORDER BY row::text), '[]'::jsonb) FROM (SELECT to_jsonb(t) AS row FROM {table} t) s"))
            .fetch_one(&pool).await.unwrap());
    }
    assert_eq!(
        before, after,
        "structural refusal must leave no partial import"
    );
    let response = outcome.unwrap();
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap();
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "invalid_command");
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .starts_with("the imported role's grant exceeds the importing boundary: "),
        "{body}"
    );

    // 6. The clean import lands the local role + the imported profile.
    let (status, imported) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &import_body(card.clone(), &digest),
    )
    .await;
    assert_eq!(status, 200, "the import lands: {imported}");
    let local_role = imported["role_id"].as_str().unwrap().to_string();
    assert_ne!(local_role, role_id, "the local identity is fresh");
    let (status, local_profile) = get(
        &client,
        &base,
        &format!("/v1/profiles/{local_role}"),
        &local_role,
    )
    .await;
    assert_eq!(status, 200, "the imported profile reads: {local_profile}");
    assert_eq!(
        local_profile["profile"]["purpose"],
        json!("the imported role"),
        "the card's content landed locally"
    );

    // 7. The card conferred NOTHING beyond the local default grant: the
    //    imported role's grant is the boundary-checked default pair.
    let grant_id = format!("grt_{local_role}");
    let grant_actions: i32 = sqlx::query_scalar(
        "SELECT jsonb_array_length(actions) FROM authority_grants WHERE grant_id = $1",
    )
    .bind(&grant_id)
    .fetch_one(&pool)
    .await
    .expect("read the imported grant");
    assert_eq!(
        grant_actions, 2,
        "the card conferred only the default grant pair (the ADR-026 invariant)"
    );

    // 8. The cross-domain receipt (`.1.4`): the remote reference is the
    //    card's digest, the local reference is the fresh role — the
    //    receipt CROSS-REFERENCES, never merges the chains.
    let receipt: Option<(String, String)> = sqlx::query_as(
        "SELECT remote_ref, local_ref FROM cross_domain_receipts \
         WHERE tenant_id = $1 AND kind = 'card_import'",
    )
    .bind(&tenant_b)
    .fetch_optional(&pool)
    .await
    .expect("read the receipt");
    let Some((remote_ref, local_ref)) = receipt else {
        panic!("the import must record its cross-domain receipt");
    };
    assert_eq!(
        remote_ref, digest,
        "the remote reference is the card's digest"
    );
    assert_eq!(
        local_ref, local_role,
        "the local reference is the fresh role"
    );
    let receipt_path = format!("/v1/audit/receipts?tenant_id={tenant_b}");
    let (status, listed) = get(&client, &base, &receipt_path, &b_admin).await;
    assert_eq!(status, 200, "the receipts read: {listed}");
    let listed_receipts = listed["receipts"].as_array().unwrap();
    let listed_kinds: Vec<String> = listed_receipts
        .iter()
        .filter_map(|r| r["kind"].as_str().map(|k| k.to_string()))
        .collect();
    assert_eq!(
        listed_kinds
            .iter()
            .filter(|k| k.as_str() == "card_import")
            .count(),
        1,
        "the read surface returns the card-import receipt"
    );
    assert!(
        listed_kinds.iter().any(|k| k.as_str() == "agreement"),
        "the read surface also carries the agreement receipts"
    );
    let import = listed_receipts
        .iter()
        .find(|receipt| receipt["kind"] == "card_import")
        .unwrap();
    assert!(import["created_at"].as_str().unwrap().ends_with('Z'));
    let receipt_id = import["receipt_id"].as_str().unwrap();
    let historical = "1999-12-31T23:59:59.999999Z";
    for (date, expected_status) in [
        (historical, 200),
        ("infinity", 500),
        ("-infinity", 500),
        (historical, 200),
    ] {
        let updated = sqlx::query(
            "UPDATE cross_domain_receipts SET created_at = ($1::text)::timestamptz
             WHERE tenant_id = $2 AND receipt_id = $3",
        )
        .bind(date)
        .bind(&tenant_b)
        .bind(receipt_id)
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(updated.rows_affected(), 1);
        let (status, listed) = get(&client, &base, &receipt_path, &b_admin).await;
        assert_eq!(status, expected_status, "receipt dated {date}: {listed}");
        if status == 200 {
            assert_eq!(listed["receipts"][0]["receipt_id"], receipt_id);
            assert_eq!(listed["receipts"][0]["created_at"], historical);
        } else {
            assert_eq!(
                listed,
                json!({"code": "dependency_unavailable", "message": "internal server error"})
            );
        }
    }
}

// ── The atomic import (`SIGNOFF-REPAIR.3.3.4.11.3`) ───────────────────────────
//
// The superseded route committed the grant, the `agent_roles` row, the quota
// row, the enrollment row and the cross-domain receipt as one transaction, and
// then wrote the profile ON THE POOL. A failure there answered 500 with an
// imported identity already durable and no profile behind it.

/// 🔴 THE discriminating control: a profile write that cannot succeed must leave
/// NOTHING behind — no role, no grant, no quota row, no enrollment, no receipt,
/// and no admission. Against the superseded route every one of those survived a
/// request that told the caller it had failed.
#[tokio::test]
async fn a_profile_write_failure_leaves_no_imported_identity_behind() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let (status, human_a) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "atomic-a" }),
    )
    .await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let a_admin = human_a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "atomic-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes");

    let (status, human_b) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "atomic-b" }),
    )
    .await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();

    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports: {exported}");
    let card = exported["card"].clone();
    let digest = exported["digest"].as_str().unwrap().to_string();

    // Both sides propose, then both accept: an acceptance pins the
    // counterparty's terms, so it needs the counterparty's proposal on file
    // (`SIGNOFF-REPAIR.5.3.1`).
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept");
    }

    let count = |sql: &'static str, bind: String| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .bind(bind)
                .fetch_one(&pool)
                .await
                .expect("count")
        }
    };
    let roles_before = count(
        "SELECT count(*) FROM agent_roles WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    let grants_before = count(
        "SELECT count(*) FROM authority_grants WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    let receipts_before = count(
        "SELECT count(*) FROM cross_domain_receipts WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    // Tenant B's own bootstrap already owns quota rows, so this is a
    // before/after comparison rather than a count of zero.
    let quotas_before = count(
        "SELECT count(*) FROM usage_quotas WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    // Likewise for admissions: B's own propose and accept each committed one.
    let admissions_before = count(
        "SELECT count(*) FROM authorization_records WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;

    // Make every NEW profile version row fail, touching no existing row: NOT
    // VALID applies to new rows only. The suite is single-threaded, so this is
    // the only writer while it stands.
    sqlx::query(
        "ALTER TABLE profile_versions \
         ADD CONSTRAINT signoff_repair_3_3_4_11_3_profile_fault CHECK (false) NOT VALID",
    )
    .execute(&pool)
    .await
    .expect("install the profile-write fault");

    // ⛔ Ordering: observe everything, REMOVE THE FAULT, and only then assert.
    // An assertion that fires while the fault stands leaks it into every later
    // test in the suite, for a reason that has nothing to do with them.
    let (status, body) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &json!({ "tenant_id": tenant_b, "card": card, "digest": digest }),
    )
    .await;
    let roles_after = count(
        "SELECT count(*) FROM agent_roles WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    let grants_after = count(
        "SELECT count(*) FROM authority_grants WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    let receipts_after = count(
        "SELECT count(*) FROM cross_domain_receipts WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    let enrollments_after = count(
        "SELECT count(*) FROM enrollments WHERE tenant_id = $1 AND kind = 'role'",
        tenant_b.clone(),
    )
    .await;
    let quotas_after = count(
        "SELECT count(*) FROM usage_quotas WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;
    let admissions_after = count(
        "SELECT count(*) FROM authorization_records WHERE tenant_id = $1",
        tenant_b.clone(),
    )
    .await;

    sqlx::query(
        "ALTER TABLE profile_versions DROP CONSTRAINT signoff_repair_3_3_4_11_3_profile_fault",
    )
    .execute(&pool)
    .await
    .expect("remove the profile-write fault");

    assert_eq!(
        status, 500,
        "a profile write failure is not reported as success: {body}"
    );
    assert_eq!(
        roles_after, roles_before,
        "the refused import left no imported role"
    );
    assert_eq!(
        grants_after, grants_before,
        "the refused import left no grant"
    );
    assert_eq!(
        receipts_after, receipts_before,
        "the refused import left no cross-domain receipt"
    );
    assert_eq!(
        enrollments_after, 0,
        "the refused import left no role enrollment"
    );
    assert_eq!(
        quotas_after, quotas_before,
        "the refused import left no per-principal quota row"
    );
    assert_eq!(
        admissions_after, admissions_before,
        "the import's own admission rolled back with the writes it permitted"
    );

    // And the route recovers: the same import now succeeds completely.
    let (status, imported) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &json!({ "tenant_id": tenant_b, "card": exported["card"].clone(), "digest": exported["digest"].as_str().unwrap() }),
    )
    .await;
    assert_eq!(status, 200, "the import recovers: {imported}");
    let local = imported["role_id"].as_str().unwrap().to_string();
    let (status, profile) = get(&client, &base, &format!("/v1/profiles/{local}"), &b_admin).await;
    assert_eq!(status, 200, "the imported profile is readable: {profile}");
}

/// Each rung's refusal is RECORDED, and the allowlist rung is the one post-
/// admission refusal in the fourteen administrative operations that answers
/// `unauthorized` (`SIGNOFF-REPAIR.3.3.4.7.4`).
#[tokio::test]
async fn each_import_rung_records_what_it_refused() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let (status, human_a) =
        enroll(&client, &base, json!({ "kind": "human", "name": "rung-a" })).await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "rung-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes");
    let (status, human_b) =
        enroll(&client, &base, json!({ "kind": "human", "name": "rung-b" })).await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();
    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports");
    let card = exported["card"].clone();
    let digest = exported["digest"].as_str().unwrap().to_string();

    let recorded = |receipt: String| {
        let pool = pool.clone();
        async move {
            sqlx::query_as::<_, (Value, Value)>(
                "SELECT operation, outcome FROM administrative_effects WHERE record_id = $1",
            )
            .bind(receipt)
            .fetch_one(&pool)
            .await
            .expect("the effect record exists")
        }
    };
    let import = |body: Value, principal: String| {
        let client = client.clone();
        let base = base.clone();
        async move {
            let response = client
                .post(format!("{base}/v1/profiles/cards/import"))
                .header(PRINCIPAL_HEADER, principal)
                .json(&body)
                .send()
                .await
                .expect("import request");
            let status = response.status().as_u16();
            let receipt = response
                .headers()
                .get("x-reasonbraid-authorization")
                .map(|v| v.to_str().unwrap().to_string());
            let body: Value = response.json().await.expect("import json");
            (status, receipt, body)
        }
    };

    // The ALLOWLIST rung, with no agreement in place. 403 with body code
    // `unauthorized`, and the record must say the same word.
    let (status, receipt, body) = import(
        json!({ "tenant_id": tenant_b, "card": card.clone(), "digest": digest }),
        b_admin.clone(),
    )
    .await;
    assert_eq!(status, 403, "the no-agreement import refuses: {body}");
    assert_eq!(body["code"], json!("unauthorized"), "{body}");
    let (operation, outcome) = recorded(receipt.expect("the refusal carries its receipt")).await;
    assert_eq!(
        operation["kind"],
        json!("profile_card_import"),
        "{operation}"
    );
    assert_eq!(
        operation["card_digest"],
        json!(exported["digest"].as_str().unwrap()),
        "the target is the card's own digest: {operation}"
    );
    assert_eq!(outcome["kind"], json!("refused"), "{outcome}");
    assert_eq!(
        outcome["code"],
        json!("unauthorized"),
        "the record says exactly what the response said: {outcome}"
    );

    // The DIGEST rung, with a tampered card. The presented digest no longer
    // re-derives, and the record's target is the digest of the card that was
    // actually submitted — which still exists, and is not the presented string.
    let mut tampered = card.clone();
    tampered["profile"]["purpose"] = json!("tampered after the export");
    let (status, receipt, body) = import(
        json!({ "tenant_id": tenant_b, "card": tampered.clone(), "digest": exported["digest"].as_str().unwrap() }),
        b_admin.clone(),
    )
    .await;
    assert_eq!(status, 400, "the tampered card refuses: {body}");
    assert_eq!(body["code"], json!("invalid_command"), "{body}");
    let (operation, outcome) = recorded(receipt.expect("the refusal carries its receipt")).await;
    assert_eq!(outcome["kind"], json!("refused"), "{outcome}");
    assert_eq!(outcome["code"], json!("invalid_command"), "{outcome}");
    assert_ne!(
        operation["card_digest"],
        json!(exported["digest"].as_str().unwrap()),
        "the target names the card submitted, not the digest claimed for it: {operation}"
    );
}

/// 🔴 A card whose display label is already taken in the importing tenant is a
/// typed refusal that RECORDS itself, not a raised constraint and a `500`
/// (`SIGNOFF-REPAIR.3.3.4.11.5`). Since `SIGNOFF-REPAIR.5.3.2` the only way to
/// reach it is a card from a DIFFERENT origin sharing the label — a repeat of
/// the same origin is a replay, decided before the label is touched — so the
/// collision here comes from a second origin role carrying the first one's
/// label.
#[tokio::test]
async fn a_taken_display_label_refuses_in_the_record_rather_than_raising() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let (status, human_a) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "label-a" }),
    )
    .await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let a_admin = human_a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "label-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes");

    let (status, human_b) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "label-b" }),
    )
    .await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();
    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports");
    // Both sides propose, then both accept: an acceptance pins the
    // counterparty's terms, so it needs the counterparty's proposal on file
    // (`SIGNOFF-REPAIR.5.3.1`).
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept");
    }

    let body = json!({
        "tenant_id": tenant_b,
        "card": exported["card"].clone(),
        "digest": exported["digest"].as_str().unwrap(),
    });
    let (status, first) = post(&client, &base, "/v1/profiles/cards/import", &b_admin, &body).await;
    assert_eq!(status, 200, "the first import lands: {first}");

    // A DIFFERENT origin role in A whose profile carries the same label.
    let (status, twin) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "label-twin", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the twin enrolls: {twin}");
    let twin_id = twin["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{twin_id}"),
        &twin_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(
        status, 200,
        "the twin's profile writes, under the same label"
    );
    let (status, twin_card) = get(
        &client,
        &base,
        &format!("/v1/profiles/{twin_id}/card"),
        &twin_id,
    )
    .await;
    assert_eq!(status, 200, "the twin's card exports");
    let twin_body = json!({
        "tenant_id": tenant_b,
        "card": twin_card["card"].clone(),
        "digest": twin_card["digest"].as_str().unwrap(),
    });

    let roles_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
            .bind(&tenant_b)
            .fetch_one(&pool)
            .await
            .expect("count roles");

    let response = client
        .post(format!("{base}/v1/profiles/cards/import"))
        .header(PRINCIPAL_HEADER, &b_admin)
        .json(&twin_body)
        .send()
        .await
        .expect("second import");
    let status = response.status().as_u16();
    let receipt = response
        .headers()
        .get("x-reasonbraid-authorization")
        .map(|v| v.to_str().unwrap().to_string());
    let refused: Value = response.json().await.expect("second import json");

    assert_eq!(
        status, 400,
        "the taken label is a typed refusal, not a storage failure: {refused}"
    );
    assert_eq!(refused["code"], json!("invalid_command"), "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("already holds an identity labelled"),
        "{refused}"
    );

    // The refusal is RECORDED — the thing a raised constraint made impossible.
    let receipt = receipt.expect("the refusal carries its receipt");
    let (operation, outcome): (Value, Value) = sqlx::query_as(
        "SELECT operation, outcome FROM administrative_effects WHERE record_id = $1",
    )
    .bind(&receipt)
    .fetch_one(&pool)
    .await
    .expect("the refusal's effect record exists");
    assert_eq!(
        operation["kind"],
        json!("profile_card_import"),
        "{operation}"
    );
    assert_eq!(outcome["kind"], json!("refused"), "{outcome}");
    assert_eq!(outcome["code"], json!("invalid_command"), "{outcome}");
    assert!(
        outcome["detail"]
            .as_str()
            .unwrap()
            .contains("already holds an identity labelled"),
        "the record says what the response said: {outcome}"
    );

    // And it wrote nothing: the refused import added no second role.
    let roles_after: i64 =
        sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
            .bind(&tenant_b)
            .fetch_one(&pool)
            .await
            .expect("count roles");
    assert_eq!(
        roles_after, roles_before,
        "the refused import created no second role"
    );
}

/// `SIGNOFF-REPAIR.5.3.2` — an import is identified by its ORIGIN, not by the
/// card's label, and the imported role's provenance is on the ledger. Before
/// this repair the same card twice was refused as a taken label, the same
/// origin role under a NEW label imported again as a second local identity,
/// and nothing recorded which origin a local role came from.
#[tokio::test]
async fn an_import_is_identified_by_its_origin_not_its_label() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (status, human_a) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "origin-a" }),
    )
    .await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let a_admin = human_a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "origin-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes");
    let (status, human_b) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "origin-b" }),
    )
    .await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();
    // Both sides propose, then both accept: an acceptance pins the
    // counterparty's terms, so it needs the counterparty's proposal on file
    // (`SIGNOFF-REPAIR.5.3.1`).
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept");
    }
    let export = |who: String| {
        let client = client.clone();
        let base = base.clone();
        async move {
            let (status, exported) =
                get(&client, &base, &format!("/v1/profiles/{who}/card"), &who).await;
            assert_eq!(status, 200, "the card exports: {exported}");
            (
                exported["card"].clone(),
                exported["digest"].as_str().unwrap().to_string(),
            )
        }
    };
    let import = |card: Value, digest: String| {
        let client = client.clone();
        let base = base.clone();
        let b_admin = b_admin.clone();
        let tenant_b = tenant_b.clone();
        async move {
            let response = client
                .post(format!("{base}/v1/profiles/cards/import"))
                .header(PRINCIPAL_HEADER, &b_admin)
                .json(&json!({ "tenant_id": tenant_b, "card": card, "digest": digest }))
                .send()
                .await
                .expect("import");
            let status = response.status().as_u16();
            let receipt = response
                .headers()
                .get("x-reasonbraid-authorization")
                .map(|v| v.to_str().unwrap().to_string());
            (
                status,
                receipt,
                response.json::<Value>().await.expect("import json"),
            )
        }
    };
    let (card1, digest1) = export(role_id.clone()).await;
    let (status, first_receipt, first) = import(card1.clone(), digest1.clone()).await;
    assert_eq!(status, 200, "the first import lands: {first}");
    let local = first["role_id"].as_str().unwrap().to_string();
    let first_receipt = first_receipt.expect("the first import's admission");

    // 1. The same card again is a REPLAY naming the same local role, recorded
    //    as a no-op, writing nothing.
    let (status, receipt, again) = import(card1.clone(), digest1.clone()).await;
    assert_eq!(status, 200, "the repeat is answered, not refused: {again}");
    assert_eq!(again["replayed"], json!(true), "{again}");
    assert_eq!(again["role_id"], json!(local), "{again}");
    assert_eq!(again["digest_on_file"], json!(digest1), "{again}");
    let outcome: Value =
        sqlx::query_scalar("SELECT outcome FROM administrative_effects WHERE record_id = $1")
            .bind(receipt.expect("the replay carries its receipt"))
            .fetch_one(&pool)
            .await
            .expect("the replay's effect record exists");
    assert_eq!(outcome["kind"], json!("no_op"), "{outcome}");

    // 2. The same origin role under a NEW label is the same replay, and the
    //    digest on file is the FIRST card's — the newer card did not land.
    let mut relabelled = sample_profile();
    relabelled["display_label"] = json!("origin-role-renamed");
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &relabelled,
    )
    .await;
    assert_eq!(status, 200, "the origin relabels itself");
    let (card2, digest2) = export(role_id.clone()).await;
    assert_ne!(digest2, digest1, "a different card");
    let (status, _, relabelled_import) = import(card2, digest2).await;
    assert_eq!(status, 200, "{relabelled_import}");
    assert_eq!(
        relabelled_import["replayed"],
        json!(true),
        "{relabelled_import}"
    );
    assert_eq!(
        relabelled_import["role_id"],
        json!(local),
        "the same origin is the same local role, whatever its label: {relabelled_import}"
    );
    assert_eq!(relabelled_import["digest_on_file"], json!(digest1));
    let roles: i64 = sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
        .bind(&tenant_b)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(roles, 1, "one local identity for one origin role");

    // 3. The provenance is on the ledger, read on the full class only.
    let profile_path = format!("/v1/profiles/{local}");
    let (status, own) = get(&client, &base, &profile_path, &b_admin).await;
    assert_eq!(status, 200, "{own}");
    assert_eq!(
        own["imported_from"]["origin_tenant_id"],
        json!(tenant_a),
        "{own}"
    );
    assert_eq!(
        own["imported_from"]["origin_role_id"],
        json!(role_id),
        "{own}"
    );
    assert_eq!(own["imported_from"]["card_digest"], json!(digest1), "{own}");
    let (imported_at, decided_at, effected_at): (
        time::OffsetDateTime,
        time::OffsetDateTime,
        time::OffsetDateTime,
    ) = sqlx::query_as(
        "SELECT c.imported_at, a.decided_at, e.effected_at FROM card_imports c \
         JOIN authorization_records a USING (tenant_id, record_id) \
         JOIN administrative_effects e USING (tenant_id, record_id) \
         WHERE c.tenant_id = $1 AND c.role_id = $2 AND c.record_id = $3",
    )
    .bind(&tenant_b)
    .bind(&local)
    .bind(&first_receipt)
    .fetch_one(&pool)
    .await
    .expect("the original import's provenance, admission and effect");
    assert_eq!(imported_at, decided_at);
    assert_eq!(imported_at, effected_at);
    let timestamp = reasonbraid_core::UtcTimestamp::from_unix_parts(
        imported_at.unix_timestamp(),
        imported_at.nanosecond(),
    )
    .expect("the stored import has a supported UTC date")
    .to_rfc3339();
    assert!(timestamp.ends_with("+00:00"));
    assert_eq!(own["imported_from"]["imported_at"], timestamp);
    assert_eq!(own["written_at"], timestamp);

    sqlx::query(
        "UPDATE card_imports SET imported_at = '270000-01-01 00:00:00+00'::timestamptz \
         WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(&tenant_b)
    .bind(&local)
    .execute(&pool)
    .await
    .expect("make only the original provenance time unreadable");
    let (unreadable_status, unreadable) = get(&client, &base, &profile_path, &b_admin).await;
    let (foreign_status, foreign) = get(&client, &base, &profile_path, &a_admin).await;
    sqlx::query("UPDATE card_imports SET imported_at = $3 WHERE tenant_id = $1 AND role_id = $2")
        .bind(&tenant_b)
        .bind(&local)
        .bind(imported_at)
        .execute(&pool)
        .await
        .expect("restore the original provenance time");
    assert_eq!(unreadable_status, 500, "{unreadable}");
    assert_eq!(unreadable["code"], "dependency_unavailable");
    assert_eq!(foreign_status, 200, "{foreign}");
    assert!(
        foreign.get("imported_from").is_none(),
        "the origin is the importing tenant's record, absent for a network reader: {foreign}"
    );
    let (status, restored) = get(&client, &base, &profile_path, &b_admin).await;
    assert_eq!(status, 200, "{restored}");
    assert_eq!(restored["imported_from"]["imported_at"], timestamp);

    // 4. A DIFFERENT origin carrying the taken label is still the label refusal.
    let (status, twin) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "origin-twin", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "{twin}");
    let twin_id = twin["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{twin_id}"),
        &twin_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200);
    let (twin_card, twin_digest) = export(twin_id).await;
    let (status, _, refused) = import(twin_card, twin_digest).await;
    assert_eq!(
        status, 400,
        "a different origin under the taken label: {refused}"
    );
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("already holds an identity labelled"),
        "{refused}"
    );
}

/// The export gate the chapter documents, which nothing covered until now: only
/// the `full` class — the role itself or its tenant administrator — mints the
/// portable card, because the card carries the UNFILTERED profile. A same-tenant
/// sibling and a stranger both refuse, and the refusal is the same for both.
#[tokio::test]
async fn only_the_full_class_exports_the_portable_card() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let (status, owner) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "export-owner" }),
    )
    .await;
    assert_eq!(status, 200, "the owner enrolls: {owner}");
    let owner_id = owner["principal_id"].as_str().unwrap().to_string();
    let tenant = owner["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "export-role", "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, sibling) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "export-sibling", "tenant_id": tenant }),
    )
    .await;
    assert_eq!(status, 200, "the sibling enrolls: {sibling}");
    let sibling_id = sibling["principal_id"].as_str().unwrap().to_string();
    let (status, stranger) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "export-stranger" }),
    )
    .await;
    assert_eq!(status, 200, "the stranger enrolls: {stranger}");
    let stranger_id = stranger["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes");

    let card = format!("/v1/profiles/{role_id}/card");
    // The two `full` readers export.
    for (who, principal) in [
        ("the role itself", &role_id),
        ("its tenant admin", &owner_id),
    ] {
        let (status, body) = get(&client, &base, &card, principal).await;
        assert_eq!(status, 200, "{who} exports: {body}");
        let exported: reasonbraid_server::cards::AgentCard =
            serde_json::from_value(body["card"].clone()).unwrap();
        assert!(exported.exported_at.ends_with("+00:00"), "{body}");
        assert_eq!(
            body["digest"],
            reasonbraid_server::cards::digest_of(&exported).unwrap()
        );
    }
    // A same-tenant sibling reads the TENANT view of the profile but exports
    // nothing — the card is not a filtered form.
    let (status, refused) = get(&client, &base, &card, &sibling_id).await;
    assert_eq!(status, 403, "a tenant sibling cannot export: {refused}");
    let (status, profile) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &sibling_id,
    )
    .await;
    assert_eq!(
        status, 200,
        "though it reads the filtered profile: {profile}"
    );
    assert_eq!(profile["visibility"], json!("tenant"), "{profile}");
    // A stranger in another tenant refuses identically.
    let (status, refused_stranger) = get(&client, &base, &card, &stranger_id).await;
    assert_eq!(status, 403, "a stranger cannot export: {refused_stranger}");
    assert_eq!(
        refused["message"], refused_stranger["message"],
        "the two refusals are the same answer"
    );
}

/// 🔴 THE `.3.3.4.12.1` control: an import must be ordered against the ORIGIN
/// tenant's own authority operations, not only the importing tenant's.
///
/// `.11.3` predeclared this limit and `.12` closed half of it: with the
/// direction verbs taking their own tenant's EXCLUSIVE guard, an import was
/// fenced against the IMPORTING tenant revoking its direction and still not
/// against the ORIGIN tenant revoking its side. The import now declares both
/// keys in one sorted set, so a holder of the ORIGIN tenant's guard fences it.
///
/// ⚠️ The holder is EXCLUSIVE on the ORIGIN key, which is precisely what a
/// direction revocation takes there. Against the superseded shape this control
/// does not fail slowly — it does not block at all, because that transaction
/// never declared the origin's key.
/// `SIGNOFF-REPAIR.5.3.3` — an imported role's grant is issued by the
/// administrator whose admission the import ran under. Until this repair the
/// import minted a fresh human id as the issuer — an id naming no enrolled
/// principal — while the admitting administrator went unread.
#[tokio::test]
async fn an_imported_roles_grant_is_issued_by_the_admitting_administrator() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (status, human_a) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "issuer-a" }),
    )
    .await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let a_admin = human_a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "issuer-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, written) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes: {written}");
    let (status, human_b) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "issuer-b" }),
    )
    .await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, proposed) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose: {proposed}");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, accepted) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept: {accepted}");
    }
    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports: {exported}");
    let (status, imported) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &json!({ "tenant_id": tenant_b, "card": exported["card"], "digest": exported["digest"] }),
    )
    .await;
    assert_eq!(status, 200, "the import lands: {imported}");
    let local_role = imported["role_id"].as_str().unwrap().to_string();

    // The grant's issuer is B's administrator — and an enrolled principal.
    let issuer: String =
        sqlx::query_scalar("SELECT issuer FROM authority_grants WHERE grant_id = $1")
            .bind(format!("grt_{local_role}"))
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        issuer, b_admin,
        "the imported role's grant names the admitting administrator as its issuer"
    );
    let enrolled: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM human_principals WHERE principal_id = $1 AND tenant_id = $2)",
    )
    .bind(&issuer)
    .bind(&tenant_b)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        enrolled,
        "the issuer is a principal enrolled in the importing tenant"
    );
}

#[tokio::test]
async fn an_import_is_fenced_by_the_origin_tenants_own_guard() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let (status, a) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "fence-a" }),
    )
    .await;
    assert_eq!(status, 200, "A enrolls: {a}");
    let a_admin = a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "fence-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, _) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes");
    let (status, b) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "fence-b" }),
    )
    .await;
    assert_eq!(status, 200, "B enrolls: {b}");
    let b_admin = b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = b["tenant_id"].as_str().unwrap().to_string();
    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports");
    // Both sides propose, then both accept: an acceptance pins the
    // counterparty's terms, so it needs the counterparty's proposal on file
    // (`SIGNOFF-REPAIR.5.3.1`).
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, _) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept");
    }

    // Hold the ORIGIN tenant's key exclusively — the key its own direction
    // revocation takes. The importing tenant's key is untouched.
    let origin: reasonbraid_core::TenantId = tenant_a.parse().expect("a tenant id");
    let holder = hold(&pool, origin, tenant_transaction::GuardMode::Exclusive).await;

    let (base2, client2, admin2, body2) = (
        base.clone(),
        client.clone(),
        b_admin.clone(),
        json!({
            "tenant_id": tenant_b,
            "card": exported["card"].clone(),
            "digest": exported["digest"].as_str().unwrap(),
        }),
    );
    let request = tokio::spawn(async move {
        post(
            &client2,
            &base2,
            "/v1/profiles/cards/import",
            &admin2,
            &body2,
        )
        .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    assert!(
        !request.is_finished(),
        "the import waits on the ORIGIN tenant's guard"
    );
    let roles_mid: i64 =
        sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
            .bind(&tenant_b)
            .fetch_one(&pool)
            .await
            .expect("count");
    holder.release().await;

    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), request)
        .await
        .expect("the import completes once the origin's guard is released")
        .expect("the request task joins");
    assert_eq!(roles_mid, 0, "nothing was written while it waited: {body}");
    assert_eq!(status, 200, "and it then succeeds normally: {body}");
}

/// Hold one tenant's authority guard until released.
struct Holder {
    backend_pid: i32,
    release: tokio::sync::oneshot::Sender<()>,
    job: tokio::task::JoinHandle<()>,
}

async fn hold(
    pool: &PgPool,
    tenant: reasonbraid_core::TenantId,
    mode: tenant_transaction::GuardMode,
) -> Holder {
    let pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let job = tokio::spawn(async move {
        tenant_transaction::transact(&pool, &[(tenant, mode)], move |tx| {
            Box::pin(async move {
                let backend_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                    .fetch_one(tx.connection(tenant, mode)?)
                    .await?;
                let _ = entered_tx.send(backend_pid);
                let _ = release_rx.await;
                Ok::<(), tenant_transaction::GuardError>(())
            })
        })
        .await
        .expect("the holder's guarded transaction completes");
    });
    let backend_pid = tokio::time::timeout(std::time::Duration::from_secs(5), entered)
        .await
        .expect("the holder acquires its guard")
        .expect("the holder reports entry");
    Holder {
        backend_pid,
        release,
        job,
    }
}

impl Holder {
    async fn release(self) {
        let _ = self.release.send(());
        tokio::time::timeout(std::time::Duration::from_secs(5), self.job)
            .await
            .expect("the holder finishes")
            .expect("the holder's task joins");
    }
}

/// The HTTP import crosses the origin's guard before evaluating the bilateral
/// allowlist. Change only fixture expiry after witnessing that wait, so cached
/// BEGIN time and the post-wait database clock give opposite answers.
async fn recruitment_time_import_case(direction: Option<lock_wait::ExpireDirection>) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let (status, origin) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "clock-origin" }),
    )
    .await;
    assert_eq!(status, 200, "{origin}");
    let origin_admin = origin["principal_id"].as_str().unwrap().to_string();
    let origin_tenant = origin["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "clock-role", "tenant_id": origin_tenant }),
    )
    .await;
    assert_eq!(status, 200, "{role}");
    let role = role["principal_id"].as_str().unwrap().to_string();
    let (status, profile) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role}"),
        &role,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "{profile}");
    let (status, importer) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "clock-importer" }),
    )
    .await;
    assert_eq!(status, 200, "{importer}");
    let importer_admin = importer["principal_id"].as_str().unwrap().to_string();
    let importer_tenant = importer["tenant_id"].as_str().unwrap().to_string();
    let (status, exported) = get(&client, &base, &format!("/v1/profiles/{role}/card"), &role).await;
    assert_eq!(status, 200, "{exported}");
    let directions = [
        (&origin_admin, &origin_tenant, &importer_tenant),
        (&importer_admin, &importer_tenant, &origin_tenant),
    ];
    for (admin, tenant, remote) in directions {
        let mut proposal = json!({ "tenant_id": tenant, "remote_tenant_id": remote,
                                   "directory_visibility": false, "recruitment": true });
        if direction.is_none() {
            // Existing cases cover indefinite agreements. This positive must
            // also exercise the finite, still-live expiry predicate after a wait.
            proposal["expires_at"] = json!(UtcTimestamp::now()
                .checked_add_duration(std::time::Duration::from_secs(3_600))
                .unwrap()
                .to_rfc3339());
        }
        let (status, body) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &proposal,
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    for (admin, tenant, remote) in directions {
        let (status, body) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    if direction.is_none() {
        lock_wait::assert_finite_pair(&pool, &importer_tenant, &origin_tenant).await;
    }
    let holder = hold(
        &pool,
        origin_tenant.parse().unwrap(),
        tenant_transaction::GuardMode::Exclusive,
    )
    .await;
    let request = {
        let client = client.clone();
        let base = base.clone();
        let admin = importer_admin.clone();
        let body = json!({ "tenant_id": importer_tenant,
                           "card": exported["card"], "digest": exported["digest"] });
        tokio::spawn(async move {
            post(&client, &base, "/v1/profiles/cards/import", &admin, &body).await
        })
    };
    let observed = lock_wait::observe(&pool, holder.backend_pid, &request).await;
    let expiry = if let Some(direction) = direction {
        let (tenant, remote) = match direction {
            lock_wait::ExpireDirection::Local => (&importer_tenant, &origin_tenant),
            lock_wait::ExpireDirection::Remote => (&origin_tenant, &importer_tenant),
        };
        // A test-only clock fixture; no authority writer is bypassed in the
        // product. The pair was established through both public direction verbs.
        let expires: OffsetDateTime = sqlx::query_scalar(
            "UPDATE federation_agreements \
             SET expires_at = clock_timestamp() + interval '200 milliseconds' \
             WHERE tenant_id = $1 AND remote_tenant_id = $2 RETURNING expires_at",
        )
        .bind(tenant)
        .bind(remote)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(observed.began_at < expires, "{observed:?}, {expires}");
        let after = lock_wait::past_expiry(&pool, expires).await;
        assert!(!request.is_finished(), "the guard remains held past expiry");
        Some((expires, after))
    } else {
        None
    };
    let while_waiting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
            .bind(&importer_tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        while_waiting, 0,
        "no import writes before guard acquisition"
    );
    holder.release().await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), request)
        .await
        .expect("the import completes after the witnessed wait")
        .expect("the import request joins");
    let roles: i64 = sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
        .bind(&importer_tenant)
        .fetch_one(&pool)
        .await
        .unwrap();
    let imports: i64 = sqlx::query_scalar("SELECT count(*) FROM card_imports WHERE tenant_id = $1")
        .bind(&importer_tenant)
        .fetch_one(&pool)
        .await
        .unwrap();
    if direction.is_some() {
        assert_eq!(status, 403,
            "expired {direction:?} must refuse after observed backend {} BEGIN {} / expiry {expiry:?}; roles={roles}, imports={imports}, body={body}",
            observed.backend_pid, observed.began_at);
        assert_eq!(body["code"], "unauthorized", "{body}");
        assert!(body["message"]
            .as_str()
            .unwrap()
            .contains("no effective federation agreement"));
        assert_eq!(
            (roles, imports),
            (0, 0),
            "expired consent creates no identity"
        );
    } else {
        assert_eq!(
            status, 200,
            "a live pair remains usable after the wait: {body}"
        );
        assert_eq!((roles, imports), (1, 1));
        assert!(body["role_id"].as_str().unwrap().starts_with("rol_"));
    }
}

#[tokio::test]
async fn recruitment_time_import_refuses_expired_importer_after_guard_wait() {
    recruitment_time_import_case(Some(lock_wait::ExpireDirection::Local)).await;
}

#[tokio::test]
async fn recruitment_time_import_refuses_expired_origin_after_guard_wait() {
    recruitment_time_import_case(Some(lock_wait::ExpireDirection::Remote)).await;
}

#[tokio::test]
async fn recruitment_time_import_keeps_live_pair_after_guard_wait() {
    recruitment_time_import_case(None).await;
}

/// 🔴 `SIGNOFF-REPAIR.11.45` — an imported claim's confidence. A role's own
/// profile write may declare only `self_asserted`: the higher levels are an
/// owner's attestation or better, never self-granted (§10.1). The import wrote
/// `card.profile` verbatim, and a card is authenticated by nothing but a digest
/// of its own bytes, which its assembler computes, so an importing
/// administrator under an agreement could land `certified` claims no certifier
/// issued. The forged card here is the origin's own export with one claim
/// raised and its digest recomputed, exactly what any holder of a card can do.
#[tokio::test]
async fn an_imported_claim_lands_self_asserted_whatever_the_card_says() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let (status, human_a) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "forge-a" }),
    )
    .await;
    assert_eq!(status, 200, "A enrolls: {human_a}");
    let a_admin = human_a["principal_id"].as_str().unwrap().to_string();
    let tenant_a = human_a["tenant_id"].as_str().unwrap().to_string();
    let (status, role) = enroll(
        &client,
        &base,
        json!({ "kind": "role", "name": "forge-role", "tenant_id": tenant_a }),
    )
    .await;
    assert_eq!(status, 200, "the role enrolls: {role}");
    let role_id = role["principal_id"].as_str().unwrap().to_string();
    let (status, written) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}"),
        &role_id,
        &sample_profile(),
    )
    .await;
    assert_eq!(status, 200, "the profile writes: {written}");
    let (status, human_b) = enroll(
        &client,
        &base,
        json!({ "kind": "human", "name": "forge-b" }),
    )
    .await;
    assert_eq!(status, 200, "B enrolls: {human_b}");
    let b_admin = human_b["principal_id"].as_str().unwrap().to_string();
    let tenant_b = human_b["tenant_id"].as_str().unwrap().to_string();
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, proposed) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({
                "tenant_id": tenant,
                "remote_tenant_id": remote,
                "directory_visibility": false,
                "recruitment": true,
            }),
        )
        .await;
        assert_eq!(status, 200, "the propose: {proposed}");
    }
    for (admin, tenant, remote) in [
        (&a_admin, &tenant_a, &tenant_b),
        (&b_admin, &tenant_b, &tenant_a),
    ] {
        let (status, accepted) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "the accept: {accepted}");
    }

    let (status, exported) = get(
        &client,
        &base,
        &format!("/v1/profiles/{role_id}/card"),
        &role_id,
    )
    .await;
    assert_eq!(status, 200, "the card exports: {exported}");
    let mut forged = exported["card"].clone();
    forged["profile"]["capabilities"][0]["confidence"] = json!("certified");
    let typed: reasonbraid_server::cards::AgentCard =
        serde_json::from_value(forged.clone()).expect("the forged card is a card");
    let digest = reasonbraid_server::cards::digest_of(&typed).expect("its digest");
    let (status, imported) = post(
        &client,
        &base,
        "/v1/profiles/cards/import",
        &b_admin,
        &json!({ "tenant_id": tenant_b, "card": forged, "digest": digest }),
    )
    .await;
    assert_eq!(status, 200, "the forged card imports: {imported}");
    let local = imported["role_id"]
        .as_str()
        .expect("the local role")
        .to_string();
    let (status, profile) = get(&client, &base, &format!("/v1/profiles/{local}"), &b_admin).await;
    assert_eq!(status, 200, "the imported profile reads: {profile}");
    let confidence = profile["capabilities"][0]["confidence"]
        .as_str()
        .or_else(|| profile["profile"]["capabilities"][0]["confidence"].as_str())
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        confidence, "self_asserted",
        "the card said `certified`, and an import cannot attest: {profile}"
    );
}
