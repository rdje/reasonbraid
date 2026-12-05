//! The tenant import (`PHASE-8.5.4.4.4`, `REASONBRAID-DOC-0214`): the ladder's
//! rungs 4 and 5 and the write, run against bundles this site's own export
//! produced and then altered one fact at a time, so every refusal is shown
//! against the one change that earns it.
//!
//! Run with `scripts/run_pg_tests.sh tenant_import` locally or the `pg-tests`
//! CI job. Without `DATABASE_URL` it skips, so `make check` stays green offline.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

use std::net::SocketAddr;
use std::sync::OnceLock;

use reasonbraid_core::{ClientContext, CommandEnvelope, RequestId, PROTOCOL_VERSION};
use reasonbraid_server::snapshots::{self, Citer, SnapshotSubmission};
use reasonbraid_server::tenant_import::{
    check_dependencies, check_schema, import, order, ImportError, Refusal, Written,
};
use reasonbraid_server::{api_router, tenant_export, PRINCIPAL_HEADER};
use serde_json::{json, Value};
use sqlx::PgPool;

static IMPORT_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    IMPORT_LOCK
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
            "site_audit",
            "profile_versions",
            "agent_profiles",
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
            "node_enroll_audit",
            "node_keys",
            "node_certificates",
            "server_ca",
            "node_leases",
            "runs",
            "incarnations",
            "node_ambiguous_attempts",
            "node_proof_nonces",
            "nodes",
            "hosts",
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
            "snapshot_objects",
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
        let router = api_router(pool.clone());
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

async fn citizen(base: &str, name: &str) -> Citer {
    let response = reqwest::Client::new()
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({ "kind": "human", "name": name }))
        .send()
        .await
        .expect("enroll request");
    assert_eq!(response.status().as_u16(), 200, "the human enrols");
    let body: Value = response.json().await.expect("enroll json");
    Citer {
        tenant_id: body["tenant_id"].as_str().unwrap().to_owned(),
        principal: body["principal_id"].as_str().unwrap().to_owned(),
    }
}

/// A registered reference and a snapshot of `bytes` cited by `citer`, through
/// the product's own writers: the snapshot, its raw bytes, the reference and
/// the citation. `receipt` is the provider receipt, a NOT NULL `jsonb` column.
async fn evidence(
    pool: &PgPool,
    base: &str,
    citer: &Citer,
    locator: &str,
    bytes: &[u8],
    receipt: Value,
) {
    let response = reqwest::Client::new()
        .post(format!("{base}/v1/resources"))
        .header(PRINCIPAL_HEADER, &citer.principal)
        .json(&json!({ "original_locator": locator, "scheme": "git" }))
        .send()
        .await
        .expect("resource request");
    assert_eq!(response.status().as_u16(), 200, "the reference registers");
    let registered: Value = response.json().await.expect("resource json");
    let submission = SnapshotSubmission {
        reference_id: registered["resource_id"].as_str().unwrap().to_owned(),
        original_locator: locator.to_owned(),
        final_locator: locator.to_owned(),
        resolver_id: "r1-git-fetcher".to_owned(),
        resolver_version: "0.1.0".to_owned(),
        network_class: "public".to_owned(),
        auth_class: "none".to_owned(),
        provider_receipt: receipt,
        immutable_source_version: None,
        raw_digest: reasonbraid_server::fetcher::digest_sha256_hex(bytes),
        byte_length: bytes.len() as i64,
        media_type: "text/plain".to_owned(),
        storage_class: "standard".to_owned(),
        retention_class: "standard".to_owned(),
        extraction_version: None,
        quarantine_status: "none".to_owned(),
        redactions: json!([]),
        disclosure_policy: json!({}),
        license: None,
        fresh_until: None,
    };
    snapshots::submit(
        pool,
        &submission,
        bytes,
        reasonbraid_core::UtcTimestamp::now(),
        citer,
    )
    .await
    .expect("the snapshot lands");
}

async fn site_version(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .expect("the schema version")
}

/// A thread `citer` creates through the command API: its event and its state.
async fn thread(base: &str, citer: &Citer) {
    classified_thread(base, citer, None).await;
}

/// A thread created through the product's own verb, with `classification` when
/// given; its id.
async fn classified_thread(base: &str, citer: &Citer, classification: Option<&str>) -> String {
    let mut body = json!({ "tenant_id": citer.tenant_id, "subject": "the tenant's question",
                           "objective": "a thread that must survive the move" });
    if let Some(classification) = classification {
        body["classification"] = json!(classification);
    }
    let envelope = CommandEnvelope {
        protocol_version: PROTOCOL_VERSION.to_string(),
        operation: "thread.create".to_string(),
        request_id: RequestId::new(),
        idempotency_key: format!("import-{}", uuid::Uuid::now_v7()),
        expected_aggregate_version: None,
        body,
        authority_context: None,
        client_context: ClientContext::default(),
        extensions: None,
    };
    let created: Value = reqwest::Client::new()
        .post(format!("{base}/v1/threads"))
        .header(PRINCIPAL_HEADER, &citer.principal)
        .json(&envelope)
        .send()
        .await
        .expect("create a thread")
        .json()
        .await
        .expect("thread json");
    created["thread_id"]
        .as_str()
        .unwrap_or_else(|| panic!("a created thread: {created}"))
        .to_owned()
}

/// One enrolled tenant with a thread, one use of its invite quota and one
/// piece of cited evidence whose provider receipt is JSON `null`, exported by
/// this site's own export: the bundle's body, unsealed (rungs 1-3 are the
/// operator act's).
async fn exported(pool: &PgPool, base: &str) -> (String, Value) {
    let citer = citizen(base, "import-a").await;
    thread(base, &citer).await;
    evidence(
        pool,
        base,
        &citer,
        "https://git.example.invalid/import-a.git#main",
        b"tenant a's evidence",
        Value::Null,
    )
    .await;
    let tenant = citer.tenant_id;
    sqlx::query("INSERT INTO quota_events (quota_id, kind) VALUES ($1, 'use')")
        .bind(format!("quo_{tenant}_invites"))
        .execute(pool)
        .await
        .expect("seed a quota event");
    let rows = tenant_export::collect(pool, &tenant)
        .await
        .expect("the export collects");
    let body = tenant_export::body(
        &tenant,
        site_version(pool).await,
        "2026-09-29T00:00:00Z",
        &format!("ed25519:{}", "0".repeat(64)),
        &rows,
    );
    (tenant, body)
}

fn refused(result: Result<(), ImportError>) -> Refusal {
    match result {
        Err(ImportError::Refused(refusal)) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `PHASE-8.5.4.4.4.1` — rung 4 reads only this site's own shape: its format,
/// its EXACT schema version, exactly the tables it carries, and rows whose
/// columns are exactly each table's less the ones the database assigns.
#[tokio::test]
async fn rung_four_reads_only_this_sites_own_shape() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (_tenant, bundle) = exported(&pool, &server.base()).await;
    let site = site_version(&pool).await;
    let mut connection = pool.acquire().await.expect("a connection");
    check_schema(&mut connection, &bundle)
        .await
        .expect("this site's own export is read");

    let mut other = bundle.clone();
    other["format"] = json!("reasonbraid.tenant-export/2");
    assert_eq!(
        refused(check_schema(&mut connection, &other).await),
        Refusal::Format("reasonbraid.tenant-export/2".to_owned())
    );

    for version in [site - 1, site + 1] {
        let mut other = bundle.clone();
        other["manifest"]["schema_version"] = json!(version);
        assert_eq!(
            refused(check_schema(&mut connection, &other).await),
            Refusal::SchemaVersion {
                bundle: Some(version),
                site
            },
            "an older bundle is refused as well as a newer one"
        );
    }
    let mut other = bundle.clone();
    other["manifest"]
        .as_object_mut()
        .unwrap()
        .remove("schema_version");
    assert_eq!(
        refused(check_schema(&mut connection, &other).await),
        Refusal::SchemaVersion { bundle: None, site }
    );

    let mut other = bundle.clone();
    other["rows"].as_object_mut().unwrap().remove("tenants");
    other["rows"]["hosts"] = json!([]);
    assert_eq!(
        refused(check_schema(&mut connection, &other).await),
        Refusal::Tables {
            missing: vec!["tenants".to_owned()],
            unexpected: vec!["hosts".to_owned()]
        }
    );

    let mut other = bundle.clone();
    other["rows"]["usage_quotas"] = json!({});
    assert_eq!(
        refused(check_schema(&mut connection, &other).await),
        Refusal::Rows {
            table: "usage_quotas".to_owned()
        }
    );

    let mut other = bundle.clone();
    let row = other["rows"]["tenants"][0].as_object_mut().unwrap();
    row.insert("note".to_owned(), json!("carried beside the columns"));
    row.remove("tenant_id");
    assert_eq!(
        refused(check_schema(&mut connection, &other).await),
        Refusal::Columns {
            table: "tenants".to_owned(),
            missing: vec!["tenant_id".to_owned()],
            unexpected: vec!["note".to_owned()]
        }
    );

    // A key this site's sequence assigns is this site's to assign.
    let mut other = bundle.clone();
    other["rows"]["quota_events"][0]["event_id"] = json!(1);
    assert_eq!(
        refused(check_schema(&mut connection, &other).await),
        Refusal::Columns {
            table: "quota_events".to_owned(),
            missing: vec![],
            unexpected: vec!["event_id".to_owned()]
        }
    );
}

/// `PHASE-8.5.4.4.4.2` — rung 5 recomputes what the rows depend on and refuses
/// what neither the bundle nor this site holds: every missing named dependency
/// in one refusal, then a foreign key nothing satisfies, then an object whose
/// bytes are not its digest's. A key this site holds and the bundle does not is
/// satisfied here.
#[tokio::test]
async fn rung_five_refuses_what_neither_the_bundle_nor_this_site_holds() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (tenant, bundle) = exported(&pool, &server.base()).await;
    let mut connection = pool.acquire().await.expect("a connection");
    check_dependencies(&mut connection, &bundle)
        .await
        .expect("this site's own export depends only on what it holds");

    let mut other = bundle.clone();
    other["rows"]["evidence_snapshots"][0]["resolver_id"] = json!("r9-unknown-fetcher");
    let push = |other: &mut Value, table: &str, row: Value| {
        other["rows"][table].as_array_mut().unwrap().push(row);
    };
    push(
        &mut other,
        "routing_resolutions",
        json!({"rule_id": "rule_simple"}),
    );
    push(
        &mut other,
        "routing_resolutions",
        json!({"rule_id": "rule_unknown"}),
    );
    push(
        &mut other,
        "aggregate_state",
        json!({"state": {"workflow_profile": "quick_advice",
        "workflow_steps": ["solicit", "synthesize", "decide"]}}),
    );
    push(
        &mut other,
        "aggregate_state",
        json!({"state": {"workflow_profile": "quick_advice"}}),
    );
    push(
        &mut other,
        "aggregate_state",
        json!({"state": {"workflow_profile": "quick_advice",
        "workflow_steps": ["solicit"]}}),
    );
    push(
        &mut other,
        "federation_agreements",
        json!({"tenant_id": tenant, "remote_tenant_id": "ten_elsewhere"}),
    );
    push(
        &mut other,
        "card_imports",
        json!({"tenant_id": tenant, "origin_tenant_id": tenant}),
    );
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        Refusal::MissingDependencies {
            resolvers: vec!["r9-unknown-fetcher".to_owned()],
            routing_rules: vec!["rule_unknown".to_owned()],
            workflow_profiles: vec![r#"quick_advice ["solicit"]"#.to_owned()],
            tenants: vec!["ten_elsewhere".to_owned()],
        },
        "every missing dependency at once; a held rule, a held profile with its steps, a legacy state without steps and the tenant itself pass"
    );

    // One kind missing at a time: each alone refuses, and names only itself.
    let only = |kind: &str, name: &str| {
        let named = |wanted: &str| {
            if kind == wanted {
                vec![name.to_owned()]
            } else {
                vec![]
            }
        };
        Refusal::MissingDependencies {
            resolvers: named("resolvers"),
            routing_rules: named("routing_rules"),
            workflow_profiles: named("workflow_profiles"),
            tenants: named("tenants"),
        }
    };
    let mut other = bundle.clone();
    other["rows"]["evidence_snapshots"][0]["resolver_id"] = json!("r9-unknown-fetcher");
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        only("resolvers", "r9-unknown-fetcher")
    );
    let mut other = bundle.clone();
    push(
        &mut other,
        "routing_resolutions",
        json!({"rule_id": "rule_unknown"}),
    );
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        only("routing_rules", "rule_unknown")
    );
    let mut other = bundle.clone();
    push(
        &mut other,
        "aggregate_state",
        json!({"state": {"workflow_profile": "quick_advice",
        "workflow_steps": ["solicit"]}}),
    );
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        only("workflow_profiles", r#"quick_advice ["solicit"]"#)
    );
    let mut other = bundle.clone();
    push(
        &mut other,
        "federation_agreements",
        json!({"tenant_id": tenant, "remote_tenant_id": "ten_elsewhere"}),
    );
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        only("tenants", "ten_elsewhere")
    );

    let mut other = bundle.clone();
    other["rows"]["evidence_snapshots"] = json!([]);
    check_dependencies(&mut connection, &other)
        .await
        .expect("a snapshot this site holds satisfies the citation's key");

    let mut other = bundle.clone();
    other["rows"]["evidence_citations"][0]["snapshot_id"] = json!("snp_nowhere");
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        Refusal::MissingReferences {
            constraint: "evidence_citations_snapshot_id_fkey".to_owned(),
            table: "evidence_citations".to_owned(),
            keys: vec![r#"{"snapshot_id":"snp_nowhere"}"#.to_owned()],
        }
    );

    let mut other = bundle.clone();
    let digest = other["rows"]["snapshot_objects"][0]["digest"]
        .as_str()
        .unwrap()
        .to_owned();
    other["rows"]["snapshot_objects"][0]["bytes"] = json!("\\x00");
    assert_eq!(
        refused(check_dependencies(&mut connection, &other).await),
        Refusal::ObjectDigest {
            digests: vec![digest]
        }
    );
}

/// Remove one tenant from this database, children first: every carried row the
/// bundle holds, matched by its exported form, and the rows bound to this site
/// that point at them. Test scaffolding for the round trip: the product has no
/// tenant removal. Runs as the fixture's superuser, so row-level security does
/// not hide rows from it.
async fn remove(pool: &PgPool, tenant: &str, bundle: &Value) {
    for sql in [
        "DELETE FROM outbox_delivery WHERE event_id IN \
         (SELECT event_id FROM event_log WHERE tenant_id = $1)",
        "DELETE FROM outbox WHERE tenant_id = $1",
        "DELETE FROM mcp_listen_state WHERE tenant_id = $1",
        "DELETE FROM tenant_bootstrap_requests WHERE tenant_id = $1",
        "DELETE FROM idempotency WHERE tenant_id = $1",
    ] {
        sqlx::query(sql)
            .bind(tenant)
            .execute(pool)
            .await
            .unwrap_or_else(|error| panic!("{sql}: {error}"));
    }
    let mut connection = pool.acquire().await.expect("a connection");
    let tables = order(&mut connection).await.expect("the write order");
    let assigned = tenant_export::assigned(&mut connection)
        .await
        .expect("the assigned columns");
    for table in tables.iter().rev() {
        sqlx::query(&format!(
            "DELETE FROM public.{table} t \
             WHERE (to_jsonb(t) - $2::TEXT[]) IN (SELECT jsonb_array_elements($1))"
        ))
        .bind(&bundle["rows"][table.as_str()])
        .bind(assigned.get(table).cloned().unwrap_or_default())
        .execute(&mut *connection)
        .await
        .unwrap_or_else(|error| panic!("remove {table}: {error}"));
    }
    let left = tenant_export::collect(pool, tenant)
        .await
        .expect("the export collects");
    assert!(
        left.values().all(Vec::is_empty),
        "the tenant is gone: {left:?}"
    );
}

async fn present(connection: &mut sqlx::PgConnection, tenant: &str) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM tenants WHERE tenant_id = $1)")
        .bind(tenant)
        .fetch_one(connection)
        .await
        .expect("presence")
}

fn refused_write(result: Result<Written, ImportError>) -> Refusal {
    match result {
        Err(ImportError::Refused(refusal)) => refusal,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `PHASE-8.5.4.4.4.3` — a tenant exported, removed and imported again reads
/// back row for row as it was exported, its thread and events, its evidence
/// with the bytes, and a provider receipt that was JSON `null` in a NOT NULL
/// column. A second import of the tenant, now present, is refused.
#[tokio::test]
async fn a_removed_tenant_is_written_back_exactly_as_exported() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (tenant, bundle) = exported(&pool, &server.base()).await;
    for table in [
        "aggregate_state",
        "event_log",
        "evidence_snapshots",
        "quota_events",
    ] {
        assert!(
            !bundle["rows"][table].as_array().unwrap().is_empty(),
            "the export holds {table}"
        );
    }
    assert_eq!(
        bundle["rows"]["evidence_snapshots"][0]["provider_receipt"],
        Value::Null
    );
    remove(&pool, &tenant, &bundle).await;

    let mut tx = pool.begin().await.expect("a transaction");
    let written = import(&mut tx, &bundle)
        .await
        .expect("the removed tenant imports");
    tx.commit().await.expect("the import commits");
    assert_eq!(written.inserted.get("tenants"), Some(&1));
    assert_eq!(
        written.inserted.values().sum::<u64>() as usize,
        bundle["rows"]
            .as_object()
            .unwrap()
            .values()
            .map(|rows| rows.as_array().unwrap().len())
            .sum::<usize>(),
        "every row was written: nothing of the removed tenant was left to keep"
    );
    let back = tenant_export::collect(&pool, &tenant)
        .await
        .expect("the export collects");
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        bundle["rows"],
        "the tenant reads back row for row"
    );

    let mut tx = pool.begin().await.expect("a transaction");
    assert_eq!(
        refused_write(import(&mut tx, &bundle).await),
        Refusal::TenantPresent {
            tenant: tenant.clone()
        },
        "a present tenant is refused, never merged"
    );
    tx.rollback().await.expect("rollback");
}

#[tokio::test]
async fn a_restored_peer_broadcast_keeps_its_receipt_and_participation() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let tenant = citizen(&base, "broadcast-import").await.tenant_id;
    let role = async |name| {
        client
            .post(format!("{base}/v1/enrollments"))
            .json(&json!({"kind":"role", "tenant_id":tenant, "name":name, "actions":["message_send"]}))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()["principal_id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let sender = role("sender").await;
    let receiver = role("receiver").await;
    let opted_out = role("opted-out").await;
    sqlx::query("UPDATE agent_roles SET mailbox_broadcasts_enabled = FALSE WHERE role_id = $1")
        .bind(&opted_out)
        .execute(&pool)
        .await
        .unwrap();
    let request = json!({"body":"A durable broadcast.", "idempotency_key":"import-broadcast"});
    let broadcast = async || {
        let response = client
            .post(format!("{base}/v1/messages/broadcast"))
            .header(PRINCIPAL_HEADER, &sender)
            .json(&request)
            .send()
            .await
            .unwrap();
        (
            response.status().as_u16(),
            response.json::<Value>().await.unwrap(),
        )
    };
    let (status, mut receipt) = broadcast().await;
    assert_eq!(status, 201);
    assert_eq!(receipt["deliveries"].as_array().unwrap().len(), 1);
    assert_eq!(receipt["deliveries"][0]["recipient_role"], receiver);
    let rows = tenant_export::collect(&pool, &tenant).await.unwrap();
    let bundle = tenant_export::body(
        &tenant,
        site_version(&pool).await,
        "2026-12-02T00:00:00Z",
        &format!("ed25519:{}", "0".repeat(64)),
        &rows,
    );
    remove(&pool, &tenant, &bundle).await;
    let mut tx = pool.begin().await.unwrap();
    let written = import(&mut tx, &bundle).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(written.inserted.get("mailbox_broadcast_receipts"), Some(&1));
    assert_eq!(tenant_export::collect(&pool, &tenant).await.unwrap(), rows);

    receipt["replayed"] = json!(true);
    assert_eq!(broadcast().await, (200, receipt));
    assert_eq!(tenant_export::collect(&pool, &tenant).await.unwrap(), rows);
}

/// `PHASE-8.5.4.4.4.3` — a write that cannot land exactly is refused by name
/// and leaves the caller's transaction usable with nothing of the import in it:
/// shared content this site already holds DIFFERENTLY is kept and the read-back
/// refuses; a reference this site holds under another id is kept on its unique
/// key and the snapshot pointing at the bundle's id breaks this site's key; a
/// row the bundle carries twice lands once and the read-back counts the second
/// missing; a value the column cannot hold is refused naming it.
#[tokio::test]
async fn a_write_that_cannot_land_exactly_is_refused_and_rolled_back() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (tenant, bundle) = exported(&pool, &server.base()).await;
    remove(&pool, &tenant, &bundle).await;
    let mut object = bundle["rows"]["snapshot_objects"][0].clone();
    object["stored_at"] = json!("2001-01-01T00:00:00+00:00");
    sqlx::query(
        "INSERT INTO snapshot_objects SELECT * FROM jsonb_populate_record(NULL::snapshot_objects, $1)",
    )
    .bind(&object)
    .execute(&pool)
    .await
    .expect("plant a different copy of the object");
    let mut tx = pool.begin().await.expect("a transaction");
    assert_eq!(
        refused_write(import(&mut tx, &bundle).await),
        Refusal::ReadBack {
            table: "snapshot_objects".to_owned(),
            missing: 1
        }
    );
    assert!(
        !present(&mut tx, &tenant).await,
        "nothing of the import stays"
    );
    tx.commit().await.expect("the transaction is still usable");
    assert!(!present(&mut pool.acquire().await.unwrap(), &tenant).await);
    sqlx::query("DELETE FROM snapshot_objects WHERE digest = $1")
        .bind(object["digest"].as_str())
        .execute(&pool)
        .await
        .expect("remove the planted object");

    let mut reference = bundle["rows"]["resource_references"][0].clone();
    reference["resource_id"] = json!("res_held_here_under_another_id");
    sqlx::query(
        "INSERT INTO resource_references \
         SELECT * FROM jsonb_populate_record(NULL::resource_references, $1)",
    )
    .bind(&reference)
    .execute(&pool)
    .await
    .expect("plant the reference under another id");
    let mut tx = pool.begin().await.expect("a transaction");
    assert_eq!(
        refused_write(import(&mut tx, &bundle).await),
        Refusal::Constraint {
            table: "evidence_snapshots".to_owned(),
            constraint: "evidence_snapshots_reference_id_fkey".to_owned()
        }
    );
    assert!(
        !present(&mut tx, &tenant).await,
        "nothing of the import stays"
    );
    tx.commit().await.expect("the transaction is still usable");
    sqlx::query("DELETE FROM resource_references WHERE resource_id = $1")
        .bind(reference["resource_id"].as_str())
        .execute(&pool)
        .await
        .expect("remove the planted reference");

    let mut twice = bundle.clone();
    let row = twice["rows"]["tenants"][0].clone();
    twice["rows"]["tenants"].as_array_mut().unwrap().push(row);
    let mut tx = pool.begin().await.expect("a transaction");
    assert_eq!(
        refused_write(import(&mut tx, &twice).await),
        Refusal::ReadBack {
            table: "tenants".to_owned(),
            missing: 1
        },
        "each bundle row is matched against one held row"
    );
    assert!(
        !present(&mut tx, &tenant).await,
        "nothing of the import stays"
    );
    tx.rollback().await.expect("rollback");

    let mut malformed = bundle.clone();
    malformed["rows"]["tenants"][0]["created_at"] = json!("soon");
    let mut tx = pool.begin().await.expect("a transaction");
    assert_eq!(
        refused_write(import(&mut tx, &malformed).await),
        Refusal::Value {
            table: "tenants".to_owned(),
            message: r#"invalid input syntax for type timestamp with time zone: "soon""#.to_owned()
        }
    );
    tx.commit().await.expect("the transaction is still usable");
    assert!(!present(&mut pool.acquire().await.unwrap(), &tenant).await);
}

/// The audit row an operator refusal wrote: its outcome, reason and target.
async fn audited(pool: &PgPool, audit_id: &str) -> (String, String, Value) {
    sqlx::query_as("SELECT outcome, reason, target FROM site_audit WHERE audit_id = $1")
        .bind(audit_id)
        .fetch_one(pool)
        .await
        .expect("the act is audited")
}

/// The act refused under `code`: the refusal's audit row, which says `denied`
/// under the same code.
async fn refused_act(
    pool: &PgPool,
    result: Result<
        reasonbraid_server::site_authority::Receipt,
        reasonbraid_server::site_authority::Error,
    >,
    code: &str,
) -> Value {
    match result {
        Err(reasonbraid_server::site_authority::Error::Refused { reason, audit_id }) => {
            assert_eq!(reason, code);
            let (outcome, audited_reason, target) = audited(pool, &audit_id).await;
            assert_eq!(
                (outcome.as_str(), audited_reason.as_str()),
                ("denied", code)
            );
            target
        }
        other => panic!("expected the import refused as {code}, got {other:?}"),
    }
}

/// `PHASE-8.5.4.4.5.1` — the operator act climbs the ladder in order and stops
/// at the first rung that refuses, auditing each refusal under its code: bytes
/// that are not a bundle, a changed row (rung 1), a key this site does not
/// trust (rung 3), a tenant already here (rung 6). Trusted and removed, the
/// tenant imports, audited with the rows written, and reads back as exported.
#[tokio::test]
async fn the_operator_act_audits_every_rung_and_imports_a_trusted_bundle() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (tenant, _) = exported(&pool, &server.base()).await;
    let fixture =
        reasonbraid_core::fixture::Fixture::create("tenant-import-act", "identity").unwrap();
    let identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("export.pk8"))
        .expect("an export identity");
    let reason = |text: &str| reasonbraid_server::site_authority::Reason::new(text).unwrap();
    let (_, bytes) = reasonbraid_server::site_authority::export_tenant(
        &pool,
        &tenant,
        &identity,
        &reason("export the tenant the act imports"),
    )
    .await
    .expect("the tenant exports");
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    let import = |bytes: Vec<u8>| {
        let pool = pool.clone();
        async move {
            reasonbraid_server::site_authority::import_tenant(
                &pool,
                &bytes,
                &reasonbraid_server::site_authority::Reason::new("import the tenant").unwrap(),
            )
            .await
        }
    };

    refused_act(
        &pool,
        import(b"not a bundle".to_vec()).await,
        "bundle_malformed",
    )
    .await;
    let mut damaged = bundle.clone();
    damaged["rows"]["tenants"][0]["name"] = json!("a name the export never wrote");
    let target = refused_act(
        &pool,
        import(serde_json::to_vec(&damaged).unwrap()).await,
        "bundle_digest",
    )
    .await;
    assert!(
        target["refusal"]
            .as_str()
            .is_some_and(|text| text.ends_with("no longer match the manifest: tenants")),
        "the damaged table, and only it, is named: {target}"
    );
    let target = refused_act(&pool, import(bytes.clone()).await, "exporter_untrusted").await;
    assert_eq!(target["exporter_key"], json!(identity.public_key()));
    assert_eq!(target["digest"], bundle["digest"]);

    reasonbraid_server::site_authority::trust_exporter(
        &pool,
        &identity.public_key(),
        &reason("the exporting site is this one"),
    )
    .await
    .expect("the exporter is trusted");
    refused_act(&pool, import(bytes.clone()).await, "tenant_present").await;

    remove(&pool, &tenant, &bundle).await;
    let receipt = import(bytes.clone())
        .await
        .expect("the removed tenant imports");
    let (outcome, audited_reason, target) = audited(&pool, &receipt.audit_id).await;
    assert_eq!(
        (outcome.as_str(), audited_reason.as_str()),
        ("applied", "imported")
    );
    assert_eq!(target["tenant_id"], json!(tenant));
    assert_eq!(target["digest"], bundle["digest"]);
    assert_eq!(target["inserted"]["tenants"], json!(1));
    assert_eq!(
        target["rows"].as_u64().unwrap() as usize,
        bundle["rows"]
            .as_object()
            .unwrap()
            .values()
            .map(|rows| rows.as_array().unwrap().len())
            .sum::<usize>()
    );
    let back = tenant_export::collect(&pool, &tenant)
        .await
        .expect("the export collects");
    assert_eq!(serde_json::to_value(&back).unwrap(), bundle["rows"]);

    // A key trusted once and then revoked is refused at rung 3, before the
    // tenant's presence is even asked.
    reasonbraid_server::site_authority::revoke_exporter(
        &pool,
        &identity.public_key(),
        &reason("the exporting site is retired"),
    )
    .await
    .expect("the exporter is revoked");
    refused_act(&pool, import(bytes.clone()).await, "exporter_untrusted").await;
}

/// `PHASE-8.5.4.5.1` — the exit, between two sites. Every other round trip
/// imports the tenant back into the database it left; an exit arrives at a site
/// whose rows were never the tenant's. Site A (this database) exports through
/// the operator act; site B, a second database on the verified server migrated
/// from empty, trusts A's key and imports through the act; B's own export
/// carries the same rows and the same per-table digests as A's bundle.
#[tokio::test]
async fn a_tenant_leaves_one_site_and_arrives_at_another_unchanged() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let (tenant, _) = exported(&pool, &server.base()).await;
    let fixture = reasonbraid_core::fixture::Fixture::create("tenant-exit", "identities").unwrap();
    let reason = |text: &str| reasonbraid_server::site_authority::Reason::new(text).unwrap();
    let a_identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("a.pk8"))
        .expect("site A's export identity");
    let (_, bytes) = reasonbraid_server::site_authority::export_tenant(
        &pool,
        &tenant,
        &a_identity,
        &reason("the tenant leaves site A"),
    )
    .await
    .expect("site A exports the tenant");
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();

    // Site B, created on the verified server so a reused port cannot send
    // these administrative statements elsewhere; its name is a fixed prefix
    // and a v7 UUID in hex.
    let site_b = format!("rb_exit_site_b_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE DATABASE {site_b}"))
        .execute(&pool)
        .await
        .expect("create site B");
    let options = pool.connect_options();
    let b = PgPool::connect(&format!(
        "postgres://{}@{}:{}/{site_b}",
        options.get_username(),
        options.get_host(),
        options.get_port()
    ))
    .await
    .expect("connect to site B");
    sqlx::migrate!("../../migrations")
        .run(&b)
        .await
        .expect("site B is migrated from empty");
    let absent: bool =
        sqlx::query_scalar("SELECT NOT EXISTS (SELECT 1 FROM tenants WHERE tenant_id = $1)")
            .bind(&tenant)
            .fetch_one(&b)
            .await
            .unwrap();
    assert!(absent, "site B never held the tenant");

    reasonbraid_server::site_authority::trust_exporter(
        &b,
        &a_identity.public_key(),
        &reason("site A's operator gave this key"),
    )
    .await
    .expect("site B trusts site A's key");
    let receipt = reasonbraid_server::site_authority::import_tenant(
        &b,
        &bytes,
        &reason("the tenant arrives from site A"),
    )
    .await
    .expect("site B imports the tenant");
    assert_eq!(receipt.result["tenant_id"], json!(tenant));
    assert_eq!(receipt.result["digest"], bundle["digest"]);

    let b_identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("b.pk8"))
        .expect("site B's export identity");
    let (_, again) = reasonbraid_server::site_authority::export_tenant(
        &b,
        &tenant,
        &b_identity,
        &reason("site B exports what arrived"),
    )
    .await
    .expect("site B exports the tenant");
    let again: Value = serde_json::from_slice(&again).unwrap();
    assert_eq!(
        again["rows"], bundle["rows"],
        "row for row, table for table"
    );
    assert_eq!(
        again["manifest"]["tables"], bundle["manifest"]["tables"],
        "every table's count and digest unchanged"
    );
    assert_ne!(
        again["manifest"]["exporter_key"], bundle["manifest"]["exporter_key"],
        "sealed by site B's own key"
    );

    b.close().await;
    sqlx::query(&format!("DROP DATABASE {site_b}"))
        .execute(&pool)
        .await
        .expect("drop site B");
}

/// `SIGNOFF-REPAIR.11.74.1` — a thread classified `confidential` keeps its tenant
/// from leaving: the classification's export control binds at any export-capable
/// surface, none is built, and a classification without its control is never a
/// silent `general` (ADR-034). A tenant whose threads are all `general` exports;
/// one `confidential` thread refuses the export by the thread's id, through the
/// library and through the audited operator act.
#[tokio::test]
async fn a_confidential_thread_keeps_its_tenant_from_leaving() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let citer = citizen(&server.base(), "confidential-exit").await;
    classified_thread(&server.base(), &citer, None).await;
    tenant_export::collect(&pool, &citer.tenant_id)
        .await
        .expect("a tenant of general threads exports");
    let secret = classified_thread(&server.base(), &citer, Some("confidential")).await;
    match tenant_export::collect(&pool, &citer.tenant_id).await {
        Err(tenant_export::CollectError::Confidential(threads)) => {
            assert_eq!(threads, vec![secret.clone()]);
        }
        other => panic!("expected the confidential thread refused, got {other:?}"),
    }
    let fixture =
        reasonbraid_core::fixture::Fixture::create("tenant-export-confidential", "identity")
            .unwrap();
    let identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("export.pk8"))
        .expect("an export identity");
    let result = reasonbraid_server::site_authority::export_tenant(
        &pool,
        &citer.tenant_id,
        &identity,
        &reasonbraid_server::site_authority::Reason::new("export a confidential tenant").unwrap(),
    )
    .await;
    let audit_id = match result {
        Err(reasonbraid_server::site_authority::Error::Refused { reason, audit_id }) => {
            assert_eq!(reason, "confidential_unexportable");
            audit_id
        }
        other => panic!("expected the export refused, got {other:?}"),
    };
    let (outcome, reason, target) = audited(&pool, &audit_id).await;
    assert_eq!(
        (outcome.as_str(), reason.as_str()),
        ("denied", "confidential_unexportable")
    );
    assert_eq!(target["confidential_threads"], json!([secret]));
}
