//! Real protected operator binary, owned database, attributable receipts and pages.

#[path = "support/mod.rs"]
mod pg_test_support;

use std::process::{Output, Stdio};
use std::str::FromStr;
use std::sync::OnceLock;
use std::time::Duration;

use reasonbraid_core::{GrantSubject, HumanPrincipalId, UtcTimestamp};
use reasonbraid_server::site_authority::{
    self as site, Action, Reason, RegistryCommand, RegistryName, Scope,
};
use serde_json::Value;
use sqlx::{ConnectOptions, PgPool};
use tokio::io::AsyncReadExt;

static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();

async fn guard() -> tokio::sync::MutexGuard<'static, ()> {
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}

async fn pool() -> Option<PgPool> {
    let pool = pg_test_support::pool().await?;
    let fixture =
        sqlx::postgres::PgConnectOptions::from_str(&std::env::var("DATABASE_URL").unwrap())
            .unwrap();
    let configured = fixture.to_url_lossy();
    let selected = configured
        .password()
        .map(|value| percent_encoding::percent_decode_str(value).decode_utf8_lossy());
    assert!(
        selected.as_deref() == Some("reasonbraid-owned-fixture"),
        "the owned passfile must match before any home fallback"
    );
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    sqlx::raw_sql("DELETE FROM public.site_audit; DELETE FROM public.site_grants; DELETE FROM public.site_boundaries; DELETE FROM public.site_regions WHERE region_id LIKE 'site-cli-%'")
        .execute(&pool).await.unwrap();
    Some(pool)
}

async fn cli(url: Option<&str>, args: &[&str], poison_environment: bool) -> Output {
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb-site"));
    command
        .args(args)
        .env_remove("RB_SITE_DATABASE_URL")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(url) = url {
        command.env("RB_SITE_DATABASE_URL", url);
    }
    if poison_environment {
        // If these influenced the selected connection, the positive operation
        // would fail or use a different identity. Passfile stays repository-local.
        command
            .env("PGHOST", "192.0.2.1")
            .env("PGPORT", "1")
            .env("PGUSER", "wrong_identity")
            .env("PGDATABASE", "wrong_database")
            .env("PGPASSWORD", "wrong_password")
            .env("PGSSLMODE", "require")
            .env("PGOPTIONS", "-c default_transaction_read_only=on")
            .env(
                "PGPASSFILE",
                pg_test_support::repository_root()
                    .unwrap()
                    .join("target/site-cli-passfile-must-not-be-read"),
            );
    }
    let mut child = command.spawn().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out = tokio::spawn(async move {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).await.unwrap();
        bytes
    });
    let err = tokio::spawn(async move {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).await.unwrap();
        bytes
    });
    let result = tokio::time::timeout(Duration::from_secs(60), child.wait()).await;
    let timed_out = result.is_err();
    let status = match result {
        Ok(result) => result.unwrap(),
        Err(_) => {
            child.kill().await.unwrap();
            child.wait().await.unwrap()
        }
    };
    let output = Output {
        status,
        stdout: out.await.unwrap(),
        stderr: err.await.unwrap(),
    };
    assert!(!timed_out, "operator child timed out and was killed/reaped");
    output
}

fn json(output: &Output, expected: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(expected),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

async fn run(url: &str, args: &[&str]) -> Value {
    json(&cli(Some(url), args, false).await, 0)
}

/// The book's *Deployment permissions* SQL, as a deployment administrator runs
/// it, for the login `login` (`PHASE-8.5.4.3.3`). Read from the page itself, so
/// the grants an operator is told to give and the grants these controls
/// provision are one text. The group outlives a test in this shared cluster,
/// so its creation is made conditional; nothing else is rewritten.
fn documented_operator_sql(login: &str) -> String {
    let book = std::fs::read_to_string(
        pg_test_support::repository_root()
            .unwrap()
            .join("docs/book/src/site-authority.md"),
    )
    .unwrap();
    let section = book.split_once("### Deployment permissions").unwrap().1;
    let block = section.split_once("```sql\n").unwrap().1;
    let block = block.split_once("```").unwrap().0;
    let create = "CREATE ROLE reasonbraid_site_operator NOLOGIN;";
    let membership = "GRANT reasonbraid_site_operator TO operator;";
    assert_eq!(block.matches(create).count(), 1, "{block}");
    assert_eq!(block.matches(membership).count(), 1, "{block}");
    block
        .replace(
            create,
            "DO $$ BEGIN IF NOT EXISTS (SELECT 1 FROM pg_roles \
             WHERE rolname = 'reasonbraid_site_operator') THEN \
             CREATE ROLE reasonbraid_site_operator NOLOGIN; END IF; END; $$;",
        )
        .replace(
            membership,
            &format!("GRANT reasonbraid_site_operator TO {login};"),
        )
}

fn scope() -> Scope {
    let now = UtcTimestamp::now();
    let hour = Duration::from_secs(60 * 60);
    Scope {
        actions: vec![Action::RegionDeclare],
        valid_from: now.checked_sub_duration(hour).unwrap(),
        expires_at: now.checked_add_duration(hour).unwrap(),
    }
}

#[tokio::test]
async fn parser_and_target_refusals_do_not_disclose_database_credentials() {
    let _guard = guard().await;
    const SECRET: &str = "credential_marker_never_print";
    let valid = format!("postgres://operator:{SECRET}@127.0.0.1:9/database?sslmode=disable");
    for args in [
        vec!["--help"],
        vec!["boundary", "issue", "--reason", "missing scope"],
        vec!["grant", "issue", "--subject", "tenant:bad"],
        vec![
            "boundary",
            "list",
            "--limit",
            "101",
            "--reason",
            "invalid page",
        ],
        vec!["audit", "list", "--reason", "\n"],
    ] {
        let output = cli(Some(&valid), &args, false).await;
        assert_eq!(
            output.status.code(),
            Some(if args[0] == "--help" { 0 } else { 2 })
        );
        assert!(!String::from_utf8_lossy(&output.stdout).contains(SECRET));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(SECRET));
    }
    let missing = cli(None, &["audit", "list", "--reason", "no endpoint"], false).await;
    assert_eq!(missing.status.code(), Some(2));
    for target in [
        format!("postgres://operator:{SECRET}@192.0.2.1:5432/database"),
        format!("postgres://operator:{SECRET}@localhost:5432/database"),
        format!("postgres://operator:{SECRET}@127.0.0.1/database"),
        format!("postgres://operator:{SECRET}@127.0.0.1:5432/"),
        format!("postgres://operator:{SECRET}@127.0.0.1:5432/database?host=192.0.2.1"),
        format!("postgres://operator:{SECRET}@127.0.0.1:5432/database?sslmode=require"),
        format!(
            "postgres://operator:{SECRET}@127.0.0.1:5432/database?sslmode=disable&sslmode=disable"
        ),
    ] {
        let output = cli(
            Some(&target),
            &["audit", "list", "--reason", "invalid endpoint"],
            false,
        )
        .await;
        assert_eq!(json(&output, 2)["error"]["code"], "invalid_target");
        assert!(!String::from_utf8_lossy(&output.stdout).contains(SECRET));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(SECRET));
    }
}

#[tokio::test]
async fn protected_cli_issues_uses_disables_and_audits_exact_authority() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let url = std::env::var("DATABASE_URL").unwrap();
    let scope = scope();
    let from = "1970-01-01T01:59:59.999999999+02:00".to_owned();
    let until = scope.expires_at.to_rfc3339();
    let actor = GrantSubject::Human(HumanPrincipalId::new());
    let subject = format!("human:{}", actor.id_string());
    let issued = cli(
        Some(&url),
        &[
            "boundary",
            "issue",
            "--action",
            "region_declare",
            "--valid-from",
            &from,
            "--expires-at",
            &until,
            "--reason",
            "operator runbook ceiling",
        ],
        true,
    )
    .await;
    let boundary = json(&issued, 0);
    assert_eq!(boundary["result"]["issued_by"], "postgres");
    assert_eq!(
        boundary["result"]["scope"]["valid_from"],
        "1969-12-31T23:59:59.999999Z"
    );
    let boundary_id = boundary["result"]["boundary_id"].as_str().unwrap();
    let grant = run(
        &url,
        &[
            "grant",
            "issue",
            "--boundary",
            boundary_id,
            "--subject",
            &subject,
            "--action",
            "region_declare",
            "--valid-from",
            &from,
            "--expires-at",
            &until,
            "--reason",
            "operator runbook grant",
        ],
    )
    .await;
    let grant_id = grant["result"]["grant_id"].as_str().unwrap();
    assert_eq!(grant["result"]["subject"]["kind"], "human");
    assert_eq!(grant["result"]["subject"]["id"], actor.id_string());
    assert_eq!(grant["result"]["scope"], boundary["result"]["scope"]);
    let command = |region: &str| RegistryCommand::DeclareRegion {
        region: RegistryName::new(region).unwrap(),
        reason: Reason::new("operator CLI proof").unwrap(),
    };
    site::execute(&pool, &actor, &command("site-cli-before-disable"))
        .await
        .unwrap();
    let inventory = run(&url, &["grant", "list", "--reason", "review grants"]).await;
    assert_eq!(inventory["result"]["items"][0]["boundary_id"], boundary_id);
    assert!(inventory["result"]["next_before"].is_null());
    for (verb, status, changed) in [
        ("suspend", "suspended", true),
        ("revoke", "revoked", true),
        ("revoke", "revoked", false),
        ("suspend", "revoked", false),
    ] {
        let receipt = run(
            &url,
            &["grant", verb, grant_id, "--reason", "retire access"],
        )
        .await;
        assert_eq!(receipt["result"]["status"], status);
        assert_eq!(receipt["result"]["changed"], changed);
        let record: Value =
            sqlx::query_scalar("SELECT to_jsonb(a) FROM public.site_audit a WHERE audit_id=$1")
                .bind(receipt["audit_id"].as_str().unwrap())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(record["requested_reason"], "retire access");
        assert_eq!(record["outcome"], if changed { "applied" } else { "noop" });
        // ⭐ `Denied`, not `Refused`, since `SIGNOFF-REPAIR.16` split them: the
        // grant was disabled, so the caller no longer HOLDS the authority — an
        // authority denial, not the act being refused on its own terms.
        assert!(matches!(
            site::execute(&pool, &actor, &command("site-cli-after-disable")).await,
            Err(site::Error::Denied { .. })
        ));
    }
    let suspended = run(
        &url,
        &[
            "boundary",
            "suspend",
            boundary_id,
            "--reason",
            "retire ceiling",
        ],
    )
    .await;
    assert_eq!(suspended["result"]["status"], "suspended");
    let denied = cli(
        Some(&url),
        &[
            "grant",
            "issue",
            "--boundary",
            boundary_id,
            "--subject",
            &subject,
            "--action",
            "region_declare",
            "--valid-from",
            &from,
            "--expires-at",
            &until,
            "--reason",
            "disabled ceiling attempt",
        ],
        false,
    )
    .await;
    // ⭐ Exit **2** since `SIGNOFF-REPAIR.16`, not 3. The caller IS the database
    // operator — they hold the authority — and the boundary they named is
    // disabled, which is the act being refused on its own terms. 3 is reserved
    // for the two reasons that mean the caller lacks authority.
    assert_eq!(json(&denied, 2)["error"]["code"], "boundary_unavailable");
    run(
        &url,
        &[
            "boundary",
            "revoke",
            boundary_id,
            "--reason",
            "final ceiling retirement",
        ],
    )
    .await;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM public.site_regions WHERE region_id LIKE 'site-cli-%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 1);

    let outsider = format!("site_cli_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE ROLE {outsider} LOGIN"))
        .execute(&pool)
        .await
        .unwrap();
    let mut outsider_url = url::Url::parse(&url).unwrap();
    outsider_url.set_username(&outsider).unwrap();
    let unverified = cli(
        Some(outsider_url.as_str()),
        &[
            "audit",
            "list",
            "--reason",
            "storage must be verified first",
        ],
        false,
    )
    .await;
    assert_eq!(json(&unverified, 1)["error"]["code"], "storage_unverified");
    sqlx::query(&format!("GRANT pg_read_all_settings TO {outsider}"))
        .execute(&pool)
        .await
        .unwrap();
    let before: (i64,i64,i64) = sqlx::query_as("SELECT (SELECT COUNT(*) FROM public.site_boundaries),(SELECT COUNT(*) FROM public.site_grants),(SELECT COUNT(*) FROM public.site_audit)").fetch_one(&pool).await.unwrap();
    let refusal = cli(
        Some(outsider_url.as_str()),
        &["audit", "list", "--reason", "outsider inspection"],
        false,
    )
    .await;
    assert_eq!(json(&refusal, 3)["error"]["code"], "operator_required");
    let issuance_args = [
        "boundary",
        "issue",
        "--action",
        "region_declare",
        "--valid-from",
        &from,
        "--expires-at",
        &until,
        "--reason",
        "explicit database role control",
    ];
    let refused_issue = cli(Some(outsider_url.as_str()), &issuance_args, false).await;
    // ⭐ Exit **3** is the AUTHORITY exit and this is an authority denial: the
    // caller is not the database operator. `SIGNOFF-REPAIR.16` split the two,
    // so a DOMAIN refusal — the operator holds the authority and named a
    // boundary or scope the site cannot honour — now exits **2**, beside
    // `invalid_input`, instead of borrowing this one.
    assert_eq!(
        json(&refused_issue, 3)["error"]["code"],
        "operator_required"
    );
    let after: (i64,i64,i64) = sqlx::query_as("SELECT (SELECT COUNT(*) FROM public.site_boundaries),(SELECT COUNT(*) FROM public.site_grants),(SELECT COUNT(*) FROM public.site_audit)").fetch_one(&pool).await.unwrap();
    assert_eq!(before, after);
    sqlx::query(&format!("GRANT INSERT ON public.site_audit TO {outsider}"))
        .execute(&pool)
        .await
        .unwrap();
    let auditable_refusal = cli(Some(outsider_url.as_str()), &issuance_args, false).await;
    let refusal = json(&auditable_refusal, 3);
    let recorded: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.site_audit WHERE audit_id=$1 AND actor=$2 AND decision='denied')")
        .bind(refusal["error"]["audit_id"].as_str().unwrap()).bind(&outsider).fetch_one(&pool).await.unwrap();
    assert!(recorded);
    sqlx::raw_sql(&format!(
        "REVOKE pg_read_all_settings FROM {outsider}; \
         REVOKE INSERT ON public.site_audit FROM {outsider}; {}",
        documented_operator_sql(&outsider)
    ))
    .execute(&pool)
    .await
    .unwrap();
    let member_issue = run(outsider_url.as_str(), &issuance_args).await;
    assert_eq!(member_issue["result"]["issued_by"], outsider);
    let member_boundary = member_issue["result"]["boundary_id"].as_str().unwrap();
    let disabled = run(
        outsider_url.as_str(),
        &[
            "boundary",
            "revoke",
            member_boundary,
            "--reason",
            "column privilege control",
        ],
    )
    .await;
    assert_eq!(disabled["result"]["status"], "revoked");
    let inspected = run(
        outsider_url.as_str(),
        &[
            "audit",
            "list",
            "--limit",
            "1",
            "--reason",
            "inherited inspection control",
        ],
    )
    .await;
    assert_eq!(inspected["result"]["items"].as_array().unwrap().len(), 1);
    let can_rewrite_audit: bool =
        sqlx::query_scalar("SELECT has_table_privilege($1::NAME,'public.site_audit','UPDATE')")
            .bind(&outsider)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        !can_rewrite_audit,
        "the documented operator group does not need audit UPDATE"
    );
    sqlx::raw_sql(&format!("DROP OWNED BY {outsider}; DROP ROLE {outsider}"))
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn paginated_audit_walk_excludes_its_own_new_inspection_records() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let url = std::env::var("DATABASE_URL").unwrap();
    for _ in 0..5 {
        site::issue_boundary(&pool, &scope(), &Reason::new("page seed").unwrap())
            .await
            .unwrap();
    }
    let expected: Vec<String> =
        sqlx::query_scalar("SELECT audit_id FROM public.site_audit ORDER BY audit_id DESC")
            .fetch_all(&pool)
            .await
            .unwrap();
    let mut seen = Vec::new();
    let mut cursor = None::<String>;
    for _ in 0..4 {
        let mut args = vec![
            "audit",
            "list",
            "--limit",
            "2",
            "--reason",
            "bounded history review",
        ];
        if let Some(before) = &cursor {
            args.extend(["--before", before]);
        }
        let page = run(&url, &args).await;
        let items = page["result"]["items"].as_array().unwrap();
        assert!(items.len() <= 2);
        seen.extend(
            items
                .iter()
                .map(|item| item["audit_id"].as_str().unwrap().to_owned()),
        );
        cursor = page["result"]["next_before"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }
    assert!(cursor.is_none(), "the bounded history walk terminates");
    assert_eq!(seen, expected);
    let boundaries = run(
        &url,
        &[
            "boundary",
            "list",
            "--limit",
            "2",
            "--reason",
            "review ceilings",
        ],
    )
    .await;
    assert_eq!(boundaries["result"]["items"].as_array().unwrap().len(), 2);
    let wrong_cursor = boundaries["result"]["next_before"].as_str().unwrap();
    let refusal = cli(
        Some(&url),
        &[
            "audit",
            "list",
            "--before",
            wrong_cursor,
            "--reason",
            "wrong collection",
        ],
        false,
    )
    .await;
    assert_eq!(json(&refusal, 2)["error"]["code"], "invalid_input");
}

/// `PHASE-8.5.4.3.2` (`REASONBRAID-DOC-0214`) — `rb-site tenant export` writes a
/// sealed bundle only after its audited act commits, owner-only and never over
/// an existing file; `rb-site tenant verify` checks it with NO database URL; a
/// tampered bundle is refused by name; an unknown tenant is refused and audited.
#[tokio::test]
async fn a_tenant_is_exported_to_a_sealed_bundle_that_verifies_offline() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let url = std::env::var("DATABASE_URL").unwrap();
    let tenant = format!("ten_{}", uuid::Uuid::now_v7());
    sqlx::query("INSERT INTO tenants (tenant_id) VALUES ($1)")
        .bind(&tenant)
        .execute(&pool)
        .await
        .unwrap();
    let fixture =
        reasonbraid_core::fixture::Fixture::create("site-cli-tenant-export", "bundle").unwrap();
    let out = fixture.join("tenant.bundle");
    let identity = fixture.join("export.pk8");
    let (out_text, identity_text) = (out.to_str().unwrap(), identity.to_str().unwrap());

    let exported = run(
        &url,
        &[
            "tenant",
            "export",
            "--tenant",
            &tenant,
            "--out",
            out_text,
            "--identity",
            identity_text,
            "--reason",
            "the tenant leaves the site",
        ],
    )
    .await;
    let digest = exported["result"]["digest"].as_str().unwrap().to_owned();
    assert!(digest.starts_with("sha256:"), "{exported}");
    assert_eq!(exported["result"]["tenant_id"], serde_json::json!(tenant));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&out).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "the bundle is owner-only");
    }
    let audited: (String, String) = sqlx::query_as(
        "SELECT outcome, target->>'digest' FROM site_audit WHERE action = 'tenant_export' \
         AND target->>'tenant_id' = $1",
    )
    .bind(&tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        audited,
        ("applied".to_owned(), digest.clone()),
        "the export is audited"
    );

    // Offline: no database URL at all.
    let verified = json(&cli(None, &["tenant", "verify", out_text], false).await, 0);
    assert_eq!(verified["verified"], serde_json::json!(true), "{verified}");
    assert_eq!(verified["digest"], serde_json::json!(digest));
    assert_eq!(verified["tenant_id"], serde_json::json!(tenant));

    // A second export never replaces the first bundle.
    let again = cli(
        Some(&url),
        &[
            "tenant",
            "export",
            "--tenant",
            &tenant,
            "--out",
            out_text,
            "--identity",
            identity_text,
            "--reason",
            "a second export to the same file",
        ],
        false,
    )
    .await;
    assert_eq!(
        json(&again, 1)["error"]["code"],
        serde_json::json!("bundle_unwritten")
    );
    let still = json(&cli(None, &["tenant", "verify", out_text], false).await, 0);
    assert_eq!(
        still["digest"],
        serde_json::json!(digest),
        "the first bundle is intact"
    );

    // One changed byte in the rows is refused by name.
    let text = std::fs::read_to_string(&out).unwrap();
    let tampered = fixture.join("tampered.bundle");
    std::fs::write(&tampered, text.replacen(&tenant, "ten_forged", 2)).unwrap();
    let refused = json(
        &cli(
            None,
            &["tenant", "verify", tampered.to_str().unwrap()],
            false,
        )
        .await,
        2,
    );
    assert_eq!(
        refused["error"]["code"],
        serde_json::json!("bundle_digest"),
        "{refused}"
    );
    // ...and names the table whose rows changed (`PHASE-8.5.4.4.7`).
    assert!(
        refused["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("tenants")),
        "{refused}"
    );

    // An unknown tenant is refused and audited; no file is written.
    let missing = fixture.join("missing.bundle");
    let unknown = cli(
        Some(&url),
        &[
            "tenant",
            "export",
            "--tenant",
            "ten_nobody",
            "--out",
            missing.to_str().unwrap(),
            "--identity",
            identity_text,
            "--reason",
            "export a tenant that does not exist",
        ],
        false,
    )
    .await;
    assert_eq!(
        json(&unknown, 2)["error"]["code"],
        serde_json::json!("unknown_tenant")
    );
    assert!(!missing.exists(), "a refused export writes nothing");
}

/// `PHASE-8.5.4.3.3` — the export as the operator the BOOK provisions, where
/// every earlier export control ran as the superuser. `event_log` and
/// `aggregate_state` FORCE row-level security (migration 0046), which binds
/// every role but a superuser: read without the tenant's claim, they yield no
/// rows at all, and the bundle would still be sealed and verify. So the
/// tenant's event and thread state must be IN the bundle, not merely the
/// export succeed.
#[tokio::test]
async fn the_documented_operator_exports_a_tenant_with_its_events() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let url = std::env::var("DATABASE_URL").unwrap();
    let tenant = format!("ten_{}", uuid::Uuid::now_v7());
    let thread = format!("thr_{}", uuid::Uuid::now_v7());
    let event = format!("evt_{}", uuid::Uuid::now_v7());
    sqlx::query("INSERT INTO tenants (tenant_id) VALUES ($1)")
        .bind(&tenant)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO aggregate_state (tenant_id, aggregate_id, aggregate_type, \
         aggregate_version, state) VALUES ($1, $2, 'thread', 1, '{}'::jsonb)",
    )
    .bind(&tenant)
    .bind(&thread)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO event_log (event_id, tenant_id, aggregate_id, aggregate_version, \
         event_type, body) VALUES ($1, $2, $3, 1, 'thread.created', '{}'::jsonb)",
    )
    .bind(&event)
    .bind(&tenant)
    .bind(&thread)
    .execute(&pool)
    .await
    .unwrap();

    let login = format!("site_doc_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE ROLE {login} LOGIN"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(&documented_operator_sql(&login))
        .execute(&pool)
        .await
        .unwrap();
    let superuser: bool = sqlx::query_scalar("SELECT rolsuper FROM pg_roles WHERE rolname = $1")
        .bind(&login)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!superuser, "the control runs as an ordinary role");
    let mut login_url = url::Url::parse(&url).unwrap();
    login_url.set_username(&login).unwrap();

    let fixture =
        reasonbraid_core::fixture::Fixture::create("site-cli-documented-export", "bundle").unwrap();
    let out = fixture.join("tenant.bundle");
    let identity = fixture.join("export.pk8");
    let exported = cli(
        Some(login_url.as_str()),
        &[
            "tenant",
            "export",
            "--tenant",
            &tenant,
            "--out",
            out.to_str().unwrap(),
            "--identity",
            identity.to_str().unwrap(),
            "--reason",
            "the documented operator exports a tenant",
        ],
        false,
    )
    .await;
    let receipt = json(&exported, 0);
    assert_eq!(receipt["result"]["tenant_id"], serde_json::json!(tenant));
    let bundle: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(receipt["result"]["digest"], bundle["digest"]);
    let field = |table: &str, name: &str| -> Vec<Value> {
        bundle["rows"][table]
            .as_array()
            .unwrap_or_else(|| panic!("no {table} in the bundle"))
            .iter()
            .map(|row| row[name].clone())
            .collect()
    };
    assert_eq!(
        field("event_log", "event_id"),
        vec![serde_json::json!(event)],
        "the tenant's events travel"
    );
    assert_eq!(
        field("aggregate_state", "aggregate_id"),
        vec![serde_json::json!(thread)],
        "the tenant's thread state travels"
    );

    // `PHASE-8.5.4.4.5.2` — the same documented operator trusts the key it
    // exported with and, the tenant removed, imports it back by the command.
    // `event_log` and `aggregate_state` FORCE row-level security, so their
    // rows are written only because the import holds the tenant's claim.
    let key = receipt["result"]["exporter_key"]
        .as_str()
        .unwrap()
        .to_owned();
    let trusted = cli(
        Some(login_url.as_str()),
        &[
            "exporter",
            "trust",
            &key,
            "--reason",
            "this site exported it",
        ],
        false,
    )
    .await;
    assert_eq!(json(&trusted, 0)["result"]["status"], "trusted");
    for table in ["event_log", "aggregate_state", "tenants"] {
        sqlx::query(&format!("DELETE FROM {table} WHERE tenant_id = $1"))
            .bind(&tenant)
            .execute(&pool)
            .await
            .unwrap();
    }
    let import = [
        "tenant",
        "import",
        "--bundle",
        out.to_str().unwrap(),
        "--reason",
        "the documented operator imports the tenant back",
    ];
    let imported = json(&cli(Some(login_url.as_str()), &import, false).await, 0);
    assert_eq!(imported["result"]["tenant_id"], serde_json::json!(tenant));
    assert_eq!(imported["result"]["digest"], bundle["digest"]);
    let carried: usize = bundle["rows"]
        .as_object()
        .unwrap()
        .values()
        .map(|rows| rows.as_array().unwrap().len())
        .sum();
    assert_eq!(imported["result"]["rows"], serde_json::json!(carried));
    let back = reasonbraid_server::tenant_export::collect(&pool, &tenant)
        .await
        .expect("the export collects");
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        bundle["rows"],
        "the tenant reads back row for row"
    );
    assert_eq!(
        json(&cli(Some(login_url.as_str()), &import, false).await, 2)["error"]["code"],
        serde_json::json!("tenant_present"),
        "a second import is refused, never merged"
    );
    sqlx::query("DELETE FROM tenant_exporters WHERE exporter_key = $1")
        .bind(&key)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::raw_sql(&format!("DROP OWNED BY {login}; DROP ROLE {login}"))
        .execute(&pool)
        .await
        .unwrap();
    for table in ["event_log", "aggregate_state", "tenants"] {
        sqlx::query(&format!("DELETE FROM {table} WHERE tenant_id = $1"))
            .bind(&tenant)
            .execute(&pool)
            .await
            .unwrap();
    }
}

/// `PHASE-8.5.4.4.1` — rung 3's store: the exporters this site trusts to
/// import from, changed only by audited operator acts, run as the operator
/// the book provisions. Trusting twice and revoking twice change nothing and
/// say so; an unknown key cannot be revoked; a revoked key can be trusted
/// again; a key that is not an Ed25519 public key is refused before any act.
#[tokio::test]
async fn exporters_are_trusted_revoked_and_listed_by_audited_operator_acts() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let url = std::env::var("DATABASE_URL").unwrap();
    let login = format!("site_exp_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE ROLE {login} LOGIN"))
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(&documented_operator_sql(&login))
        .execute(&pool)
        .await
        .unwrap();
    let mut operator = url::Url::parse(&url).unwrap();
    operator.set_username(&login).unwrap();
    let operator = operator.as_str();
    let key = format!(
        "ed25519:{}",
        uuid::Uuid::now_v7().simple().to_string().repeat(2)
    );

    let trusted = run(
        operator,
        &["exporter", "trust", &key, "--reason", "the departing site"],
    )
    .await;
    assert_eq!(trusted["result"]["exporter_key"], serde_json::json!(key));
    assert_eq!(trusted["result"]["status"], "trusted");
    assert_eq!(trusted["result"]["changed"], true);
    let again = run(
        operator,
        &["exporter", "trust", &key, "--reason", "trusted twice"],
    )
    .await;
    assert_eq!(again["result"]["changed"], false, "{again}");

    let listed = run(
        operator,
        &["exporter", "list", "--reason", "review trusted exporters"],
    )
    .await;
    let found: Vec<&Value> = listed["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["exporter_key"] == serde_json::json!(key))
        .collect();
    assert_eq!(found.len(), 1, "{listed}");
    assert_eq!(found[0]["status"], "trusted");
    assert_eq!(found[0]["decided_by"], serde_json::json!(login));

    let revoked = run(
        operator,
        &[
            "exporter",
            "revoke",
            &key,
            "--reason",
            "the migration is over",
        ],
    )
    .await;
    assert_eq!(revoked["result"]["status"], "revoked");
    assert_eq!(revoked["result"]["changed"], true);
    let revoked_again = run(
        operator,
        &["exporter", "revoke", &key, "--reason", "revoked twice"],
    )
    .await;
    assert_eq!(revoked_again["result"]["changed"], false);

    let stranger = format!("ed25519:{}", "0".repeat(64));
    let unknown = cli(
        Some(operator),
        &["exporter", "revoke", &stranger, "--reason", "never trusted"],
        false,
    )
    .await;
    assert_eq!(json(&unknown, 2)["error"]["code"], "exporter_not_found");

    let retrusted = run(
        operator,
        &["exporter", "trust", &key, "--reason", "trusted again"],
    )
    .await;
    assert_eq!(retrusted["result"]["status"], "trusted");
    assert_eq!(retrusted["result"]["previous_status"], "revoked");

    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM public.site_audit")
        .fetch_one(&pool)
        .await
        .unwrap();
    for malformed in ["ed25519:XYZ", "rsa:abcd", &key.to_uppercase()] {
        let refused = cli(
            Some(operator),
            &["exporter", "trust", malformed, "--reason", "not a key"],
            false,
        )
        .await;
        assert_eq!(json(&refused, 2)["error"]["code"], "invalid_input");
    }
    let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM public.site_audit")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(before, after, "a malformed key is refused before any act");

    let audited: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT action, outcome, reason, actor FROM public.site_audit \
         WHERE target->>'exporter_key' = $1 ORDER BY decided_at, audit_id",
    )
    .bind(&key)
    .fetch_all(&pool)
    .await
    .unwrap();
    let audited: Vec<(&str, &str, &str)> = audited
        .iter()
        .map(|(action, outcome, reason, actor)| {
            assert_eq!(actor, &login, "every act is the operator's");
            (action.as_str(), outcome.as_str(), reason.as_str())
        })
        .collect();
    assert_eq!(
        audited,
        vec![
            ("exporter_trust", "applied", "trusted"),
            ("exporter_trust", "noop", "already_trusted"),
            ("exporter_revoke", "applied", "revoked"),
            ("exporter_revoke", "noop", "already_revoked"),
            ("exporter_trust", "applied", "trusted"),
        ]
    );
    let refused: String = sqlx::query_scalar(
        "SELECT reason FROM public.site_audit WHERE target->>'exporter_key' = $1",
    )
    .bind(&stranger)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(refused, "exporter_not_found");

    sqlx::query("DELETE FROM public.tenant_exporters WHERE exporter_key = $1")
        .bind(&key)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(&format!("DROP OWNED BY {login}; DROP ROLE {login}"))
        .execute(&pool)
        .await
        .unwrap();
}
