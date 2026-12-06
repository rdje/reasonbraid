//! Current controls descended from DOC0293/R0747; R0770 expects fresh retry ids.
//! Captured original producers/results remain historical evidence at their revisions.
//! Matched source/actor/target fixtures and actual PostgreSQL wait edges.
//! Stored node fixtures delimit the claim; no provider invocation or node journal.
use super::*;
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorityGrant, BudgetDimensions, GrantAction,
    GrantStatus, GrantSubject, RiskClass, TargetSelector,
};

use std::sync::Arc;

const EFFECT_HOLD: i64 = 70_047_761;
// Explicit stored-fixture ceiling and request dimensions. The expected fresh
// reservation matches the reviewed administrative replay policy at the named
// original; these values do not expose or import private server modules.
const FIXTURE_CEILING: BudgetDimensions = BudgetDimensions {
    calls: Some(3),
    input_tokens: Some(6_000),
    output_tokens: Some(6_000),
    wall_clock_seconds: Some(360),
};
const EXPECTED_REPLAY_RESERVATION: BudgetDimensions = BudgetDimensions {
    calls: Some(1),
    input_tokens: Some(2_000),
    output_tokens: Some(2_000),
    wall_clock_seconds: Some(120),
};
type Reply = (u16, Option<String>, Value);

const KIND: &str = "node_command_replay_possible_duplicate";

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
        grant_id: format!("grt_admin_node_{caller}"),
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
    eprintln!("ADMIN_NODE_ISSUANCE parent_actions={actions} parent_window={starts:?}/{ends:?} grant={grant:?}");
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

#[derive(Debug, serde::Serialize)]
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
        transact(&pool, &[(tenant, GuardMode::Exclusive)], move |tx| {
            Box::pin(async move {
                let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
                    .fetch_one(tx.connection(tenant, GuardMode::Exclusive)?)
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

async fn release_effect(
    pool: &PgPool,
    held: sqlx::Transaction<'static, sqlx::Postgres>,
) -> Result<(), sqlx::Error> {
    held.commit().await?;
    sqlx::raw_sql(
        "DROP TRIGGER peer_admin_node_hold ON administrative_effects; \
         DROP FUNCTION peer_admin_node_hold()",
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn rows(pool: &PgPool, query: &str, key: &str) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar(query).bind(key).fetch_all(pool).await
}

#[derive(Debug, PartialEq, serde::Serialize)]
struct Snapshot {
    source: Value,
    parent: Value,
    target: Value,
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
    t: &Target,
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
    let target = json!({
        "nodes":rows(pool,"SELECT to_jsonb(n) FROM nodes n WHERE node_id=$1",&t.node).await?,
        "tokens":rows(pool,"SELECT to_jsonb(t) FROM node_enrollment_tokens t WHERE node_id=$1 ORDER BY token_id",&t.node).await?,
        "certificates":rows(pool,"SELECT to_jsonb(c) FROM node_certificates c WHERE node_id=$1 ORDER BY cert_fingerprint",&t.node).await?,
        "inbox":rows(pool,"SELECT to_jsonb(i) FROM node_inbox i WHERE node_id=$1 ORDER BY command_id",&t.node).await?,
        "cursor":rows(pool,"SELECT to_jsonb(c) FROM node_inbox_cursors c WHERE node_id=$1",&t.node).await?,
        "attempts":rows(pool,"SELECT to_jsonb(a) FROM node_ambiguous_attempts a WHERE node_id=$1 ORDER BY attempt_id",&t.node).await?,
        "ceilings":rows(pool,"SELECT to_jsonb(c) FROM budget_ceilings c WHERE thread_id=$1 ORDER BY ceiling_id",&t.thread).await?,
        "reservations":rows(pool,"SELECT to_jsonb(r) FROM budget_reservations r WHERE thread_id=$1 ORDER BY reservation_id",&t.thread).await?,
    });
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
    let admissions = rows(
        pool,
        "SELECT to_jsonb(r) FROM authorization_records r WHERE actor=$1 ORDER BY record_id",
        &actor,
    )
    .await?;
    let effects = rows(pool,"SELECT to_jsonb(e) FROM administrative_effects e JOIN authorization_records r USING(record_id) WHERE r.actor=$1 ORDER BY e.record_id",&actor).await?;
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

fn only_row<'a>(domain: &'a Value, name: &str) -> &'a Value {
    let rows = domain[name].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{name}: {rows:?}");
    &rows[0]
}

async fn hold_effect(pool: &PgPool, a: &World) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(EFFECT_HOLD)
        .execute(&mut *held)
        .await
        .unwrap();
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION peer_admin_node_hold() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.tenant_id='{}' AND NEW.operation->>'kind'='{}' THEN \
         PERFORM pg_advisory_xact_lock({EFFECT_HOLD}); END IF; RETURN NEW; END $$; \
         CREATE TRIGGER peer_admin_node_hold BEFORE INSERT ON administrative_effects \
         FOR EACH ROW EXECUTE FUNCTION peer_admin_node_hold()",
        a.tenant, KIND
    ))
    .execute(pool)
    .await
    .unwrap();
    held
}

struct Target {
    node: String,
    command: String,
    thread: String,
    attempt: String,
    original_reservation: Option<String>,
}

fn request(a: &World, target: &Target) -> (&'static str, Value) {
    (
        "/v1/nodes/replay",
        json!({"tenant_id":a.tenant,"node_id":target.node,"command_id":target.command,"allow_possible_duplicate":true,"reason":"controlled possible-duplicate fixture authorization"}),
    )
}

async fn prepare_target(pool: &PgPool, a: &World) -> Target {
    let mut target = Target {
        node: reasonbraid_core::NodeId::new().to_string(),
        command: format!("work_{}", uuid::Uuid::now_v7()),
        thread: reasonbraid_core::ThreadId::new().to_string(),
        attempt: format!("patt_{}", uuid::Uuid::now_v7()),
        original_reservation: None,
    };
    let host = reasonbraid_core::HostId::new().to_string();
    sqlx::query("INSERT INTO hosts(host_id,tenant_id,name) VALUES($1,$2,$3)")
        .bind(&host)
        .bind(&a.tenant)
        .bind("controlled.example")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO nodes(node_id,host_id,tenant_id) VALUES($1,$2,$3)")
        .bind(&target.node)
        .bind(&host)
        .bind(&a.tenant)
        .execute(pool)
        .await
        .unwrap();
    let ca = Arc::new(
        reasonbraid_server::ca::ensure_server_ca(pool)
            .await
            .unwrap(),
    );
    let state = reasonbraid_server::NodeChannelState::new(pool.clone(), ca);
    let mut payload = json!({"operation":"contribute","command_id":target.command});

    let ceiling = format!("ceil_{}", uuid::Uuid::now_v7());
    reasonbraid_server::create_ceiling(pool, &ceiling, &a.tenant, &target.thread, &FIXTURE_CEILING)
        .await
        .unwrap();
    let now: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let reservation = reasonbraid_server::create_reservation(
        pool,
        &ceiling,
        &a.tenant,
        &target.thread,
        &EXPECTED_REPLAY_RESERVATION,
        time::Duration::minutes(10),
        fixture_timestamp(now),
    )
    .await
    .unwrap();
    target.original_reservation = Some(reservation.reference.reservation_id.clone());
    payload["reservation"] = serde_json::to_value(reservation.reference).unwrap();
    // Exact simulated report state; the original remains held even past
    // its ordinary expiry. The controlled replay must buy a NEW hold.
    sqlx::query("UPDATE budget_reservations SET outcome_unknown_at=$2,outcome_unknown_node_id=$3,outcome_unknown_attempt_id=$4 WHERE reservation_id=$1")
            .bind(target.original_reservation.as_ref().unwrap()).bind(now).bind(&target.node).bind(&target.attempt)
            .execute(pool).await.unwrap();
    state
        .enqueue(
            &target.node,
            &target.command,
            &a.tenant,
            &target.thread,
            &payload,
        )
        .await
        .unwrap();
    let reason = "dead-lettered: retry_requires_authorization";
    sqlx::query("UPDATE node_inbox SET quarantined_at=clock_timestamp(),quarantine_reason=$3 WHERE node_id=$1 AND command_id=$2")
        .bind(&target.node).bind(&target.command).bind(reason)
        .execute(pool).await.unwrap();
    target
}

fn check_applied(t: &Target, before: &Snapshot, after: &Snapshot, reply: &Reply) {
    let record = &after.admissions[0];
    let effect = &after.effects[0];
    assert_eq!(effect["operation"]["node_id"], t.node);
    assert_eq!(before.target["nodes"], after.target["nodes"]);
    assert_eq!(before.target["ceilings"], after.target["ceilings"]);
    let old = only_row(&before.target, "inbox");
    let after_rows = after.target["inbox"].as_array().unwrap();
    assert_eq!(after_rows.len(), 2);
    let new = after_rows
        .iter()
        .find(|r| r["command_id"] == reply.2["command_id"])
        .unwrap();
    assert_ne!(new["command_id"], old["command_id"]);
    let parent = after_rows
        .iter()
        .find(|r| r["command_id"] == old["command_id"])
        .unwrap();
    let mut expected_parent = old.clone();
    expected_parent["superseded_by_command_id"] = new["command_id"].clone();
    assert_eq!(
        parent, &expected_parent,
        "the parent retains its payload/hold/quarantine"
    );
    assert_eq!(new["work_root_command_id"], old["command_id"]);
    assert!(new["superseded_by_command_id"].is_null());
    assert!(!old["quarantined_at"].is_null());
    assert!(new["quarantined_at"].is_null() && new["quarantine_reason"].is_null());
    assert!(new["cursor"].as_i64().unwrap() > old["cursor"].as_i64().unwrap());
    assert_eq!(new["decided_at"], record["decided_at"]);
    assert_eq!(
        only_row(&after.target, "cursor")["high_water"],
        new["cursor"]
    );
    for key in [
        "node_id",
        "tenant_id",
        "thread_id",
        "authz_ref",
        "acknowledged_at",
        "offered_at",
    ] {
        assert_eq!(old[key], new[key], "{key}");
    }
    assert_eq!(
        new["revocation_epoch"],
        epoch_of(after, new["tenant_id"].as_str().unwrap())
    );

    let original = t.original_reservation.as_ref().unwrap();
    let fresh = reply.2["reservation_id"].as_str().unwrap();
    assert_ne!(fresh, original);
    assert_eq!(new["payload"]["allow_possible_duplicate"], true);
    assert_eq!(new["payload"]["reservation"]["reservation_id"], fresh);
    let rows = after.target["reservations"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let retained = rows
        .iter()
        .find(|r| r["reservation_id"] == *original)
        .unwrap();
    assert_eq!(retained, only_row(&before.target, "reservations"));
    let fresh = rows.iter().find(|r| r["reservation_id"] == fresh).unwrap();
    assert_eq!(fresh["status"], "active");
    assert_eq!(fresh["tenant_id"], record["tenant_id"]);
    assert_eq!(fresh["thread_id"], t.thread);
    assert_eq!(fresh["ceiling_id"], retained["ceiling_id"]);
    assert_eq!(
        fresh["dimensions"],
        serde_json::to_value(EXPECTED_REPLAY_RESERVATION).unwrap()
    );
    assert_eq!(effect["operation"]["command_id"], t.command);
    for field in [
        "tokens",
        "certificates",
        "inbox",
        "cursor",
        "attempts",
        "reservations",
    ] {
        let changed = matches!(field, "inbox" | "cursor" | "reservations");
        if !changed {
            assert_eq!(
                before.target[field], after.target[field],
                "unaffected {field}"
            );
        }
    }
}

async fn run(order: Order) {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let a = world(&client, &base, "foreign-admin-target").await;
    let b = world(&client, &base, "foreign-admin-caller").await;
    let caller: AgentRoleId = b.role.parse().unwrap();
    let grant = issue(&pool, &a, caller).await;
    let target = prepare_target(&pool, &a).await;
    let before = snapshot(&pool, &a, &b, &grant, &target).await.unwrap();
    assert!(before.admissions.is_empty() && before.effects.is_empty() && before.retired.is_empty());
    assert_eq!(before.source["status"], "active");
    assert_eq!(before.parent["status"], "active");
    assert_eq!(before.source["tenant_id"], a.tenant);
    assert_eq!(before.source["subject_kind"], "role");
    assert_eq!(before.source["subject_id"], b.role);
    assert_eq!(before.source["boundary_id"], grant.boundary_id);
    assert_eq!(before.source["actions"], json!(["tenant_admin"]));
    assert_eq!(before.source["selector"], json!({"kind":"tenant_wide"}));
    let (path, body) = request(&a, &target);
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
            during = snapshot(&pool, &a, &b, &grant, &target).await.unwrap();
            result = breaker(&client, &base, path, &b.role, body).await;
        }
        Order::QueuedRetired => {
            let holder = hold_target(&pool, a.tenant.parse().unwrap()).await;
            let holder_pid = holder.backend;
            let action = spawn_request(&client, &base, path, &b.role, body);
            let wait = observe(&pool, holder_pid, &[], &action).await;
            let writer = spawn_request(&client, &base, &retire_path, &b.human, retire_body);
            let retired_result = consume(writer).await;
            let snap = snapshot(&pool, &a, &b, &grant, &target).await;
            let finished = action.is_finished();
            let released = holder.release().await;
            let action_result = consume(action).await;
            released.expect("canonical target holder consumed before assertions");
            let wait = wait.unwrap().expect("actual queued target-guard wait");
            assert!(
                !finished
                    && wait.query.contains("tenant_authority_guards")
                    && wait.blockers.contains(&holder_pid)
                    && wait.query.contains("FOR SHARE"),
                "{wait:?}"
            );
            observed = Some(wait);
            during = snap.unwrap();
            result = action_result.unwrap();
            retired = Some(retired_result.unwrap());
        }
        Order::EarlierAction => {
            let mut held = hold_effect(&pool, &a).await;
            let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            let action = spawn_request(&client, &base, path, &b.role, body);
            let wait = observe(&pool, blocker, &[], &action).await;
            let writer = spawn_request(&client, &base, &retire_path, &b.human, retire_body);
            if let Ok(Some(wait)) = &wait {
                writer_wait = Some(observe(&pool, wait.pid, &[wait.pid], &writer).await);
            }
            writer_finished = Some(writer.is_finished());
            let snap = snapshot(&pool, &a, &b, &grant, &target).await;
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
    let after = snapshot(&pool, &a, &b, &grant, &target).await.unwrap();
    eprintln!("ADMIN_DUPLICATE_REPLAY {order:?} result={result:?} retired={retired:?} observed={observed:?} writer_wait={writer_wait:?} writer_finished={writer_finished:?} before={before:?} during={during:?} after={after:?}");
    eprintln!(
        "ADMIN_DUPLICATE_REPLAY_JSON {}",
        json!({
            "order":format!("{order:?}"), "reply":&result, "retirement_reply":&retired,
            "observed":&observed, "writer_finished":writer_finished,
            "writer_wait":writer_wait.as_ref().map(|result| match result {
                Ok(wait) => json!({"ok":wait}),
                Err(error) => json!({"error":error.to_string()}),
            }),
            "before":&before, "during":&during, "after":&after,
        })
    );
    assert_eq!(
        after.source, before.source,
        "selected A source remains exact"
    );
    assert_eq!(after.parent, before.parent, "A parent remains exact");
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
            assert!(after.effects.is_empty());
            assert!(result.1.is_none(), "principal refusal invents no receipt");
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
            assert_eq!(effect["operation"]["kind"], KIND);
            assert_eq!(effect["outcome"], json!({"kind":"applied"}));
            assert_eq!(admission["tenant_id"], a.tenant);
            assert_eq!(
                admission["actor"],
                actor_handle_for_subject(&grant.subject).to_string()
            );
            assert_eq!(epoch_of(&after, &a.tenant), epoch_of(&before, &a.tenant));
            check_applied(&target, &before, &after, &result);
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
async fn case_5_1_duplicate_replay_live() {
    run(Order::Live).await;
}

#[tokio::test]
async fn case_5_2_duplicate_replay_fresh_retired() {
    run(Order::FreshRetired).await;
}

#[tokio::test]
async fn case_5_3_duplicate_replay_queued_retired() {
    run(Order::QueuedRetired).await;
}

#[tokio::test]
async fn case_5_4_duplicate_replay_earlier_action() {
    run(Order::EarlierAction).await;
}

async fn hold_shared(pool: &PgPool, tenant: TenantId) -> HeldTarget {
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

// Shared holders discriminate accidental over-serialization: possible-duplicate replay changes
// no authority epoch and must remain compatible in each retained scope.
#[derive(Clone, Copy, Debug)]
enum SharedCase {
    HumanTarget,
    SameRoleTarget,
    ForeignCaller,
}

async fn compatible_shared(case: SharedCase) {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let a = world(&client, &base, "duplicate-replay-shared-target").await;
    let b = world(&client, &base, "duplicate-replay-shared-caller").await;
    let principal = match case {
        SharedCase::HumanTarget => &a.human,
        SharedCase::SameRoleTarget => &a.role,
        SharedCase::ForeignCaller => &b.role,
    };
    let grant = match case {
        SharedCase::HumanTarget => None,
        _ => Some(issue(&pool, &a, principal.parse().unwrap()).await),
    };
    let target = prepare_target(&pool, &a).await;
    let old: Value = sqlx::query_scalar(
        "SELECT to_jsonb(i) FROM node_inbox i WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&target.node)
    .bind(&target.command)
    .fetch_one(&pool)
    .await
    .unwrap();
    let old_cursor: Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM node_inbox_cursors c WHERE node_id=$1")
            .bind(&target.node)
            .fetch_one(&pool)
            .await
            .unwrap();
    let old_reservations = rows(
        &pool,
        "SELECT to_jsonb(r) FROM budget_reservations r WHERE thread_id=$1 ORDER BY reservation_id",
        &target.thread,
    )
    .await
    .unwrap();
    let old_ceilings = rows(
        &pool,
        "SELECT to_jsonb(c) FROM budget_ceilings c WHERE thread_id=$1 ORDER BY ceiling_id",
        &target.thread,
    )
    .await
    .unwrap();
    assert_eq!(old_reservations.len(), 1);
    let original_hold = &old_reservations[0];
    assert_eq!(
        original_hold["reservation_id"].as_str(),
        target.original_reservation.as_deref()
    );
    assert!(original_hold["outcome_unknown_at"].is_string());
    let holder_tenant = match case {
        SharedCase::ForeignCaller => &b.tenant,
        _ => &a.tenant,
    };
    let holder = hold_shared(&pool, holder_tenant.parse().unwrap()).await;
    let holder_pid = holder.backend;
    let (path, body) = request(&a, &target);
    let action = spawn_request(&client, &base, path, principal, body);
    let reply = consume(action).await;
    let holder_present: Result<bool, sqlx::Error> = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pg_stat_activity \
         WHERE pid=$1 AND datname=current_database() AND state='idle in transaction')",
    )
    .bind(holder_pid)
    .fetch_one(&pool)
    .await;
    let released = holder.release().await;
    released.expect("Shared holder consumed before assertions");
    let reply = reply.unwrap();
    assert!(
        holder_present.unwrap(),
        "holder still had an open transaction at HTTP completion"
    );
    assert_eq!(reply.0, 200, "{case:?}: {reply:?}");
    let record: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM authorization_records r WHERE record_id=$1")
            .bind(reply.1.as_ref().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(record["decision"], "allowed");
    assert_eq!(record["action"], "tenant_admin");
    assert_eq!(record["tenant_id"], a.tenant);
    assert_eq!(record["boundary_id"], a.boundary);
    let selected: (String, String) =
        sqlx::query_as("SELECT subject_kind,subject_id FROM authority_grants WHERE grant_id=$1")
            .bind(record["grant_id"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        selected.0,
        if matches!(case, SharedCase::HumanTarget) {
            "human"
        } else {
            "role"
        }
    );
    assert_eq!(&selected.1, principal);
    let subject = if matches!(case, SharedCase::HumanTarget) {
        GrantSubject::Human(principal.parse().unwrap())
    } else {
        GrantSubject::Role(principal.parse().unwrap())
    };
    assert_eq!(
        record["actor"],
        actor_handle_for_subject(&subject).to_string()
    );
    if let Some(grant) = grant {
        assert_eq!(record["grant_id"], grant.grant_id);
    }
    let effect = load_tenant_administrative_effect(
        &pool,
        a.tenant.parse().unwrap(),
        reply.1.as_ref().unwrap().parse().unwrap(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        effect.operation,
        AdministrativeOperation::NodeCommandReplayPossibleDuplicate {
            node_id: AdministrativeTargetId::new(target.node.clone()).unwrap(),
            command_id: AdministrativeTargetId::new(target.command.clone()).unwrap(),
        }
    );
    assert!(effect.outcome.changed_protected_state());
    let new: Value = sqlx::query_scalar(
        "SELECT to_jsonb(i) FROM node_inbox i WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&target.node)
    .bind(reply.2["command_id"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(old["quarantined_at"].is_string());
    assert_eq!(
        old["quarantine_reason"],
        "dead-lettered: retry_requires_authorization"
    );
    assert!(new["quarantined_at"].is_null() && new["quarantine_reason"].is_null());
    let cursor = new["cursor"].as_i64().unwrap();
    assert!(cursor > old["cursor"].as_i64().unwrap());
    assert!(cursor > old_cursor["high_water"].as_i64().unwrap());
    let cursor_after: Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM node_inbox_cursors c WHERE node_id=$1")
            .bind(&target.node)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut expected_cursor = old_cursor;
    expected_cursor["high_water"] = new["cursor"].clone();
    assert_eq!(cursor_after, expected_cursor);
    let parent: Value = sqlx::query_scalar(
        "SELECT to_jsonb(i) FROM node_inbox i WHERE node_id=$1 AND command_id=$2",
    )
    .bind(&target.node)
    .bind(&target.command)
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut expected_parent = old.clone();
    expected_parent["superseded_by_command_id"] = new["command_id"].clone();
    assert_eq!(parent, expected_parent);
    let mut expected = old;
    for key in [
        "command_id",
        "work_root_command_id",
        "quarantined_at",
        "quarantine_reason",
        "decided_at",
        "revocation_epoch",
        "cursor",
    ] {
        expected[key] = new[key].clone();
    }
    expected["payload"]["allow_possible_duplicate"] = json!(true);
    expected["payload"]["reservation"] = new["payload"]["reservation"].clone();
    assert_eq!(new, expected);
    assert_eq!(new["revocation_epoch"], 0);
    assert_eq!(reply.2["node_id"], target.node);
    assert_ne!(reply.2["command_id"], target.command);
    assert_eq!(new["work_root_command_id"], target.command);
    let after_reservations = rows(
        &pool,
        "SELECT to_jsonb(r) FROM budget_reservations r WHERE thread_id=$1 ORDER BY reservation_id",
        &target.thread,
    )
    .await
    .unwrap();
    assert_eq!(after_reservations.len(), 2);
    let original_id = original_hold["reservation_id"].as_str().unwrap();
    let retained = after_reservations
        .iter()
        .find(|row| row["reservation_id"] == original_id)
        .unwrap();
    assert_eq!(retained, original_hold);
    let fresh = after_reservations
        .iter()
        .find(|row| row["reservation_id"] != original_id)
        .unwrap();
    assert_eq!(fresh["reservation_id"], reply.2["reservation_id"]);
    assert_eq!(
        fresh["dimensions"],
        serde_json::to_value(EXPECTED_REPLAY_RESERVATION).unwrap()
    );
    let mut expected_fresh = original_hold.clone();
    for key in ["reservation_id", "created_at", "expires_at"] {
        expected_fresh[key] = fresh[key].clone();
    }
    for key in [
        "outcome_unknown_at",
        "outcome_unknown_node_id",
        "outcome_unknown_attempt_id",
        "potentially_consumed_at",
    ] {
        expected_fresh[key] = Value::Null;
    }
    assert_eq!(fresh, &expected_fresh);
    let ceilings = rows(
        &pool,
        "SELECT to_jsonb(c) FROM budget_ceilings c WHERE thread_id=$1 ORDER BY ceiling_id",
        &target.thread,
    )
    .await
    .unwrap();
    assert_eq!(ceilings, old_ceilings);
    let reference = &new["payload"]["reservation"];
    assert_eq!(reference.as_object().unwrap().len(), 4);
    assert_eq!(reference["reservation_id"], fresh["reservation_id"]);
    assert_eq!(reference["dimensions"], fresh["dimensions"]);
    assert_eq!(new["payload"]["allow_possible_duplicate"], true);
    let instant = |value: &Value| value.as_str().unwrap().parse::<UtcTimestamp>().unwrap();
    assert_eq!(
        instant(&reference["issued_at"]),
        instant(&fresh["created_at"])
    );
    assert_eq!(
        instant(&reference["expires_at"]),
        instant(&fresh["expires_at"])
    );
    assert_eq!(
        instant(&fresh["expires_at"]).checked_duration_since(instant(&fresh["created_at"])),
        Some(std::time::Duration::from_secs(600))
    );
    assert_eq!(
        serde_json::to_value(&effect.submitted_reason).unwrap(),
        json!("controlled possible-duplicate fixture authorization")
    );
    let at = reply.2["replayed_at"]
        .as_str()
        .unwrap()
        .parse::<UtcTimestamp>()
        .unwrap();
    assert_eq!(effect.effected_at, at);
    assert_eq!(instant(&fresh["created_at"]), at);
    assert_eq!(
        new["decided_at"]
            .as_str()
            .unwrap()
            .parse::<UtcTimestamp>()
            .unwrap(),
        at
    );
    assert_eq!(
        record["decided_at"]
            .as_str()
            .unwrap()
            .parse::<UtcTimestamp>()
            .unwrap(),
        at
    );
    let epochs: Vec<i64> = sqlx::query_scalar(
        "SELECT revocation_epoch FROM tenants WHERE tenant_id=ANY($1) ORDER BY tenant_id",
    )
    .bind(vec![a.tenant, b.tenant])
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(epochs, vec![0, 0]);
    eprintln!("ADMIN_DUPLICATE_REPLAY_SHARED {case:?} holder={holder_pid} reply={reply:?} record={record:?} new={new} epochs={epochs:?}");
}

#[tokio::test]
async fn a_human_retains_compatible_shared_target() {
    compatible_shared(SharedCase::HumanTarget).await;
}

#[tokio::test]
async fn a_same_tenant_role_retains_compatible_shared_target() {
    compatible_shared(SharedCase::SameRoleTarget).await;
}

#[tokio::test]
async fn a_foreign_callers_distinct_scope_remains_compatible_shared() {
    compatible_shared(SharedCase::ForeignCaller).await;
}
