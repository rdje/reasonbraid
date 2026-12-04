//! Ordinary global-actor cap controls, owned by PEER-COLLAB .14.4.2.
use super::*;
use reasonbraid_core::{
    actor_handle_for_subject, AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RiskClass,
    TargetSelector,
};

const INSERT_HOLD: i64 = 70_021_441;

async fn cross_tenant_grant(pool: &PgPool, target: &CallWorld, human: &str) -> AuthorityGrant {
    let (boundary_id, starts, ends): (
        String,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    ) = sqlx::query_as(
        "SELECT boundary_id,valid_from,expires_at FROM enrollment_boundaries \
         WHERE tenant_id=$1 AND status='active'",
    )
    .bind(&target.tenant)
    .fetch_one(pool)
    .await
    .unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("grt_actor_cap_{}", target.thread_id),
        boundary_id,
        tenant_id: target.tenant.parse().unwrap(),
        issuer: target.human_id.parse().unwrap(),
        subject: GrantSubject::Human(human.parse().unwrap()),
        actions: vec![GrantAction::ThreadInvite],
        selector: TargetSelector::Threads {
            threads: vec![target.thread_id.parse().unwrap()],
        },
        risk_ceiling: RiskClass::Low,
        spend_limits: None,
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: starts.into(),
        expires_at: ends.into(),
        status: GrantStatus::Active,
    };
    // Published trusted issuance, not raw authority insertion or an HTTP grant route.
    reasonbraid_server::create_grant(pool, &grant)
        .await
        .unwrap();
    grant
}

fn actor(human: &str) -> String {
    actor_handle_for_subject(&GrantSubject::Human(human.parse().unwrap())).to_string()
}

async fn counts(
    pool: &PgPool,
    world: &CallWorld,
    initiator: &str,
) -> (i64, i64, i64, i64, i64, i64) {
    sqlx::query_as(
        "SELECT \
         (SELECT count(*) FROM recruitment_calls WHERE status='open' AND initiator=$3), \
         (SELECT count(*) FROM recruitment_calls WHERE tenant_id=$1), \
         (SELECT count(*) FROM recruitment_offers o JOIN recruitment_calls c \
          ON c.call_id=o.call_id WHERE c.tenant_id=$1), \
         (SELECT count(*) FROM authorization_records WHERE tenant_id=$1 \
          AND action='thread_invite' AND target_thread=$2 AND decision='allowed'), \
         (SELECT count(*) FROM authorization_records WHERE tenant_id=$1 \
          AND action='thread_invite' AND target_thread=$2 AND decision='denied'), \
         (SELECT count(*) FROM storm_refusals WHERE tenant_id=$1)",
    )
    .bind(&world.tenant)
    .bind(&world.thread_id)
    .bind(initiator)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Refusal {
    initiator: String,
    control: String,
    limit_value: Option<i64>,
    target: Option<String>,
}

async fn actor_refusals(pool: &PgPool, world: &CallWorld) -> Vec<Refusal> {
    sqlx::query_as(
        "SELECT initiator,control,limit_value,target FROM storm_refusals WHERE tenant_id=$1",
    )
    .bind(&world.tenant)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn expected_refusal(human: &str, world: &CallWorld) -> Vec<Refusal> {
    vec![Refusal {
        initiator: human.to_owned(),
        control: "open_calls_per_initiator".to_owned(),
        limit_value: Some(4),
        target: Some(world.thread_id.clone()),
    }]
}

#[derive(Debug, sqlx::FromRow)]
struct Wait {
    pid: i32,
    query: String,
    blockers: Vec<i32>,
}

async fn wait_on<T>(
    pool: &PgPool,
    blockers: &[i32],
    exclude: &[i32],
    request: &tokio::task::JoinHandle<T>,
) -> Result<Option<Wait>, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if request.is_finished() {
            return Ok(None);
        }
        let wait = sqlx::query_as(
            "SELECT pid,query,pg_blocking_pids(pid) AS blockers FROM pg_stat_activity \
             WHERE datname=current_database() AND wait_event_type='Lock' \
               AND pg_blocking_pids(pid) && $1 AND NOT (pid=ANY($2))",
        )
        .bind(blockers)
        .bind(exclude)
        .fetch_optional(pool)
        .await?;
        if wait.is_some() || tokio::time::Instant::now() >= deadline {
            return Ok(wait);
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

async fn consume(
    mut request: tokio::task::JoinHandle<(u16, Value)>,
) -> Result<(u16, Value), String> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut request).await {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(_) => {
            request.abort();
            let _ = request.await;
            Err("actor-cap HTTP task exceeded consumed deadline".to_owned())
        }
    }
}

#[tokio::test]
async fn sequential_cross_tenant_calls_share_one_actor_cap() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let a = call_world(&client, &base, "actor-sequential-a", 1).await;
    let b = call_world(&client, &base, "actor-sequential-b", 1).await;
    let grant = cross_tenant_grant(&pool, &b, &a.human_id).await;
    for world in [&a, &a, &a, &b] {
        let result = post(
            &client,
            &base,
            "/v1/calls",
            &a.human_id,
            &call_body(world, 1, 2),
        )
        .await;
        assert_eq!(result.0, 200, "trusted cross-tenant authority: {result:?}");
        assert_eq!(result.1["offered_to"], 1);
    }
    let refused = post(
        &client,
        &base,
        "/v1/calls",
        &a.human_id,
        &call_body(&b, 1, 2),
    )
    .await;
    let initiator = actor(&a.human_id);
    let a_counts = counts(&pool, &a, &initiator).await;
    let b_counts = counts(&pool, &b, &initiator).await;
    let selected: Vec<(String, String)> = sqlx::query_as(
        "SELECT decision,grant_id FROM authorization_records \
         WHERE tenant_id=$1 AND action='thread_invite' AND target_thread=$2 ORDER BY record_id",
    )
    .bind(&b.tenant)
    .bind(&b.thread_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    println!("ACTOR_CAP sequential grant={} actor={initiator} A={a_counts:?} B={b_counts:?} selected={selected:?} refused={refused:?}", grant.grant_id);
    assert_eq!(refused.0, 429);
    assert_eq!(refused.1["code"], "storm_control");
    assert_eq!(a_counts, (4, 3, 3, 3, 0, 0));
    assert_eq!(b_counts, (4, 1, 1, 2, 0, 1));
    assert_eq!(selected.len(), 2);
    assert!(selected
        .iter()
        .all(|row| row == &("allowed".to_owned(), grant.grant_id.clone())));
    assert_eq!(
        actor_refusals(&pool, &b).await,
        expected_refusal(&a.human_id, &b)
    );
}

#[tokio::test]
async fn concurrent_cross_tenant_calls_cannot_exceed_one_actor_cap() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let a = call_world(&client, &base, "actor-race-a", 1).await;
    let b = call_world(&client, &base, "actor-race-b", 1).await;
    cross_tenant_grant(&pool, &b, &a.human_id).await;
    for world in [&a, &a, &b] {
        let result = post(
            &client,
            &base,
            "/v1/calls",
            &a.human_id,
            &call_body(world, 1, 2),
        )
        .await;
        assert_eq!(result.0, 200, "three actual initial opens: {result:?}");
    }
    let initiator = actor(&a.human_id);
    let before_a = counts(&pool, &a, &initiator).await;
    let before_b = counts(&pool, &b, &initiator).await;
    let mut holder = hold_inserts(&pool, "recruitment_calls", INSERT_HOLD).await;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let first = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &a.human_id,
        call_body(&a, 1, 2),
    );
    let first_wait = wait_on(&pool, &[blocker], &[], &first).await;
    let second = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &a.human_id,
        call_body(&b, 1, 2),
    );
    let first_pid = first_wait
        .as_ref()
        .ok()
        .and_then(|row| row.as_ref())
        .map(|row| row.pid);
    let second_wait = wait_on(
        &pool,
        &[blocker, first_pid.unwrap_or(blocker)],
        &[first_pid.unwrap_or(blocker)],
        &second,
    )
    .await;
    let both_held = !first.is_finished() && !second.is_finished();
    // Release all fixture/request lifetimes before desired cap/order assertions.
    release_inserts(&pool, "recruitment_calls", holder).await;
    let first_result = consume(first).await;
    let second_result = consume(second).await;
    let after_a = counts(&pool, &a, &initiator).await;
    let after_b = counts(&pool, &b, &initiator).await;
    println!("ACTOR_CAP concurrent actor={initiator} beforeA={before_a:?} beforeB={before_b:?} blocker={blocker} firstWait={first_wait:?} secondWait={second_wait:?} bothHeld={both_held} first={first_result:?} second={second_result:?} afterA={after_a:?} afterB={after_b:?}");
    let first_wait = first_wait.unwrap().expect("actual first INSERT wait");
    let second_wait = second_wait.unwrap().expect("actual second actor-lock wait");
    assert!(
        first_wait.query.contains("INSERT INTO recruitment_calls"),
        "{first_wait:?}"
    );
    assert!(first_wait.blockers.contains(&blocker));
    assert_ne!(first_wait.pid, second_wait.pid);
    assert!(
        second_wait.query.contains("pg_advisory_xact_lock"),
        "{second_wait:?}"
    );
    assert!(second_wait.blockers.contains(&first_wait.pid));
    assert!(!second_wait.blockers.contains(&blocker));
    assert!(both_held);
    assert_eq!(before_a, (3, 2, 2, 2, 0, 0));
    assert_eq!(before_b, (3, 1, 1, 1, 0, 0));
    let first_result = first_result.unwrap();
    let second_result = second_result.unwrap();
    assert_eq!(
        [first_result.0, second_result.0],
        [200, 429],
        "first owns the remaining global actor slot"
    );
    assert_eq!(first_result.1["offered_to"], 1);
    assert_eq!(after_a, (4, 3, 3, 3, 0, 0));
    assert_eq!(after_b, (4, 1, 1, 2, 0, 1));
    assert_eq!(second_result.1["code"], "storm_control");
    assert_eq!(
        actor_refusals(&pool, &b).await,
        expected_refusal(&a.human_id, &b)
    );
}

#[tokio::test]
async fn distinct_cross_tenant_actors_keep_separate_allowances() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let a = call_world(&client, &base, "actor-separate-a", 1).await;
    let b = call_world(&client, &base, "actor-separate-b", 1).await;
    cross_tenant_grant(&pool, &b, &a.human_id).await;
    for world in [&a, &a, &b, &b] {
        let result = post(
            &client,
            &base,
            "/v1/calls",
            &a.human_id,
            &call_body(world, 1, 2),
        )
        .await;
        assert_eq!(result.0, 200, "first actor's four calls: {result:?}");
    }
    let independent = post(
        &client,
        &base,
        "/v1/calls",
        &b.human_id,
        &call_body(&b, 1, 2),
    )
    .await;
    let a_counts = counts(&pool, &a, &actor(&a.human_id)).await;
    let b_counts = counts(&pool, &b, &actor(&b.human_id)).await;
    println!("ACTOR_CAP distinct A={a_counts:?} B={b_counts:?} independent={independent:?}");
    assert_eq!(independent.0, 200);
    assert_eq!(independent.1["offered_to"], 1);
    assert_eq!(a_counts, (4, 2, 2, 2, 0, 0));
    assert_eq!(b_counts, (1, 3, 3, 3, 0, 0));
}

#[tokio::test]
async fn distinct_actors_in_distinct_tenants_reach_inserts_concurrently() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let a = call_world(&client, &base, "actor-independent-a", 1).await;
    let b = call_world(&client, &base, "actor-independent-b", 1).await;
    let mut holder = hold_inserts(&pool, "recruitment_calls", INSERT_HOLD).await;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let first = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &a.human_id,
        call_body(&a, 1, 2),
    );
    let first_wait = wait_on(&pool, &[blocker], &[], &first).await;
    let first_pid = first_wait
        .as_ref()
        .ok()
        .and_then(|row| row.as_ref())
        .map(|row| row.pid);
    let second = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &b.human_id,
        call_body(&b, 1, 2),
    );
    let second_wait = wait_on(&pool, &[blocker], &[first_pid.unwrap_or(blocker)], &second).await;
    let both_held = !first.is_finished() && !second.is_finished();
    release_inserts(&pool, "recruitment_calls", holder).await;
    let first_result = consume(first).await;
    let second_result = consume(second).await;
    let a_counts = counts(&pool, &a, &actor(&a.human_id)).await;
    let b_counts = counts(&pool, &b, &actor(&b.human_id)).await;
    println!("ACTOR_CAP independent blocker={blocker} firstWait={first_wait:?} secondWait={second_wait:?} bothHeld={both_held} first={first_result:?} second={second_result:?} A={a_counts:?} B={b_counts:?}");
    let first_wait = first_wait.unwrap().expect("first actor at INSERT");
    let second_wait = second_wait
        .unwrap()
        .expect("independent second actor at INSERT");
    assert_ne!(first_wait.pid, second_wait.pid);
    for wait in [&first_wait, &second_wait] {
        assert!(
            wait.query.contains("INSERT INTO recruitment_calls"),
            "{wait:?}"
        );
        assert!(wait.blockers.contains(&blocker));
    }
    assert!(both_held);
    for result in [first_result.unwrap(), second_result.unwrap()] {
        assert_eq!(result.0, 200);
        assert_eq!(result.1["offered_to"], 1);
    }
    assert_eq!(a_counts, (1, 1, 1, 1, 0, 0));
    assert_eq!(b_counts, (1, 1, 1, 1, 0, 0));
}
