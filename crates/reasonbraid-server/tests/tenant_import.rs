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

use reasonbraid_server::tenant_import::{check_schema, ImportError, Refusal};
use reasonbraid_server::{api_router, tenant_export};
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

async fn enroll(base: &str, name: &str) -> String {
    let response = reqwest::Client::new()
        .post(format!("{base}/v1/enrollments"))
        .json(&json!({ "kind": "human", "name": name }))
        .send()
        .await
        .expect("enroll request");
    assert_eq!(response.status().as_u16(), 200, "the human enrols");
    let body: Value = response.json().await.expect("enroll json");
    body["tenant_id"].as_str().unwrap().to_owned()
}

async fn site_version(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .expect("the schema version")
}

/// One enrolled tenant with one use of its invite quota, exported by this
/// site's own export: the bundle's body, unsealed (rungs 1-3 are the
/// operator act's).
async fn exported(pool: &PgPool, base: &str) -> (String, Value) {
    let tenant = enroll(base, "import-a").await;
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
