//! The tenant export's row selection (`PHASE-8.5.4.3.1`, `REASONBRAID-DOC-0214`).
//!
//! Two tenants are seeded through the product's own paths: enrolment, resource
//! registration and `snapshots::submit`, which writes the snapshot, its raw bytes
//! and the citation together. Tenant A also gets a host and a node, which are
//! bound to this site and must not travel. A's export is then checked against
//! facts the test establishes independently of the selection it tests: every
//! carried table is present, every row that has a tenant column is A's, A's
//! evidence and its bytes are carried and B's are not, and no excluded table
//! appears.
//!
//! Run with `scripts/run_pg_tests.sh tenant_export` locally or the `pg-tests`
//! CI job. Without `DATABASE_URL` it skips, so `make check` stays green offline.

#[path = "support/mod.rs"]
mod pg_test_support;

#[path = "support/cleanup.rs"]
mod pg_cleanup;

use std::net::SocketAddr;
use std::sync::OnceLock;

use reasonbraid_server::snapshots::{self, Citer, SnapshotSubmission};
use reasonbraid_server::{api_router, PRINCIPAL_HEADER};
use serde_json::{json, Value};
use sqlx::PgPool;

static EXPORT_LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    EXPORT_LOCK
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

async fn citizen(client: &reqwest::Client, base: &str, name: &str) -> Citer {
    let response = client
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

/// A registered reference and a snapshot of `bytes` cited by `citer`: the
/// evidence chain through the product's own writers. Returns (reference,
/// snapshot, raw digest).
async fn evidence(
    client: &reqwest::Client,
    base: &str,
    pool: &PgPool,
    citer: &Citer,
    locator: &str,
    bytes: &[u8],
) -> (String, String, String) {
    let response = client
        .post(format!("{base}/v1/resources"))
        .header(PRINCIPAL_HEADER, &citer.principal)
        .json(&json!({ "original_locator": locator, "scheme": "git" }))
        .send()
        .await
        .expect("resource request");
    assert_eq!(response.status().as_u16(), 200, "the reference registers");
    let registered: Value = response.json().await.expect("resource json");
    let reference_id = registered["resource_id"].as_str().unwrap().to_owned();
    let raw_digest = reasonbraid_server::fetcher::digest_sha256_hex(bytes);
    let submission = SnapshotSubmission {
        reference_id: reference_id.clone(),
        original_locator: locator.to_owned(),
        final_locator: locator.to_owned(),
        resolver_id: "r1-git-fetcher".to_owned(),
        resolver_version: "0.1.0".to_owned(),
        network_class: "public".to_owned(),
        auth_class: "none".to_owned(),
        provider_receipt: json!({}),
        immutable_source_version: None,
        raw_digest: raw_digest.clone(),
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
    let outcome = snapshots::submit(
        pool,
        &submission,
        bytes,
        reasonbraid_core::UtcTimestamp::now(),
        citer,
    )
    .await
    .expect("the snapshot lands");
    let snapshot_id: String = sqlx::query_scalar(
        "SELECT snapshot_id FROM evidence_snapshots WHERE reference_id = $1 AND raw_digest = $2",
    )
    .bind(&reference_id)
    .bind(&raw_digest)
    .fetch_one(pool)
    .await
    .unwrap_or_else(|error| panic!("the snapshot row ({outcome:?}): {error}"));
    (reference_id, snapshot_id, raw_digest)
}

fn ids(rows: &[Value], field: &str) -> Vec<String> {
    let mut found: Vec<String> = rows
        .iter()
        .filter_map(|row| row[field].as_str().map(str::to_owned))
        .collect();
    found.sort();
    found
}

#[tokio::test]
async fn a_tenant_export_carries_its_own_rows_and_nothing_else() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();

    let a = citizen(&client, &base, "export-a").await;
    let b = citizen(&client, &base, "export-b").await;
    // Two pieces of A's evidence, the first stored with bytes that sort AFTER the
    // second's, so the order they are stored in is not their canonical order.
    let (a_reference, a_snapshot, a_digest) = evidence(
        &client,
        &base,
        &pool,
        &a,
        "https://git.example.invalid/a.git#main",
        b"zz: tenant a's first evidence",
    )
    .await;
    let (a_reference_2, a_snapshot_2, a_digest_2) = evidence(
        &client,
        &base,
        &pool,
        &a,
        "https://git.example.invalid/a2.git#main",
        b"aa: tenant a's second evidence",
    )
    .await;
    let (b_reference, b_snapshot, b_digest) = evidence(
        &client,
        &base,
        &pool,
        &b,
        "https://git.example.invalid/b.git#main",
        b"tenant b's evidence",
    )
    .await;
    // Bound to this site: a host and a node of tenant A.
    sqlx::query("INSERT INTO hosts (host_id, tenant_id, name) VALUES ('hst_export', $1, 'a-host')")
        .bind(&a.tenant_id)
        .execute(&pool)
        .await
        .expect("seed the host");
    sqlx::query(
        "INSERT INTO nodes (node_id, host_id, tenant_id) VALUES ('nod_export', 'hst_export', $1)",
    )
    .bind(&a.tenant_id)
    .execute(&pool)
    .await
    .expect("seed the node");
    // Two uses of A's invite quota. `quota_events.event_id` is a BIGSERIAL, the
    // exporting site's sequence rather than the tenant's record
    // (`PHASE-8.5.4.4.2`).
    for _ in 0..2 {
        sqlx::query("INSERT INTO quota_events (quota_id, kind) VALUES ($1, 'use')")
            .bind(format!("quo_{}_invites", a.tenant_id))
            .execute(&pool)
            .await
            .expect("seed a quota event");
    }

    let exported = reasonbraid_server::tenant_export::collect(&pool, &a.tenant_id)
        .await
        .expect("the export collects");

    // Every row carries every column of its table except the ones the database
    // assigns (a sequence, an identity, a generated column), which belong to
    // the exporting site. Derived here from `information_schema`, independently
    // of the export's own catalog read.
    let assigned: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text FROM information_schema.columns \
         WHERE table_schema = 'public' AND (column_default LIKE 'nextval(%' \
         OR is_identity = 'YES' OR is_generated = 'ALWAYS')",
    )
    .fetch_all(&pool)
    .await
    .expect("the assigned columns");
    assert!(
        assigned.contains(&("quota_events".to_owned(), "event_id".to_owned())),
        "{assigned:?}"
    );
    for (table, rows) in &exported {
        let columns: std::collections::BTreeSet<String> = sqlx::query_scalar::<_, String>(
            "SELECT column_name::text FROM information_schema.columns \
             WHERE table_schema = 'public' AND table_name = $1",
        )
        .bind(table)
        .fetch_all(&pool)
        .await
        .expect("the table's columns")
        .into_iter()
        .filter(|column| !assigned.contains(&(table.clone(), column.clone())))
        .collect();
        for row in rows {
            let keys: std::collections::BTreeSet<String> = row
                .as_object()
                .expect("a row is an object")
                .keys()
                .cloned()
                .collect();
            assert_eq!(
                keys, columns,
                "{table}'s row carries the wrong columns: {row}"
            );
        }
    }
    assert_eq!(
        exported["quota_events"].len(),
        2,
        "A's quota events travel, without the site's key"
    );

    // Every carried table is present, and nothing else is.
    let mut tables: Vec<&str> = exported.keys().map(String::as_str).collect();
    tables.sort_unstable();
    let mut carried: Vec<&str> = reasonbraid_server::tenant_export::CARRIED
        .iter()
        .map(|(table, _)| *table)
        .collect();
    carried.sort_unstable();
    assert_eq!(tables, carried, "the export is the carried tables");
    assert!(!exported.contains_key("hosts") && !exported.contains_key("nodes"));

    // Every row that carries a tenant column is A's.
    for (table, rows) in &exported {
        for row in rows {
            if let Some(tenant) = row.get("tenant_id") {
                assert_eq!(
                    tenant,
                    &json!(a.tenant_id),
                    "{table} carried another tenant's row: {row}"
                );
            }
        }
    }
    assert_eq!(
        ids(&exported["tenants"], "tenant_id"),
        vec![a.tenant_id.clone()]
    );
    assert_eq!(
        ids(&exported["human_principals"], "principal_id"),
        vec![a.principal.clone()]
    );

    // A's evidence travels with its bytes; B's does not.
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert_eq!(
        ids(&exported["evidence_snapshots"], "snapshot_id"),
        sorted(vec![a_snapshot.clone(), a_snapshot_2.clone()])
    );
    assert_eq!(
        ids(&exported["snapshot_objects"], "digest"),
        sorted(vec![a_digest.clone(), a_digest_2.clone()])
    );
    assert_eq!(
        ids(&exported["resource_references"], "resource_id"),
        sorted(vec![a_reference.clone(), a_reference_2.clone()])
    );
    assert_eq!(
        ids(&exported["evidence_citations"], "snapshot_id"),
        sorted(vec![a_snapshot, a_snapshot_2])
    );

    // Reproducible: every table's rows are in canonical order, whatever order
    // they were stored in, and a second export is byte-identical.
    for (table, rows) in &exported {
        let mut canonical = rows.clone();
        canonical.sort_by_cached_key(Value::to_string);
        assert_eq!(
            rows, &canonical,
            "{table}'s rows are not in canonical order"
        );
    }
    let again = reasonbraid_server::tenant_export::collect(&pool, &a.tenant_id)
        .await
        .expect("the export collects again");
    assert_eq!(
        serde_json::to_string(&exported).unwrap(),
        serde_json::to_string(&again).unwrap(),
        "the same data exports the same"
    );
    let everything = serde_json::to_string(&exported).unwrap();
    for foreign in [&b.tenant_id, &b_snapshot, &b_digest, &b_reference] {
        assert!(
            !everything.contains(foreign.as_str()),
            "B's `{foreign}` travelled"
        );
    }
}

/// `PHASE-8.5.4.4.3` — `COUNTERPARTS` is every foreign key a carried table holds
/// into `tenants` other than its own tenant column, read from the catalog. The
/// bundle never carries that other tenant, so a migration adding such a key
/// without naming it would leave the manifest silent about a tenant the
/// importing site must already hold.
#[tokio::test]
async fn the_counterpart_columns_are_every_other_key_into_tenants() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let carried: Vec<&str> = reasonbraid_server::tenant_export::CARRIED
        .iter()
        .map(|(table, _)| *table)
        .collect();
    let found: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::TEXT, a.attname::TEXT FROM pg_catalog.pg_constraint k \
         JOIN pg_catalog.pg_class c ON c.oid = k.conrelid \
         JOIN pg_catalog.pg_attribute a ON a.attrelid = k.conrelid AND a.attnum = ANY (k.conkey) \
         WHERE k.contype = 'f' AND k.confrelid = 'public.tenants'::regclass \
           AND c.relname = ANY($1) AND a.attname <> 'tenant_id' ORDER BY 1, 2",
    )
    .bind(&carried)
    .fetch_all(&pool)
    .await
    .expect("the keys into tenants");
    let declared: Vec<(String, String)> = reasonbraid_server::tenant_export::COUNTERPARTS
        .iter()
        .map(|(table, column)| ((*table).to_owned(), (*column).to_owned()))
        .collect();
    assert_eq!(found, declared);
}

/// `PHASE-8.5.4.4.6` — a JSON `null` in a NULLABLE `jsonb` column cannot travel:
/// `to_jsonb` writes it as it writes SQL NULL, and the import reads both back as
/// SQL NULL, so the row would arrive changed. The export refuses the tenant,
/// naming the table and column; SQL NULL in the same column exports. The value
/// is planted in `authority_grants.spend_limits` because no writer stores it
/// today, and not in `evidence_snapshots.external_reference`, whose shape check
/// requires SQL NULL on a stored snapshot (migration 0080).
#[tokio::test]
async fn a_json_null_the_bundle_cannot_carry_is_refused_by_name() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let a = citizen(&client, &base, "export-null").await;
    let held: Vec<Option<Value>> =
        sqlx::query_scalar("SELECT spend_limits FROM authority_grants WHERE tenant_id = $1")
            .bind(&a.tenant_id)
            .fetch_all(&pool)
            .await
            .expect("the citizen's grants");
    assert!(!held.is_empty(), "enrolment grants the citizen authority");
    assert!(
        held.iter().all(|value| value != &Some(Value::Null)),
        "no JSON null before it is planted: {held:?}"
    );
    reasonbraid_server::tenant_export::collect(&pool, &a.tenant_id)
        .await
        .expect("the tenant exports before the plant");

    let planted = sqlx::query(
        "UPDATE authority_grants SET spend_limits = 'null'::jsonb \
         WHERE grant_id = (SELECT min(grant_id) FROM authority_grants WHERE tenant_id = $1)",
    )
    .bind(&a.tenant_id)
    .execute(&pool)
    .await
    .expect("plant a JSON null")
    .rows_affected();
    assert_eq!(planted, 1);
    match reasonbraid_server::tenant_export::collect(&pool, &a.tenant_id).await {
        Err(reasonbraid_server::tenant_export::CollectError::AmbiguousNull(found)) => assert_eq!(
            found,
            vec![("authority_grants".to_owned(), "spend_limits".to_owned(), 1)]
        ),
        other => panic!("expected the JSON null refused by name, got {other:?}"),
    }

    // The operator act refuses the export and audits it, naming the column.
    let fixture =
        reasonbraid_core::fixture::Fixture::create("tenant-export-null", "identity").unwrap();
    let identity = reasonbraid_server::tenant_export::ExportIdentity::load_or_create(
        &fixture.join("export.pk8"),
    )
    .expect("an export identity");
    let reason =
        reasonbraid_server::site_authority::Reason::new("export a tenant holding a JSON null")
            .unwrap();
    let audit_id = match reasonbraid_server::site_authority::export_tenant(
        &pool,
        &a.tenant_id,
        &identity,
        &reason,
    )
    .await
    {
        Err(reasonbraid_server::site_authority::Error::Refused { reason, audit_id }) => {
            assert_eq!(reason, "ambiguous_json_null");
            audit_id
        }
        other => panic!("expected the export refused, got {other:?}"),
    };
    let (outcome, target): (String, Value) =
        sqlx::query_as("SELECT outcome, target FROM site_audit WHERE audit_id = $1")
            .bind(&audit_id)
            .fetch_one(&pool)
            .await
            .expect("the refusal is audited");
    assert_eq!(outcome, "denied");
    assert_eq!(
        target["ambiguous_null"],
        json!([{"table": "authority_grants", "column": "spend_limits", "rows": 1}])
    );
}
