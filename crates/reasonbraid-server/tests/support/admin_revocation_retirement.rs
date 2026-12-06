//! R0745 ordinary grant/boundary controls promoted from immutable R0744.
//! The original four-verb producer stays archived at its named source.
//! Exact waits and committed snapshots distinguish caller retirement from
//! revocation of the authority selected in the administered tenant.
use super::*;
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorityGrant, GrantAction, GrantStatus, GrantSubject,
    RiskClass, TargetSelector,
};

const EFFECT_HOLD: i64 = 70_044_461;
type Reply = (u16, Option<String>, Value);

#[derive(Clone, Copy, Debug)]
enum Verb {
    Grant,
    Boundary,
}

impl Verb {
    fn kind(self) -> &'static str {
        match self {
            Self::Grant => "grant_revoke",
            Self::Boundary => "boundary_revoke",
        }
    }
    fn request(self, a: &World) -> (String, Value) {
        match self {
            Self::Grant => (
                format!("/v1/admin/grants/{}/revoke", a.role_grant),
                json!({"tenant_id":a.tenant,"reason":"controlled foreign administrator"}),
            ),
            Self::Boundary => (
                format!("/v1/admin/boundaries/{}/revoke", a.boundary),
                json!({"tenant_id":a.tenant,"reason":"controlled foreign administrator"}),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Order {
    Live,
    FreshRetired,
    QueuedRetired,
    EarlierAction,
}

struct World {
    tenant: String,
    human: String,
    role: String,
    role_grant: String,
    boundary: String,
}

async fn world(client: &reqwest::Client, base: &str, tag: &str) -> World {
    let h = enroll(client, base, json!({"kind":"human","name":tag})).await;
    let tenant = h["tenant_id"].as_str().unwrap().to_owned();
    let r = enroll(
        client,
        base,
        json!({"kind":"role","name":format!("{tag}-role"),"tenant_id":tenant}),
    )
    .await;
    World {
        tenant,
        human: h["principal_id"].as_str().unwrap().into(),
        boundary: h["boundary_id"].as_str().unwrap().into(),
        role: r["principal_id"].as_str().unwrap().into(),
        role_grant: r["grant_id"].as_str().unwrap().into(),
    }
}

// Published trusted issuance, not an untrusted HTTP grant-creation claim.
async fn issue(pool: &PgPool, a: &World, caller: AgentRoleId) -> AuthorityGrant {
    let (actions, starts, ends): (Value, OffsetDateTime, OffsetDateTime) = sqlx::query_as(
        "SELECT permitted_actions,valid_from,expires_at FROM enrollment_boundaries \
         WHERE tenant_id=$1 AND boundary_id=$2 AND status='active'",
    )
    .bind(&a.tenant)
    .bind(&a.boundary)
    .fetch_one(pool)
    .await
    .unwrap();
    assert!(actions.as_array().unwrap().contains(&json!("tenant_admin")));
    let now: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("grt_admin_revoke_breaker_{caller}"),
        boundary_id: a.boundary.clone(),
        tenant_id: a.tenant.parse().unwrap(),
        issuer: a.human.parse().unwrap(),
        subject: GrantSubject::Role(caller),
        actions: vec![GrantAction::TenantAdmin],
        selector: TargetSelector::TenantWide,
        risk_ceiling: RiskClass::Low,
        spend_limits: None,
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: fixture_timestamp(starts.max(now - time::Duration::milliseconds(1))),
        expires_at: fixture_timestamp(ends.min(now + time::Duration::hours(1))),
        status: GrantStatus::Active,
    };
    assert!(
        grant.valid_from >= fixture_timestamp(starts) && grant.valid_from <= fixture_timestamp(now)
    );
    assert!(
        grant.expires_at <= fixture_timestamp(ends) && grant.expires_at > fixture_timestamp(now)
    );
    reasonbraid_server::create_grant(pool, &grant)
        .await
        .unwrap();
    eprintln!("ADMIN_REVOCATION_ISSUANCE parent_actions={actions} parent_window={starts:?}/{ends:?} grant={grant:?}");
    grant
}

fn spawn_request(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    principal: &str,
    body: Value,
) -> tokio::task::JoinHandle<Reply> {
    let (client, base, path, principal) = (
        client.clone(),
        base.to_owned(),
        path.to_owned(),
        principal.to_owned(),
    );
    tokio::spawn(async move { breaker(&client, &base, &path, &principal, body).await })
}

async fn consume(mut job: tokio::task::JoinHandle<Reply>) -> Result<Reply, String> {
    match timeout(Duration::from_secs(10), &mut job).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("controlled HTTP task exceeded consumed deadline".into())
        }
    }
}

#[derive(Debug)]
struct Wait {
    pid: i32,
    query: String,
    blockers: Vec<i32>,
}

struct HeldTarget {
    backend: i32,
    release: oneshot::Sender<()>,
    job: tokio::task::JoinHandle<Result<(), GuardError>>,
}

async fn hold_target(pool: &PgPool, tenant: TenantId) -> HeldTarget {
    let pool = pool.clone();
    let (entered_tx, entered) = oneshot::channel();
    let (release, released) = oneshot::channel();
    let mut job = tokio::spawn(async move {
        transact(&pool, &[(tenant, GuardMode::Shared)], move |tx| {
            Box::pin(async move {
                let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
                    .fetch_one(tx.connection(tenant, GuardMode::Shared)?)
                    .await?;
                let _ = entered_tx.send(backend);
                let _ = released.await;
                Ok(())
            })
        })
        .await
    });
    match timeout(Duration::from_secs(5), entered).await {
        Ok(Ok(backend)) => HeldTarget {
            backend,
            release,
            job,
        },
        error => {
            let _ = release.send(());
            job.abort();
            let _ = (&mut job).await;
            panic!("target holder did not enter the canonical guard: {error:?}");
        }
    }
}

impl HeldTarget {
    async fn release(self) -> Result<(), String> {
        let _ = self.release.send(());
        self.job
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())
    }
}

async fn observe<T>(
    pool: &PgPool,
    blocker: i32,
    exclude: &[i32],
    request: &tokio::task::JoinHandle<T>,
) -> Result<Option<Wait>, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        if request.is_finished() {
            return Ok(None);
        }
        let row: Option<(i32, String, Vec<i32>)> = sqlx::query_as(
            "SELECT pid,query,pg_blocking_pids(pid) FROM pg_stat_activity \
             WHERE datname=current_database() AND wait_event_type='Lock' \
               AND $1=ANY(pg_blocking_pids(pid)) AND NOT (pid=ANY($2))",
        )
        .bind(blocker)
        .bind(exclude)
        .fetch_optional(pool)
        .await?;
        if let Some((pid, query, blockers)) = row {
            return Ok(Some(Wait {
                pid,
                query,
                blockers,
            }));
        }
        if tokio::time::Instant::now() >= deadline {
            return Ok(None);
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

// Scoped to A and ONE operation kind: it cannot hold B's role_retire INSERT.
async fn hold_effect(
    pool: &PgPool,
    a: &World,
    verb: Verb,
) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(EFFECT_HOLD)
        .execute(&mut *held)
        .await
        .unwrap();
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION peer_admin_revocation_hold() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.tenant_id='{}' AND NEW.operation->>'kind'='{}' THEN \
         PERFORM pg_advisory_xact_lock({EFFECT_HOLD}); END IF; RETURN NEW; END $$; \
         CREATE TRIGGER peer_admin_revocation_hold BEFORE INSERT ON administrative_effects \
         FOR EACH ROW EXECUTE FUNCTION peer_admin_revocation_hold()",
        a.tenant,
        verb.kind()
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
        "DROP TRIGGER peer_admin_revocation_hold ON administrative_effects; \
         DROP FUNCTION peer_admin_revocation_hold()",
    )
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Snapshot {
    source: Value,
    parent: Value,
    target: Option<Value>,
    epochs: Vec<(String, i64)>,
    retired: Vec<String>,
    caller_local_grant: String,
    admissions: Vec<Value>,
    effects: Vec<Value>,
}

async fn snapshot(
    pool: &PgPool,
    a: &World,
    b: &World,
    grant: &AuthorityGrant,
    verb: Verb,
) -> Result<Snapshot, sqlx::Error> {
    let source = sqlx::query_scalar("SELECT to_jsonb(g) FROM authority_grants g WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .fetch_one(pool)
        .await?;
    let parent =
        sqlx::query_scalar("SELECT to_jsonb(b) FROM enrollment_boundaries b WHERE boundary_id=$1")
            .bind(&grant.boundary_id)
            .fetch_one(pool)
            .await?;
    let target = match verb {
        Verb::Grant => {
            sqlx::query_scalar(
                "SELECT to_jsonb(g) FROM authority_grants g WHERE grant_id=$1 AND tenant_id=$2",
            )
            .bind(&a.role_grant)
            .bind(&a.tenant)
            .fetch_optional(pool)
            .await?
        }
        Verb::Boundary => sqlx::query_scalar(
            "SELECT to_jsonb(b) FROM enrollment_boundaries b WHERE boundary_id=$1 AND tenant_id=$2",
        )
        .bind(&a.boundary)
        .bind(&a.tenant)
        .fetch_optional(pool)
        .await?,
    };
    let epochs = sqlx::query_as(
        "SELECT tenant_id,revocation_epoch FROM tenants WHERE tenant_id=ANY($1) ORDER BY tenant_id",
    )
    .bind(vec![a.tenant.clone(), b.tenant.clone()])
    .fetch_all(pool)
    .await?;
    let retired = sqlx::query_scalar("SELECT role_id FROM role_retirements WHERE role_id=$1")
        .bind(&b.role)
        .fetch_all(pool)
        .await?;
    let caller_local_grant =
        sqlx::query_scalar("SELECT status FROM authority_grants WHERE grant_id=$1")
            .bind(&b.role_grant)
            .fetch_one(pool)
            .await?;
    let actor = actor_handle_for_subject(&grant.subject).to_string();
    let admissions = sqlx::query_scalar("SELECT to_jsonb(r) FROM authorization_records r WHERE tenant_id=$1 AND actor=$2 ORDER BY record_id")
        .bind(&a.tenant).bind(&actor).fetch_all(pool).await?;
    let effects = sqlx::query_scalar("SELECT to_jsonb(e) FROM administrative_effects e JOIN authorization_records r USING(record_id) WHERE e.tenant_id=$1 AND r.actor=$2 ORDER BY e.record_id")
        .bind(&a.tenant).bind(&actor).fetch_all(pool).await?;
    Ok(Snapshot {
        source,
        parent,
        target,
        epochs,
        retired,
        caller_local_grant,
        admissions,
        effects,
    })
}

fn epoch_of(s: &Snapshot, tenant: &str) -> i64 {
    s.epochs.iter().find(|r| r.0 == tenant).unwrap().1
}

async fn run(verb: Verb, order: Order) {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let a = world(&client, &base, "foreign-admin-target").await;
    let b = world(&client, &base, "foreign-admin-caller").await;
    let caller: AgentRoleId = b.role.parse().unwrap();
    let grant = issue(&pool, &a, caller).await;
    let before = snapshot(&pool, &a, &b, &grant, verb).await.unwrap();
    assert!(before.admissions.is_empty() && before.effects.is_empty() && before.retired.is_empty());
    assert_eq!(before.source["status"], "active");
    assert_eq!(before.parent["status"], "active");
    assert_eq!(before.source["tenant_id"], a.tenant);
    assert_eq!(before.source["subject_kind"], "role");
    assert_eq!(before.source["subject_id"], b.role);
    assert_eq!(before.source["boundary_id"], grant.boundary_id);
    assert_eq!(before.source["actions"], json!(["tenant_admin"]));
    assert_eq!(before.source["selector"], json!({"kind":"tenant_wide"}));
    let (path, body) = verb.request(&a);
    let retire_path = format!("/v1/admin/roles/{}/retire", b.role);
    let retire_body = json!({"tenant_id":b.tenant,"reason":"controlled foreign caller retirement"});
    let mut observed = None;
    let mut writer_wait = None;
    let mut writer_finished = None;
    let result;
    let retired;
    let during;
    match order {
        Order::Live | Order::FreshRetired => {
            retired = if matches!(order, Order::FreshRetired) {
                Some(breaker(&client, &base, &retire_path, &b.human, retire_body).await)
            } else {
                None
            };
            during = snapshot(&pool, &a, &b, &grant, verb).await.unwrap();
            result = breaker(&client, &base, &path, &b.role, body).await;
        }
        Order::QueuedRetired => {
            let holder = hold_target(&pool, a.tenant.parse().unwrap()).await;
            let holder_pid = holder.backend;
            let action = spawn_request(&client, &base, &path, &b.role, body);
            let wait = observe(&pool, holder_pid, &[], &action).await;
            let writer = spawn_request(&client, &base, &retire_path, &b.human, retire_body);
            let retired_result = consume(writer).await;
            let snap = snapshot(&pool, &a, &b, &grant, verb).await;
            let finished = action.is_finished();
            let released = holder.release().await;
            let action_result = consume(action).await;
            released.expect("canonical target holder consumed before assertions");
            let wait = wait.unwrap().expect("actual queued target-guard wait");
            assert!(
                !finished
                    && wait.query.contains("tenant_authority_guards")
                    && wait.blockers.contains(&holder_pid),
                "{wait:?}"
            );
            observed = Some(wait);
            during = snap.unwrap();
            result = action_result.unwrap();
            retired = Some(retired_result.unwrap());
        }
        Order::EarlierAction => {
            let mut held = hold_effect(&pool, &a, verb).await;
            let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            let action = spawn_request(&client, &base, &path, &b.role, body);
            let wait = observe(&pool, blocker, &[], &action).await;
            let writer = spawn_request(&client, &base, &retire_path, &b.human, retire_body);
            if let Ok(Some(wait)) = &wait {
                writer_wait = Some(observe(&pool, wait.pid, &[wait.pid], &writer).await);
            }
            writer_finished = Some(writer.is_finished());
            let snap = snapshot(&pool, &a, &b, &grant, verb).await;
            let finished = action.is_finished();
            let released = release_effect(&pool, held).await;
            let action_result = consume(action).await;
            let retired_result = consume(writer).await;
            released.expect("scoped effect trigger and holder removed");
            let wait = wait.unwrap().expect("actual earlier effect INSERT wait");
            assert!(
                !finished
                    && wait.query.contains("INSERT INTO administrative_effects")
                    && wait.blockers.contains(&blocker),
                "{wait:?}"
            );
            observed = Some(wait);
            during = snap.unwrap();
            result = action_result.unwrap();
            retired = Some(retired_result.unwrap());
        }
    }
    let after = snapshot(&pool, &a, &b, &grant, verb).await.unwrap();
    eprintln!("ADMIN_REVOCATION {verb:?}/{order:?} result={result:?} retired={retired:?} observed={observed:?} writer_wait={writer_wait:?} writer_finished={writer_finished:?} before={before:?} during={during:?} after={after:?}");
    assert_eq!(
        during.target, before.target,
        "uncommitted action cannot appear in independent readback"
    );
    assert_eq!(
        during.source, before.source,
        "B retirement must not revoke A's independently issued grant"
    );
    assert_eq!(
        during.parent, before.parent,
        "target authority remains active before A commits"
    );
    assert!(during.admissions.is_empty() && during.effects.is_empty());
    if let Some((status, receipt, body)) = retired {
        assert_eq!(status, 200, "public B retirement: {body}");
        assert!(receipt.is_some());
        assert_eq!(after.retired, vec![b.role.clone()]);
        assert_eq!(after.caller_local_grant, "revoked");
        assert_eq!(
            epoch_of(&after, &b.tenant),
            epoch_of(&before, &b.tenant) + 1
        );
    }
    match order {
        Order::FreshRetired | Order::QueuedRetired => {
            assert_eq!(
                during.retired,
                vec![b.role.clone()],
                "caller retirement committed first"
            );
            assert_eq!(
                result.0, 403,
                "retired foreign administrator must not apply a fresh effect: {result:?}"
            );
            assert_eq!(after.target, before.target);
            assert_eq!(epoch_of(&after, &a.tenant), epoch_of(&before, &a.tenant));
            assert!(
                result.1.is_none(),
                "pre-admission principal refusal invents no receipt"
            );
            assert!(after.effects.is_empty());
            assert!(
                after.admissions.is_empty(),
                "principal refusal precedes admission"
            );
        }
        Order::Live | Order::EarlierAction => {
            assert_eq!(result.0, 200, "the matched live action applies: {result:?}");
            assert_eq!(after.admissions.len(), 1);
            let admission = &after.admissions[0];
            assert_eq!(
                Some(admission["record_id"].as_str().unwrap()),
                result.1.as_deref()
            );
            assert_eq!(admission["decision"], "allowed");
            assert_eq!(admission["action"], "tenant_admin");
            assert_eq!(admission["grant_id"], grant.grant_id);
            assert_eq!(admission["boundary_id"], grant.boundary_id);
            assert_eq!(after.effects.len(), 1);
            let effect = &after.effects[0];
            assert_eq!(effect["record_id"], admission["record_id"]);
            assert_eq!(effect["tenant_id"], a.tenant);
            assert_eq!(effect["operation"]["kind"], verb.kind());
            assert_eq!(effect["outcome"], json!({"kind":"applied"}));
            let target = after.target.as_ref().unwrap();
            assert_eq!(target["status"], "revoked");
            assert_eq!(target["revoked_at"], effect["effected_at"]);
            assert_eq!(
                epoch_of(&after, &a.tenant),
                epoch_of(&before, &a.tenant) + 1
            );
            assert_eq!(
                effect["submitted_reason"],
                "controlled foreign administrator"
            );
            if matches!(order, Order::EarlierAction) {
                let wait = writer_wait
                    .unwrap()
                    .unwrap()
                    .expect("B retirement must wait for the admitted A action");
                assert!(wait.query.contains("tenant_authority_guards"), "{wait:?}");
                assert_eq!(writer_finished, Some(false));
                assert!(
                    during.retired.is_empty(),
                    "B retirement cannot commit before the admitted action finishes"
                );
            }
        }
    }
}

#[tokio::test]
async fn a_grant_live() {
    run(Verb::Grant, Order::Live).await
}
#[tokio::test]
async fn b_grant_fresh_retired() {
    run(Verb::Grant, Order::FreshRetired).await
}
#[tokio::test]
async fn c_grant_queued_retired() {
    run(Verb::Grant, Order::QueuedRetired).await
}
#[tokio::test]
async fn d_grant_earlier_action() {
    run(Verb::Grant, Order::EarlierAction).await
}
#[tokio::test]
async fn e_boundary_live() {
    run(Verb::Boundary, Order::Live).await
}
#[tokio::test]
async fn f_boundary_fresh_retired() {
    run(Verb::Boundary, Order::FreshRetired).await
}
#[tokio::test]
async fn g_boundary_queued_retired() {
    run(Verb::Boundary, Order::QueuedRetired).await
}
#[tokio::test]
async fn h_boundary_earlier_action() {
    run(Verb::Boundary, Order::EarlierAction).await
}

#[tokio::test]
async fn i_self_revocation_keeps_the_strongest_target_mode() {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let mut a = world(&client, &base, "self-revocation").await;
    let grant = issue(&pool, &a, a.role.parse().unwrap()).await;
    // Revoke the very source that admits this role, once, under its own tenant.
    a.role_grant = grant.grant_id.clone();
    let before = snapshot(&pool, &a, &a, &grant, Verb::Grant).await.unwrap();
    let holder = hold_target(&pool, a.tenant.parse().unwrap()).await;
    let blocker = holder.backend;
    let (path, body) = Verb::Grant.request(&a);
    let action = spawn_request(&client, &base, &path, &a.role, body);
    let wait = observe(&pool, blocker, &[], &action).await;
    let during = snapshot(&pool, &a, &a, &grant, Verb::Grant).await;
    let finished = action.is_finished();
    let released = holder.release().await;
    let result = consume(action).await;
    released.expect("same-tenant holder consumed");
    let wait = wait
        .unwrap()
        .expect("the final Exclusive writer waits behind Shared");
    let during = during.unwrap();
    let result = result.unwrap();
    let after = snapshot(&pool, &a, &a, &grant, Verb::Grant).await.unwrap();
    eprintln!("ADMIN_REVOCATION_SELF wait={wait:?} result={result:?} before={before:?} during={during:?} after={after:?}");
    assert!(
        !finished && wait.query.contains("FOR NO KEY UPDATE") && wait.blockers.contains(&blocker)
    );
    assert_eq!(during, before);
    assert_eq!(result.0, 200);
    assert_eq!(after.source["status"], "revoked");
    assert_eq!(after.target.as_ref().unwrap()["status"], "revoked");
    assert_eq!(
        epoch_of(&after, &a.tenant),
        epoch_of(&before, &a.tenant) + 1
    );
    assert_eq!(after.admissions.len(), 1);
    assert_eq!(after.effects.len(), 1);
    assert_eq!(after.admissions[0]["decision"], "allowed");
    assert_eq!(after.admissions[0]["grant_id"], grant.grant_id);
    assert_eq!(
        Some(after.admissions[0]["record_id"].as_str().unwrap()),
        result.1.as_deref()
    );
    assert_eq!(
        after.effects[0]["record_id"],
        after.admissions[0]["record_id"]
    );
    assert_eq!(after.effects[0]["outcome"], json!({"kind":"applied"}));
    assert_eq!(after.source["revoked_at"], after.effects[0]["effected_at"]);
}

#[tokio::test]
async fn j_invalid_reasons_keep_the_eligible_admission_without_effect() {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let a = world(&client, &base, "reason-target").await;
    let b = world(&client, &base, "reason-caller").await;
    let grant = issue(&pool, &a, b.role.parse().unwrap()).await;
    let before = snapshot(&pool, &a, &b, &grant, Verb::Grant).await.unwrap();
    let path = format!("/v1/admin/grants/{}/revoke", a.role_grant);
    for (index, reason) in [String::new(), "x".repeat(1025), "operator\nnote".into()]
        .into_iter()
        .enumerate()
    {
        let result = breaker(
            &client,
            &base,
            &path,
            &b.role,
            json!({"tenant_id":a.tenant,"reason":reason}),
        )
        .await;
        let after = snapshot(&pool, &a, &b, &grant, Verb::Grant).await.unwrap();
        eprintln!("ADMIN_REVOCATION_REASON index={index} result={result:?} after={after:?}");
        assert_eq!(result.0, 400);
        assert_eq!(result.2["code"], "invalid_command");
        let receipt = result
            .1
            .as_deref()
            .expect("eligible invalid reason retains its actual admission");
        let admission = after
            .admissions
            .iter()
            .find(|a| a["record_id"].as_str() == Some(receipt))
            .unwrap();
        assert_eq!(admission["decision"], "allowed");
        assert_eq!(admission["grant_id"], grant.grant_id);
        assert_eq!(admission["boundary_id"], grant.boundary_id);
        assert_eq!(after.admissions.len(), index + 1);
        assert!(after.effects.is_empty());
        assert_eq!(after.target, before.target);
        assert_eq!(after.source, before.source);
        assert_eq!(after.epochs, before.epochs);
    }
}
