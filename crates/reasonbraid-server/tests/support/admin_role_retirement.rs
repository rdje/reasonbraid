//! Ordinary public privileged-caller controls, promoted by PEER-COLLAB .20.2.
//! The immutable R0737 producer remains archived at its named baseline.
use super::*;
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorityGrant, GrantAction, GrantStatus, GrantSubject,
    RiskClass, TargetSelector, TenantId,
};

// Same test-only embedding used by the established canonical guard controls.
#[allow(dead_code)]
#[path = "../../src/authority/transaction.rs"]
mod tenant_transaction;

struct World {
    tenant: String,
    human_id: String,
    roles: Vec<String>,
}

async fn world(client: &reqwest::Client, base: &str, tag: &str) -> World {
    let (tenant, human_id, role, _other_role) = tenant_with_two_roles(client, base, tag).await;
    World {
        tenant,
        human_id,
        roles: vec![role],
    }
}

async fn post(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    body: &Value,
) -> (u16, Value) {
    super::post(
        client,
        format!("{base}{path}"),
        Some(principal),
        body.clone(),
    )
    .await
}

fn spawn_post(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    body: Value,
) -> tokio::task::JoinHandle<(u16, Value)> {
    let client = client.clone();
    let base = base.to_owned();
    let path = path.to_owned();
    let principal = principal.to_owned();
    tokio::spawn(async move { post(&client, &base, &path, &principal, &body).await })
}

const EFFECT_HOLD: i64 = 70_021_461;

#[derive(Clone, Copy, Debug)]
enum Order {
    Live,
    FreshWriterFirst,
    QueuedWriterFirst,
    AdminFirst,
}

#[derive(Debug)]
struct Wait {
    pid: i32,
    query: String,
    blockers: Vec<i32>,
}

async fn observe<T>(
    pool: &PgPool,
    blocker: i32,
    exclude: &[i32],
    request: &tokio::task::JoinHandle<T>,
) -> Result<Option<Wait>, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if request.is_finished() {
            return Ok(None);
        }
        let row: Option<(i32, String, Vec<i32>)> = sqlx::query_as(
            "SELECT pid,query,pg_blocking_pids(pid) AS blockers FROM pg_stat_activity \
             WHERE datname=current_database() AND wait_event_type='Lock' \
               AND $1=ANY(pg_blocking_pids(pid)) AND NOT (pid=ANY($2))",
        )
        .bind(blocker)
        .bind(exclude)
        .fetch_optional(pool)
        .await?;
        if row.is_some() || tokio::time::Instant::now() >= deadline {
            return Ok(row.map(|(pid, query, blockers)| Wait {
                pid,
                query,
                blockers,
            }));
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

async fn consume(mut job: tokio::task::JoinHandle<(u16, Value)>) -> Result<(u16, Value), String> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut job).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("admin-role HTTP task exceeded consumed deadline".to_owned())
        }
    }
}

struct HeldTenant {
    backend: i32,
    release: tokio::sync::oneshot::Sender<()>,
    job: tokio::task::JoinHandle<Result<(), tenant_transaction::GuardError>>,
}

async fn hold_tenant(pool: &PgPool, tenant: TenantId) -> HeldTenant {
    let pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, released) = tokio::sync::oneshot::channel();
    let mut job = tokio::spawn(async move {
        tenant_transaction::transact(
            &pool,
            &[(tenant, tenant_transaction::GuardMode::Shared)],
            move |tx| {
                Box::pin(async move {
                    let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                        .fetch_one(tx.connection(tenant, tenant_transaction::GuardMode::Shared)?)
                        .await?;
                    let _ = entered_tx.send(backend);
                    let _ = released.await;
                    Ok(())
                })
            },
        )
        .await
    });
    match tokio::time::timeout(std::time::Duration::from_secs(5), entered).await {
        Ok(Ok(backend)) => HeldTenant {
            backend,
            release,
            job,
        },
        error => {
            let _ = release.send(());
            job.abort();
            let _ = (&mut job).await;
            panic!("admin fixture did not enter canonical guard: {error:?}");
        }
    }
}

async fn release_tenant(held: HeldTenant) -> Result<(), String> {
    let _ = held.release.send(());
    held.job
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

// The trigger holds ONLY the controlled A effect. A global role/effect trigger
// would also hold B retirement and falsely suggest principal coordination.
async fn hold_effect(
    pool: &PgPool,
    tenant: TenantId,
    target: AgentRoleId,
) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(EFFECT_HOLD)
        .execute(&mut *held)
        .await
        .unwrap();
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION peer_admin_retire_hold() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.tenant_id='{tenant}' AND NEW.operation->>'kind'='role_retire' \
           AND NEW.operation->>'role_id'='{target}' THEN \
           PERFORM pg_advisory_xact_lock({EFFECT_HOLD}); END IF; RETURN NEW; END $$; \
         CREATE TRIGGER peer_admin_retire_hold BEFORE INSERT ON administrative_effects \
         FOR EACH ROW EXECUTE FUNCTION peer_admin_retire_hold()"
    ))
    .execute(pool)
    .await
    .unwrap();
    held
}

async fn release_effect(
    pool: &PgPool,
    held: sqlx::Transaction<'static, sqlx::Postgres>,
) -> Result<(), sqlx::Error> {
    held.commit().await?;
    sqlx::raw_sql(
        "DROP TRIGGER peer_admin_retire_hold ON administrative_effects; \
                   DROP FUNCTION peer_admin_retire_hold()",
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn issue(pool: &PgPool, administered: &World, caller: AgentRoleId) -> AuthorityGrant {
    let (boundary_id, actions, starts, ends): (
        String,
        Value,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    ) = sqlx::query_as(
        "SELECT boundary_id,permitted_actions,valid_from,expires_at FROM enrollment_boundaries \
         WHERE tenant_id=$1 AND status='active'",
    )
    .bind(&administered.tenant)
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(
        actions.as_array().unwrap().contains(&json!("tenant_admin")),
        "actual enrollment parent must permit the privileged action: {actions}"
    );
    let now: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("grt_admin_retire_route_{caller}"),
        boundary_id,
        tenant_id: administered.tenant.parse().unwrap(),
        issuer: administered.human_id.parse().unwrap(),
        subject: GrantSubject::Role(caller),
        actions: vec![GrantAction::TenantAdmin],
        selector: TargetSelector::TenantWide,
        risk_ceiling: RiskClass::Low,
        spend_limits: None,
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: starts.max(now - chrono::Duration::milliseconds(1)).into(),
        expires_at: ends.min(now + chrono::Duration::hours(1)).into(),
        status: GrantStatus::Active,
    };
    assert!(
        grant.valid_from >= starts.into()
            && grant.expires_at <= ends.into()
            && grant.valid_from <= now.into()
            && grant.expires_at > now.into()
    );
    // Published TRUSTED Rust issuance; no untrusted HTTP issuance premise.
    reasonbraid_server::create_grant(pool, &grant)
        .await
        .unwrap();
    eprintln!("ADMIN_ROLE_ISSUANCE parent={boundary_id} actions={actions} parent_window={starts:?}/{ends:?} grant={grant:?}", boundary_id=grant.boundary_id);
    grant
}

type Admission = (String, String, Option<String>, Option<String>);
type Effect = (Value, Value, String, String, Option<String>);

#[derive(Debug, PartialEq)]
struct Source {
    tenant: String,
    subject_kind: String,
    subject: String,
    boundary: String,
    actions: Value,
    selector: Value,
    status: String,
    starts: chrono::DateTime<chrono::Utc>,
    ends: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug)]
struct Snapshot {
    source: Source,
    local_grants: Vec<(String, String, String)>,
    retirements: Vec<(String, String)>,
    epochs: Vec<(String, i64)>,
    admissions: Vec<Admission>,
    effects: Vec<Effect>,
}

struct Fixture<'a> {
    administered: &'a World,
    identity: &'a World,
    grant: &'a AuthorityGrant,
    actor: &'a str,
    pool: &'a PgPool,
}

async fn snapshot(f: &Fixture<'_>) -> Result<Snapshot, sqlx::Error> {
    type SourceRow = (
        String,
        String,
        String,
        String,
        Value,
        Value,
        String,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    );
    let row: SourceRow = sqlx::query_as(
        "SELECT tenant_id,subject_kind,subject_id,boundary_id, \
         actions,selector,status,valid_from,expires_at \
         FROM authority_grants WHERE grant_id=$1",
    )
    .bind(&f.grant.grant_id)
    .fetch_one(f.pool)
    .await?;
    let source = Source {
        tenant: row.0,
        subject_kind: row.1,
        subject: row.2,
        boundary: row.3,
        actions: row.4,
        selector: row.5,
        status: row.6,
        starts: row.7,
        ends: row.8,
    };
    let roles = vec![f.administered.roles[0].clone(), f.identity.roles[0].clone()];
    let local_grants = sqlx::query_as(
        "SELECT tenant_id,grant_id,status FROM authority_grants \
         WHERE subject_kind='role' AND subject_id=ANY($1) AND grant_id<>$2 ORDER BY tenant_id,grant_id",
    ).bind(&roles).bind(&f.grant.grant_id).fetch_all(f.pool).await?;
    let retirements = sqlx::query_as(
        "SELECT tenant_id,role_id FROM role_retirements WHERE role_id=ANY($1) ORDER BY tenant_id,role_id",
    ).bind(&roles).fetch_all(f.pool).await?;
    let tenants = vec![f.administered.tenant.clone(), f.identity.tenant.clone()];
    let epochs = sqlx::query_as(
        "SELECT tenant_id,revocation_epoch FROM tenants WHERE tenant_id=ANY($1) ORDER BY tenant_id",
    )
    .bind(&tenants)
    .fetch_all(f.pool)
    .await?;
    let admissions = sqlx::query_as(
        "SELECT action,decision,grant_id,boundary_id FROM authorization_records \
         WHERE tenant_id=$1 AND actor=$2 AND action='tenant_admin' ORDER BY decided_at,record_id",
    )
    .bind(&f.administered.tenant)
    .bind(f.actor)
    .fetch_all(f.pool)
    .await?;
    let effects = sqlx::query_as(
        "SELECT e.operation,e.outcome,a.decision,a.action,e.submitted_reason \
         FROM administrative_effects e JOIN authorization_records a ON a.record_id=e.record_id \
         WHERE e.tenant_id=ANY($1) AND e.operation->>'kind'='role_retire' \
           AND e.operation->>'role_id'=ANY($2) ORDER BY e.tenant_id,e.record_id",
    )
    .bind(&tenants)
    .bind(&roles)
    .fetch_all(f.pool)
    .await?;
    Ok(Snapshot {
        source,
        local_grants,
        retirements,
        epochs,
        admissions,
        effects,
    })
}

fn epoch(s: &Snapshot, tenant: &str) -> i64 {
    s.epochs.iter().find(|r| r.0 == tenant).unwrap().1
}

async fn run(order: Order) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let administered = world(&client, &base, "admin-retire-target").await;
    let identity = world(&client, &base, "admin-retire-caller").await;
    let tenant: TenantId = administered.tenant.parse().unwrap();
    let caller: AgentRoleId = identity.roles[0].parse().unwrap();
    let target: AgentRoleId = administered.roles[0].parse().unwrap();
    let actor = actor_handle_for_subject(&GrantSubject::Role(caller)).to_string();
    let grant = issue(&pool, &administered, caller).await;
    let f = Fixture {
        administered: &administered,
        identity: &identity,
        grant: &grant,
        actor: &actor,
        pool: &pool,
    };
    let before = snapshot(&f).await.unwrap();
    assert!(
        before.retirements.is_empty() && before.effects.is_empty() && before.admissions.is_empty()
    );
    assert_eq!(before.source.status, "active");
    assert_eq!(before.source.tenant, administered.tenant);
    assert_eq!(before.source.subject_kind, "role");
    assert_eq!(before.source.subject, identity.roles[0]);
    assert_eq!(before.source.boundary, grant.boundary_id);
    assert_eq!(before.source.actions, json!(["tenant_admin"]));
    assert_eq!(before.source.selector, json!({"kind":"tenant_wide"}));
    assert_eq!(grant.valid_from, before.source.starts.into());
    assert_eq!(grant.expires_at, before.source.ends.into());
    for t in [&administered.tenant, &identity.tenant] {
        assert!(before.local_grants.iter().any(|r| &r.0 == t));
    }
    assert!(before.local_grants.iter().all(|r| r.2 == "active"));
    let path = format!("/v1/admin/roles/{target}/retire");
    let body = json!({"tenant_id":administered.tenant,"reason":"controlled foreign administrator"});
    let writer_path = format!("/v1/admin/roles/{caller}/retire");
    let writer_body = json!({"tenant_id":identity.tenant,"reason":"controlled caller retirement"});
    let mut observed = None;
    let mut writer_wait = None;
    let mut writer_finished = None;
    let during;
    let outcome;
    let writer_result;
    match order {
        Order::Live | Order::FreshWriterFirst => {
            writer_result = if matches!(order, Order::FreshWriterFirst) {
                Some(
                    post(
                        &client,
                        &base,
                        &writer_path,
                        &identity.human_id,
                        &writer_body,
                    )
                    .await,
                )
            } else {
                None
            };
            during = snapshot(&f).await.unwrap();
            outcome = post(&client, &base, &path, &identity.roles[0], &body).await;
        }
        Order::QueuedWriterFirst => {
            let held = hold_tenant(&pool, tenant).await;
            let blocker = held.backend;
            let admin = spawn_post(&client, &base, &path, &identity.roles[0], body);
            let wait = observe(&pool, blocker, &[], &admin).await;
            let writer = spawn_post(
                &client,
                &base,
                &writer_path,
                &identity.human_id,
                writer_body,
            );
            let retired = consume(writer).await;
            let snap = snapshot(&f).await;
            let still_held = !admin.is_finished();
            let released = release_tenant(held).await;
            let result = consume(admin).await;
            released.expect("canonical holder consumed");
            let wait = wait
                .unwrap()
                .expect("actual queued admin guard wait after middleware");
            assert!(
                still_held
                    && wait.query.contains("tenant_authority_guards")
                    && wait.blockers.contains(&blocker),
                "{wait:?}"
            );
            observed = Some((blocker, wait));
            during = snap.unwrap();
            outcome = result.unwrap();
            writer_result = Some(retired.unwrap());
            writer_finished = Some(true);
        }
        Order::AdminFirst => {
            let mut held = hold_effect(&pool, tenant, target).await;
            let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            let admin = spawn_post(&client, &base, &path, &identity.roles[0], body);
            let wait = observe(&pool, blocker, &[], &admin).await;
            let writer = spawn_post(
                &client,
                &base,
                &writer_path,
                &identity.human_id,
                writer_body,
            );
            if let Ok(Some(wait)) = &wait {
                writer_wait = Some(observe(&pool, wait.pid, &[wait.pid], &writer).await);
            }
            writer_finished = Some(writer.is_finished());
            let snap = snapshot(&f).await;
            let still_held = !admin.is_finished();
            let released = release_effect(&pool, held).await;
            let result = consume(admin).await;
            let retired = consume(writer).await;
            released.expect("scoped trigger/holder removed before assertions");
            let wait = wait.unwrap().expect("actual A effect INSERT wait");
            assert!(
                still_held
                    && wait.query.contains("INSERT INTO administrative_effects")
                    && wait.blockers.contains(&blocker),
                "{wait:?}"
            );
            observed = Some((blocker, wait));
            during = snap.unwrap();
            outcome = result.unwrap();
            writer_result = Some(retired.unwrap());
        }
    }
    let after = snapshot(&f).await.unwrap();
    eprintln!("ADMIN_ROLE {order:?} tenant={} caller_tenant={} target={target} caller={caller} actor={actor} grant={} before={before:?} during={during:?} after={after:?} observed={observed:?} writer_wait={writer_wait:?} writer_finished={writer_finished:?} admin={outcome:?} writer={writer_result:?}",administered.tenant,identity.tenant,grant.grant_id);
    assert_eq!(
        after.source, before.source,
        "A-issued grant survives B retirement unchanged"
    );
    if let Some((status, result)) = writer_result {
        assert_eq!(status, 200, "{result}");
        assert_eq!(result["role_id"], identity.roles[0]);
        assert_eq!(result["threads_removed"], 0);
        assert_eq!(
            epoch(&after, &identity.tenant),
            epoch(&before, &identity.tenant) + 1
        );
        assert!(after
            .retirements
            .contains(&(identity.tenant.clone(), identity.roles[0].clone())));
        assert!(after
            .local_grants
            .iter()
            .filter(|r| r.0 == identity.tenant)
            .all(|r| r.2 == "revoked"));
    } else {
        assert_eq!(
            epoch(&after, &identity.tenant),
            epoch(&before, &identity.tenant)
        );
    }
    for (operation, effect, decision, action, reason) in &after.effects {
        assert_eq!(operation["kind"], "role_retire");
        assert_eq!(effect["kind"], "applied");
        assert_eq!(decision, "allowed");
        assert_eq!(action, "tenant_admin");
        assert!(reason
            .as_deref()
            .is_some_and(|r| r.starts_with("controlled ")));
    }
    match order {
        Order::FreshWriterFirst | Order::QueuedWriterFirst => {
            assert!(during
                .retirements
                .contains(&(identity.tenant.clone(), identity.roles[0].clone())));
            assert_eq!(
                outcome.0, 403,
                "retired caller must not retire A target: {outcome:?}"
            );
            assert_eq!(outcome.1["code"], "unauthorized");
            assert!(!after
                .retirements
                .contains(&(administered.tenant.clone(), administered.roles[0].clone())));
            assert_eq!(
                epoch(&after, &administered.tenant),
                epoch(&before, &administered.tenant)
            );
            assert!(after.admissions.is_empty());
            assert_eq!(after.effects.len(), 1);
        }
        Order::Live | Order::AdminFirst => {
            assert_eq!(
                outcome.0, 200,
                "legitimate foreign admin premise: {outcome:?}"
            );
            assert_eq!(outcome.1["role_id"], administered.roles[0]);
            assert_eq!(outcome.1["threads_removed"], 0);
            assert!(after
                .retirements
                .contains(&(administered.tenant.clone(), administered.roles[0].clone())));
            assert_eq!(
                epoch(&after, &administered.tenant),
                epoch(&before, &administered.tenant) + 1
            );
            assert!(after
                .local_grants
                .iter()
                .filter(|r| r.0 == administered.tenant)
                .all(|r| r.2 == "revoked"));
            assert_eq!(
                after.admissions,
                vec![(
                    "tenant_admin".into(),
                    "allowed".into(),
                    Some(grant.grant_id.clone()),
                    Some(grant.boundary_id.clone())
                )]
            );
            assert_eq!(
                after.effects.len(),
                if matches!(order, Order::Live) { 1 } else { 2 }
            );
            assert!(
                during.admissions.is_empty(),
                "held action remains uncommitted"
            );
            if matches!(order, Order::AdminFirst) {
                assert!(
                    !writer_finished.unwrap(),
                    "B retirement must wait for earlier A privileged action"
                );
                assert!(during.retirements.is_empty());
                let wait = writer_wait
                    .unwrap()
                    .unwrap()
                    .expect("actual B writer guard wait");
                let admin_pid = observed.as_ref().unwrap().1.pid;
                assert!(
                    wait.query.contains("tenant_authority_guards")
                        && wait.blockers.contains(&admin_pid),
                    "{wait:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn a_foreign_admin_live_retirement() {
    run(Order::Live).await;
}
#[tokio::test]
async fn b_foreign_admin_fresh_writer_first() {
    run(Order::FreshWriterFirst).await;
}
#[tokio::test]
async fn c_foreign_admin_queued_writer_first() {
    run(Order::QueuedWriterFirst).await;
}
#[tokio::test]
async fn d_foreign_admin_earlier_action_first() {
    run(Order::AdminFirst).await;
}

/// The principal and target scopes coincide: Exclusive must remain the final
/// mode, with no in-transaction Shared-to-Exclusive upgrade.
#[tokio::test]
async fn e_same_tenant_self_retirement_keeps_strongest_guard() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = world(&client, &base, "admin-self-retirement").await;
    let caller: AgentRoleId = world.roles[0].parse().unwrap();
    let grant = issue(&pool, &world, caller).await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(caller)).to_string();
    let fixture = Fixture {
        administered: &world,
        identity: &world,
        grant: &grant,
        actor: &actor,
        pool: &pool,
    };
    let before = snapshot(&fixture).await.unwrap();
    let (status, result) = post(
        &client,
        &base,
        &format!("/v1/admin/roles/{caller}/retire"),
        &world.roles[0],
        &json!({"tenant_id":world.tenant,"reason":"controlled self retirement"}),
    )
    .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["revoked_grants"], 2);
    assert_eq!(result["threads_removed"], 0);
    let after = snapshot(&fixture).await.unwrap();
    assert_eq!(after.source.status, "revoked");
    assert_eq!(
        epoch(&after, &world.tenant),
        epoch(&before, &world.tenant) + 1
    );
    assert_eq!(
        after.retirements,
        vec![(world.tenant.clone(), caller.to_string())]
    );
    assert!(after.local_grants.iter().all(|grant| grant.2 == "revoked"));
    assert_eq!(
        after.admissions,
        vec![(
            "tenant_admin".into(),
            "allowed".into(),
            Some(grant.grant_id),
            Some(grant.boundary_id),
        )]
    );
    assert_eq!(after.effects.len(), 1);
    let (operation, effect, decision, action, reason) = &after.effects[0];
    assert_eq!(operation, &json!({"kind":"role_retire","role_id":caller}));
    assert_eq!(effect, &json!({"kind":"applied"}));
    assert_eq!(decision, "allowed");
    assert_eq!(action, "tenant_admin");
    assert_eq!(reason.as_deref(), Some("controlled self retirement"));
}

/// Liveness precedes admission; reason validation still follows an eligible
/// admission and commits its audit without any retirement effect.
#[tokio::test]
async fn f_invalid_reason_keeps_admission_without_effect() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let administered = world(&client, &base, "admin-invalid-reason").await;
    let identity = world(&client, &base, "admin-invalid-reason-caller").await;
    let caller: AgentRoleId = identity.roles[0].parse().unwrap();
    let grant = issue(&pool, &administered, caller).await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(caller)).to_string();
    let fixture = Fixture {
        administered: &administered,
        identity: &identity,
        grant: &grant,
        actor: &actor,
        pool: &pool,
    };
    let before = snapshot(&fixture).await.unwrap();
    for reason in [" ".to_owned(), "x".repeat(1025), "line\nbreak".to_owned()] {
        let (status, result) = post(
            &client,
            &base,
            &format!("/v1/admin/roles/{}/retire", administered.roles[0]),
            &identity.roles[0],
            &json!({"tenant_id":administered.tenant,"reason":reason}),
        )
        .await;
        assert_eq!(status, 400, "{result}");
        assert_eq!(result["code"], "invalid_command");
    }
    let after = snapshot(&fixture).await.unwrap();
    assert_eq!(after.source, before.source);
    assert_eq!(after.local_grants, before.local_grants);
    assert_eq!(after.epochs, before.epochs);
    assert_eq!(after.retirements, before.retirements);
    assert!(after.effects.is_empty());
    assert_eq!(
        after.admissions,
        vec![
            (
                "tenant_admin".into(),
                "allowed".into(),
                Some(grant.grant_id),
                Some(grant.boundary_id),
            );
            3
        ]
    );
}

#[path = "retirement_cleanup.rs"]
mod retirement_cleanup;
