//! Actual open scope, fresh policy, recipient ordering and atomicity controls.
use super::*;
use reasonbraid_core::{AgentRoleId, TenantId};

use super::recruitment_guards::tenant_transaction;
use super::recruitment_open_clock_coordination::finite_pair;
use super::recruitment_open_role_retirement_coordination::issue_for_foreign_role;

#[derive(Debug, sqlx::FromRow)]
struct Wait {
    pid: i32,
    began_at: chrono::DateTime<chrono::Utc>,
    query: String,
}

async fn observe<T>(
    pool: &PgPool,
    blocker: i32,
    request: &tokio::task::JoinHandle<T>,
) -> Result<Option<Wait>, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if request.is_finished() {
            return Ok(None);
        }
        let wait = sqlx::query_as(
            "SELECT pid, xact_start AS began_at, query FROM pg_stat_activity \
             WHERE datname = current_database() AND xact_start IS NOT NULL \
               AND $1 = ANY(pg_blocking_pids(pid))",
        )
        .bind(blocker)
        .fetch_optional(pool)
        .await?;
        if wait.is_some() || tokio::time::Instant::now() >= deadline {
            return Ok(wait);
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

async fn consume(mut job: tokio::task::JoinHandle<(u16, Value)>) -> (u16, Value) {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut job).await {
        Ok(result) => result.expect("consume HTTP job"),
        Err(_) => {
            job.abort();
            let _ = job.await;
            panic!("HTTP job exceeded its consumed deadline");
        }
    }
}

async fn rows_result(
    pool: &PgPool,
    world: &CallWorld,
) -> Result<(i64, i64, i64, i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT \
          (SELECT count(*) FROM authorization_records WHERE tenant_id=$1 \
            AND action='thread_invite' AND target_thread=$2 AND decision='allowed'), \
          (SELECT count(*) FROM authorization_records WHERE tenant_id=$1 \
            AND action='thread_invite' AND target_thread=$2 AND decision='denied'), \
          (SELECT count(*) FROM recruitment_calls WHERE tenant_id=$1), \
          (SELECT count(*) FROM recruitment_offers o JOIN recruitment_calls c \
            ON c.call_id=o.call_id WHERE c.tenant_id=$1), \
          (SELECT count(*) FROM storm_refusals WHERE tenant_id=$1)",
    )
    .bind(&world.tenant)
    .bind(&world.thread_id)
    .fetch_one(pool)
    .await
}

async fn rows(pool: &PgPool, world: &CallWorld) -> (i64, i64, i64, i64, i64) {
    rows_result(pool, world).await.unwrap()
}

fn network(world: &CallWorld) -> Value {
    let mut body = call_body(world, 1, 4);
    body["expression"]["scope"] = json!("network");
    body
}

/// The bounded owner, not hand-built row locks, holds a complete tenant key.
async fn hold_scope(
    pool: &PgPool,
    tenant: TenantId,
) -> (
    i32,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<Result<(), tenant_transaction::GuardError>>,
) {
    let pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, released) = tokio::sync::oneshot::channel();
    let job = tokio::spawn(async move {
        tenant_transaction::transact(
            &pool,
            &[(tenant, tenant_transaction::GuardMode::Exclusive)],
            move |tx| {
                Box::pin(async move {
                    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
                        .fetch_one(tx.connection(tenant, tenant_transaction::GuardMode::Exclusive)?)
                        .await?;
                    let _ = entered_tx.send(pid);
                    let _ = released.await;
                    Ok(())
                })
            },
        )
        .await
    });
    match tokio::time::timeout(std::time::Duration::from_secs(5), entered).await {
        Ok(Ok(pid)) => (pid, release, job),
        error => {
            let _ = release.send(());
            job.abort();
            let _ = job.await;
            panic!("scope fixture did not enter: {error:?}");
        }
    }
}

async fn scope_count(partners: usize, duplicate_principal: bool) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "scope-target", 1).await;
    let mut remote = Vec::new();
    for n in 0..partners {
        let world = call_world(
            &client,
            &base,
            &format!("scope-partner-{n}"),
            usize::from(duplicate_principal && n == 0),
        )
        .await;
        finite_pair(&pool, &client, &base, &local, &world).await;
        remote.push(world);
    }
    let principal = if duplicate_principal {
        let role: AgentRoleId = remote[0].roles[0].parse().unwrap();
        issue_for_foreign_role(&pool, &local, role).await;
        role.to_string()
    } else {
        local.human_id.clone()
    };
    let (status, body) = post(&client, &base, "/v1/calls", &principal, &network(&local)).await;
    let observed = rows(&pool, &local).await;
    eprintln!("open distinct scopes={} principal_duplicate={duplicate_principal}: status={status}, rows={observed:?}, body={body}", partners+1);
    if partners == 7 {
        assert_eq!(status, 200, "{body}");
        let offered = 1 + i64::from(duplicate_principal);
        assert_eq!(body["offered_to"], offered);
        assert_eq!(observed, (1, 0, 1, offered, 0));
    } else {
        assert_eq!(status, 400, "{body}");
        assert!(body["message"].as_str().unwrap().contains("eight"));
        assert_eq!(observed, (1, 0, 0, 0, 0));
        let (status, refused) = post(&client, &base, "/v1/calls", STRANGER, &network(&local)).await;
        assert_eq!(status, 403, "{refused}");
        assert!(!refused["message"].as_str().unwrap().contains("eight"));
        assert_eq!(rows(&pool, &local).await, (1, 1, 0, 0, 0));
    }
}

#[tokio::test]
async fn exactly_eight_scopes_with_empty_partners_open_without_truncation() {
    scope_count(7, false).await;
}

#[tokio::test]
async fn principal_and_partner_duplicates_still_use_eight_distinct_scopes() {
    scope_count(7, true).await;
}

#[tokio::test]
async fn nine_scopes_refuse_with_admission_and_no_foreign_policy_or_domain() {
    scope_count(8, false).await;
}

#[tokio::test]
async fn hidden_thread_stays_hidden_when_directory_routing_exceeds_eight_scopes() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "hidden-scope-target", 1).await;
    let mut foreign_thread = None;
    for n in 0..8 {
        let remote = call_world(&client, &base, &format!("hidden-scope-{n}"), 0).await;
        finite_pair(&pool, &client, &base, &local, &remote).await;
        foreign_thread = Some(remote.thread_id);
    }
    let mut body = network(&local);
    body["thread_id"] = json!(foreign_thread.unwrap());
    let foreign = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
    body["thread_id"] = json!(format!("thr_{}", uuid::Uuid::now_v7()));
    let absent = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
    assert_eq!(foreign, absent);
    assert_eq!(foreign.0, 404, "{foreign:?}");
    assert_eq!(rows(&pool, &local).await, (0, 0, 0, 0, 0));
    let allowed: i64 = sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1 AND action='thread_invite' AND decision='allowed'")
        .bind(&local.tenant).fetch_one(&pool).await.unwrap();
    assert_eq!(
        allowed, 2,
        "each hidden target retains its own applicable admission"
    );
    let own = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(
        own.0, 400,
        "the valid own target gets the authorized scope refusal: {own:?}"
    );
    assert_eq!(rows(&pool, &local).await, (1, 0, 0, 0, 0));
}

#[tokio::test]
async fn oversized_routing_that_shrinks_requires_a_fresh_complete_context() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "shrink-target", 1).await;
    let mut partners = Vec::new();
    for n in 0..8 {
        let remote = call_world(&client, &base, &format!("shrink-{n}"), usize::from(n == 0)).await;
        finite_pair(&pool, &client, &base, &local, &remote).await;
        partners.push(remote.tenant);
    }
    let mut holder = reasonbraid_server::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1,hashtext($2))")
        .bind(0x5EC5_i32)
        .bind(&local.tenant)
        .execute(&mut *holder)
        .await
        .unwrap();
    let blocker = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        network(&local),
    );
    let wait = observe(&pool, blocker, &open).await;
    // Clock-only metadata fixture after the nine-scope route caused the
    // bounded A-only refusal context. One live partner remains uncovered.
    let changed = sqlx::query("UPDATE federation_agreements SET expires_at=clock_timestamp()-interval '1 millisecond' WHERE tenant_id=$1 AND remote_tenant_id=ANY($2)")
        .bind(&local.tenant).bind(&partners[1..]).execute(&pool).await;
    let released = holder.commit().await;
    let outcome = consume(open).await;
    released.unwrap();
    changed.unwrap();
    assert!(wait
        .unwrap()
        .unwrap()
        .query
        .contains("pg_advisory_xact_lock"));
    assert_eq!(outcome.0, 409, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 0, 0, 0));
    let positive = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(positive.0, 200, "{positive:?}");
    assert_eq!(rows(&pool, &local).await, (2, 0, 1, 2, 0));
}

#[tokio::test]
async fn oversized_routing_rechecks_time_after_the_invitation_record_wait() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "admission-clock-target", 1).await;
    let mut partners = Vec::new();
    for n in 0..8 {
        let remote = call_world(
            &client,
            &base,
            &format!("admission-clock-{n}"),
            usize::from(n == 0),
        )
        .await;
        finite_pair(&pool, &client, &base, &local, &remote).await;
        partners.push(remote.tenant);
    }
    let mut holder = hold_inserts(&pool, "authorization_records", 70_021_435).await;
    let blocker = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        network(&local),
    );
    let wait = observe(&pool, blocker, &open).await;
    // Clock metadata only, after publicly establishing all real directions.
    // Seven expire AFTER the stored admission decision and BEFORE release.
    let changed: Result<Vec<chrono::DateTime<chrono::Utc>>, _> = sqlx::query_scalar(
        "UPDATE federation_agreements SET expires_at=clock_timestamp()+interval '200 milliseconds' WHERE tenant_id=$1 AND remote_tenant_id=ANY($2) RETURNING expires_at"
    ).bind(&local.tenant).bind(&partners[1..]).fetch_all(&pool).await;
    let past = match &changed {
        Ok(expiries) => match expiries.iter().max() {
            Some(at) => {
                Some(super::recruitment_open_clock_coordination::past_expiry(&pool, *at).await)
            }
            None => None,
        },
        Err(_) => None,
    };
    let during = rows_result(&pool, &local).await;
    release_inserts(&pool, "authorization_records", holder).await;
    let outcome = consume(open).await;
    let wait = wait.unwrap().unwrap();
    let expiries = changed.unwrap();
    let clock = past.unwrap().unwrap();
    let after = rows(&pool, &local).await;
    let decision: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT decided_at FROM authorization_records WHERE tenant_id=$1 AND target_thread=$2 AND action='thread_invite' AND decision='allowed'")
        .bind(&local.tenant).bind(&local.thread_id).fetch_one(&pool).await.unwrap();
    // Consume the explicit fresh positive before the desired response assertion,
    // so a failing candidate still supplies its complete retry/effect evidence.
    let positive = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    let final_rows = rows(&pool, &local).await;
    eprintln!("open scope clock after invitation record: wait={wait:?}, admission_at={decision}, expiries={expiries:?}, before_release_clock={clock}, held={during:?}, after={after:?}, outcome={outcome:?}, fresh={positive:?}, final_rows={final_rows:?}");
    assert!(wait.query.starts_with("INSERT INTO authorization_records"));
    assert_eq!(expiries.len(), 7);
    assert!(wait.began_at <= decision && expiries.iter().all(|at| decision < *at && *at < clock));
    assert_eq!(during.unwrap(), (0, 0, 0, 0, 0));
    assert_eq!(after, (1, 0, 0, 0, 0));
    assert_eq!(positive.0, 200, "{positive:?}");
    assert_eq!(final_rows, (2, 0, 1, 2, 0));
    assert_eq!(
        outcome.0, 409,
        "current two scopes need a fresh complete context, not stale scope400: {outcome:?}"
    );
}

#[tokio::test]
async fn a_separate_principal_scope_counts_toward_the_eight_scope_bound() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "separate-principal-target", 1).await;
    let identity = call_world(&client, &base, "separate-principal-identity", 1).await;
    let role: AgentRoleId = identity.roles[0].parse().unwrap();
    issue_for_foreign_role(&pool, &local, role).await;
    for n in 0..7 {
        let remote = call_world(&client, &base, &format!("separate-partner-{n}"), 0).await;
        finite_pair(&pool, &client, &base, &local, &remote).await;
    }
    let outcome = post(
        &client,
        &base,
        "/v1/calls",
        &role.to_string(),
        &network(&local),
    )
    .await;
    assert_eq!(outcome.0, 400, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 0, 0, 0));
    // The same eight directory namespaces fit for an own human principal.
    let positive = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(positive.0, 200, "{positive:?}");
    assert_eq!(rows(&pool, &local).await, (2, 0, 1, 1, 0));
}

#[tokio::test]
async fn many_local_subscribers_share_one_tenant_scope() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let local = call_world(&client, &server.base(), "many-local", 10).await;
    let (status, body) = post(
        &client,
        &server.base(),
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["offered_to"], 10);
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 10, 0));
}

#[tokio::test]
async fn inactive_historical_partners_do_not_exhaust_scope_limit() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "historical-target", 1).await;
    for n in 0..9 {
        let remote = call_world(&client, &base, &format!("historical-{n}"), 0).await;
        finite_pair(&pool, &client, &base, &local, &remote).await;
        if n % 3 == 0 {
            let (status, body) = post(
                &client,
                &base,
                "/v1/federation-agreements/revoke",
                &local.human_id,
                &json!({"tenant_id":local.tenant,"remote_tenant_id":remote.tenant}),
            )
            .await;
            assert_eq!(status, 200, "{body}");
        } else {
            // Controlled local metadata changes only: disabled visibility or a
            // past clock, after public creation of the real bilateral rows.
            sqlx::query("UPDATE federation_agreements SET directory_visibility=CASE WHEN $3 THEN false ELSE directory_visibility END, expires_at=CASE WHEN $3 THEN expires_at ELSE clock_timestamp()-interval '1 millisecond' END WHERE tenant_id=$1 AND remote_tenant_id=$2")
                .bind(&local.tenant).bind(&remote.tenant).bind(n%3==1).execute(&pool).await.unwrap();
        }
    }
    let (status, body) = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 1, 0));
}

async fn partner_guard(tenant_scope: bool) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "potential-target", 1).await;
    let remote = call_world(&client, &base, "empty-potential", 0).await;
    finite_pair(&pool, &client, &base, &local, &remote).await;
    let (blocker, release, held) = hold_scope(&pool, remote.tenant.parse().unwrap()).await;
    let body = if tenant_scope {
        call_body(&local, 1, 4)
    } else {
        network(&local)
    };
    let open = spawn_post(&client, &base, "/v1/calls", &local.human_id, body);
    let wait = observe(&pool, blocker, &open).await;
    let during = rows_result(&pool, &local).await;
    let _ = release.send(());
    let hold_result = held.await;
    let outcome = consume(open).await;
    hold_result.unwrap().unwrap();
    let wait = wait.unwrap();
    if tenant_scope {
        assert!(
            wait.is_none(),
            "tenant-scope open does not require its directory partner"
        );
        assert_eq!(during.unwrap(), (1, 0, 1, 1, 0));
    } else {
        let wait = wait.expect("empty potential partner is actually protected");
        assert!(wait.query.contains("tenant_authority_guards"));
        assert_eq!(during.unwrap(), (0, 0, 0, 0, 0));
    }
    assert_eq!(outcome.0, 200, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 1, 0));
}

#[tokio::test]
async fn empty_potential_partner_is_guarded_before_admission() {
    partner_guard(false).await;
}

#[tokio::test]
async fn tenant_scope_does_not_wait_for_an_unrelated_partner() {
    partner_guard(true).await;
}

#[tokio::test]
async fn public_route_change_between_contexts_requires_explicit_fresh_retry() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    // B is the first final key, so its wait leaves A free for a real writer
    // after the routing-only A transaction has committed.
    let first = call_world(&client, &base, "route-first", 0).await;
    let local = call_world(&client, &base, "route-target", 1).await;
    let added = call_world(&client, &base, "route-new", 1).await;
    assert!(first.tenant.parse::<TenantId>().unwrap() < local.tenant.parse::<TenantId>().unwrap());
    finite_pair(&pool, &client, &base, &local, &first).await;
    let (blocker, release, held) = hold_scope(&pool, first.tenant.parse().unwrap()).await;
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        network(&local),
    );
    let wait = observe(&pool, blocker, &open).await;
    let witnessed = matches!(&wait, Ok(Some(_)));
    let mut changes = Vec::new();
    if witnessed {
        let directions = [
            (&local.human_id, &local.tenant, &added.tenant),
            (&added.human_id, &added.tenant, &local.tenant),
        ];
        for (admin, tenant, counterpart) in directions {
            changes.push(post(&client, &base, "/v1/federation-agreements", admin,
                &json!({"tenant_id":tenant,"remote_tenant_id":counterpart,"directory_visibility":true,"recruitment":false,"expires_at":(chrono::Utc::now()+chrono::Duration::hours(1)).to_rfc3339()})).await);
        }
        for (admin, tenant, counterpart) in directions {
            changes.push(
                post(
                    &client,
                    &base,
                    "/v1/federation-agreements/accept",
                    admin,
                    &json!({"tenant_id":tenant,"remote_tenant_id":counterpart}),
                )
                .await,
            );
        }
    }
    let during = rows_result(&pool, &local).await;
    let _ = release.send(());
    let hold_result = held.await;
    let outcome = consume(open).await;
    hold_result.unwrap().unwrap();
    assert_eq!(changes.len(), 4);
    assert!(changes.iter().all(|r| r.0 == 200), "{changes:?}");
    let wait = wait.unwrap().expect("final first-key guard wait");
    assert!(wait.query.contains("tenant_authority_guards"));
    assert_eq!(during.unwrap(), (0, 0, 0, 0, 0));
    assert_eq!(outcome.0, 409, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 0, 0, 0));
    let (status, body) = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["offered_to"], 2);
    assert_eq!(rows(&pool, &local).await, (2, 0, 1, 2, 0));
}

#[tokio::test]
async fn grant_only_role_without_enrollment_preserves_invitation_compatibility() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let local = call_world(&client, &server.base(), "grant-only", 1).await;
    let role: AgentRoleId = format!("rol_{}", uuid::Uuid::now_v7()).parse().unwrap();
    let grant = issue_for_foreign_role(&pool, &local, role).await;
    let (status, body) = post(
        &client,
        &server.base(),
        "/v1/calls",
        &role.to_string(),
        &network(&local),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 1, 0));
    let source: (String, String) = sqlx::query_as("SELECT grant_id,boundary_id FROM authorization_records WHERE tenant_id=$1 AND action='thread_invite' AND target_thread=$2 AND decision='allowed'")
        .bind(&local.tenant).bind(&local.thread_id).fetch_one(&pool).await.unwrap();
    assert_eq!(source, (grant.grant_id, grant.boundary_id));
}

async fn recipient_retirement(foreign: bool, writer_first: bool) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "recipient-target", 1).await;
    let remote = call_world(&client, &base, "recipient-foreign", 1).await;
    finite_pair(&pool, &client, &base, &local, &remote).await;
    let recipient = if foreign { &remote } else { &local };
    let path = format!("/v1/admin/roles/{}/retire", recipient.roles[0]);
    let retirement = json!({"tenant_id":recipient.tenant,"reason":"recipient guard ordering"});
    let outcome;
    let retired;
    if writer_first {
        retired = post(&client, &base, &path, &recipient.human_id, &retirement).await;
        outcome = post(
            &client,
            &base,
            "/v1/calls",
            &local.human_id,
            &network(&local),
        )
        .await;
    } else {
        let mut holder = hold_inserts(&pool, "recruitment_calls", 70_021_432).await;
        let blocker = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *holder)
            .await
            .unwrap();
        let open = spawn_post(
            &client,
            &base,
            "/v1/calls",
            &local.human_id,
            network(&local),
        );
        let open_wait = observe(&pool, blocker, &open).await;
        let writer = spawn_post(&client, &base, &path, &recipient.human_id, retirement);
        let writer_wait = match &open_wait {
            Ok(Some(w)) => observe(&pool, w.pid, &writer).await,
            _ => Ok(None),
        };
        let finished = writer.is_finished();
        let during = rows_result(&pool, &local).await;
        release_inserts(&pool, "recruitment_calls", holder).await;
        outcome = consume(open).await;
        retired = consume(writer).await;
        assert!(open_wait
            .unwrap()
            .unwrap()
            .query
            .contains("INSERT INTO recruitment_calls"));
        assert!(!finished);
        assert!(writer_wait
            .unwrap()
            .unwrap()
            .query
            .contains("tenant_authority_guards"));
        assert_eq!(during.unwrap(), (0, 0, 0, 0, 0));
    }
    assert_eq!(retired.0, 200, "{retired:?}");
    assert_eq!(outcome.0, 200, "{outcome:?}");
    assert_eq!(outcome.1["offered_to"], if writer_first { 1 } else { 2 });
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM recruitment_offers WHERE call_id=$1 AND role_id=$2",
    )
    .bind(outcome.1["call_id"].as_str().unwrap())
    .bind(&recipient.roles[0])
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, i64::from(!writer_first));
}

#[tokio::test]
async fn local_recipient_retirement_waits_for_earlier_open() {
    recipient_retirement(false, false).await;
}
#[tokio::test]
async fn foreign_recipient_retirement_waits_for_earlier_open() {
    recipient_retirement(true, false).await;
}
#[tokio::test]
async fn local_recipient_retired_first_is_not_offered() {
    recipient_retirement(false, true).await;
}
#[tokio::test]
async fn foreign_recipient_retired_first_is_not_offered() {
    recipient_retirement(true, true).await;
}

async fn source_expiry(parent: bool) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "invite-expiry", 1).await;
    let mut holder = reasonbraid_server::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1,hashtext($2))")
        .bind(0x5EC5_i32)
        .bind(&local.tenant)
        .execute(&mut *holder)
        .await
        .unwrap();
    let blocker = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        call_body(&local, 1, 4),
    );
    let wait = observe(&pool, blocker, &open).await;
    // Clock fixture only; actual grants/boundaries come from public enrollment.
    let changed: Result<chrono::DateTime<chrono::Utc>, _> = if parent {
        sqlx::query_scalar("UPDATE enrollment_boundaries SET expires_at=clock_timestamp()+interval '200 milliseconds' WHERE tenant_id=$1 RETURNING expires_at")
            .bind(&local.tenant).fetch_one(&pool).await
    } else {
        sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '200 milliseconds' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 RETURNING expires_at")
            .bind(&local.tenant).bind(&local.human_id).fetch_one(&pool).await
    };
    let past = match &changed {
        Ok(at) => Some(super::recruitment_open_clock_coordination::past_expiry(&pool, *at).await),
        Err(_) => None,
    };
    let released = holder.commit().await;
    let outcome = consume(open).await;
    released.unwrap();
    let expires = changed.unwrap();
    let wait = wait.unwrap().unwrap();
    let after_clock = past.unwrap().unwrap();
    eprintln!("open source expiry parent={parent}: wait={wait:?}, expires={expires}, before_release_clock={after_clock}, outcome={outcome:?}");
    assert!(wait.query.contains("pg_advisory_xact_lock"));
    assert!(wait.began_at < expires && after_clock > expires);
    assert_eq!(outcome.0, 403, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (0, 1, 0, 0, 0));
}

#[tokio::test]
async fn invitation_grant_expiry_after_advisory_wait_denies_without_domain() {
    source_expiry(false).await;
}
#[tokio::test]
async fn invitation_parent_expiry_after_advisory_wait_denies_without_domain() {
    source_expiry(true).await;
}

async fn directory_expiry_after_insert(direction: lock_wait::ExpireDirection) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "post-insert-target", 1).await;
    let remote = call_world(&client, &base, "post-insert-partner", 1).await;
    finite_pair(&pool, &client, &base, &local, &remote).await;
    let mut holder = hold_inserts(&pool, "recruitment_calls", 70_021_433).await;
    let blocker = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        network(&local),
    );
    let wait = observe(&pool, blocker, &open).await;
    let changed = super::recruitment_open_clock_coordination::set_expiry(
        &pool, &local, &remote, direction, true,
    )
    .await;
    let past = match &changed {
        Ok(at) => Some(super::recruitment_open_clock_coordination::past_expiry(&pool, *at).await),
        Err(_) => None,
    };
    let during = rows_result(&pool, &local).await;
    release_inserts(&pool, "recruitment_calls", holder).await;
    let outcome = consume(open).await;
    assert!(wait
        .unwrap()
        .unwrap()
        .query
        .contains("INSERT INTO recruitment_calls"));
    assert!(past.unwrap().unwrap() > changed.unwrap());
    assert_eq!(during.unwrap(), (0, 0, 0, 0, 0));
    assert_eq!(outcome.0, 200, "{outcome:?}");
    assert_eq!(outcome.1["offered_to"], 1);
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 1, 0));
}

#[tokio::test]
async fn local_directory_expiry_at_call_insert_is_rechecked_before_advertisement() {
    directory_expiry_after_insert(lock_wait::ExpireDirection::Local).await;
}
#[tokio::test]
async fn foreign_directory_expiry_at_call_insert_is_rechecked_before_advertisement() {
    directory_expiry_after_insert(lock_wait::ExpireDirection::Remote).await;
}

#[tokio::test]
async fn post_insert_uncovered_clock_route_rolls_back_provisional_admission() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "late-route-target", 1).await;
    let remote = call_world(&client, &base, "late-route-partner", 1).await;
    finite_pair(&pool, &client, &base, &local, &remote).await;
    super::recruitment_open_clock_coordination::set_expiry(
        &pool,
        &local,
        &remote,
        lock_wait::ExpireDirection::Local,
        false,
    )
    .await
    .unwrap();
    let mut holder = hold_inserts(&pool, "recruitment_calls", 70_021_434).await;
    let blocker = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        network(&local),
    );
    let wait = observe(&pool, blocker, &open).await;
    // Deliberate metadata fixture, not a published-writer race: restoring a
    // previously expired own clock introduces an uncovered route after INSERT.
    let changed = sqlx::query("UPDATE federation_agreements SET expires_at=clock_timestamp()+interval '1 hour' WHERE tenant_id=$1 AND remote_tenant_id=$2")
        .bind(&local.tenant).bind(&remote.tenant).execute(&pool).await;
    release_inserts(&pool, "recruitment_calls", holder).await;
    let outcome = consume(open).await;
    changed.unwrap();
    assert!(wait
        .unwrap()
        .unwrap()
        .query
        .contains("INSERT INTO recruitment_calls"));
    assert_eq!(outcome.0, 409, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (0, 0, 0, 0, 0));
    let positive = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(positive.0, 200, "{positive:?}");
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 2, 0));
}

#[tokio::test]
async fn real_rls_app_role_reads_own_projection_and_resets_claim_on_reuse() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "rls-open", 1).await;
    sqlx::raw_sql("CREATE ROLE rb_open_rls_probe LOGIN; GRANT USAGE ON SCHEMA public TO rb_open_rls_probe; GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO rb_open_rls_probe; GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO rb_open_rls_probe")
        .execute(&pool).await.unwrap();
    let probe = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with(
            pool.connect_options()
                .as_ref()
                .clone()
                .username("rb_open_rls_probe"),
        )
        .await
        .unwrap();
    let unclaimed: i64 = sqlx::query_scalar("SELECT count(*) FROM aggregate_state")
        .fetch_one(&probe)
        .await
        .unwrap();
    let app = TestServer::start(&probe).await;
    let outcome = post(
        &client,
        &app.base(),
        "/v1/calls",
        &local.human_id,
        &call_body(&local, 1, 4),
    )
    .await;
    let claim: Option<String> =
        sqlx::query_scalar("SELECT NULLIF(current_setting('app.tenant_id',true),'')")
            .fetch_one(&probe)
            .await
            .unwrap();
    let after_unclaimed: i64 = sqlx::query_scalar("SELECT count(*) FROM aggregate_state")
        .fetch_one(&probe)
        .await
        .unwrap();
    app._handle.abort();
    let _ = app._handle.await;
    probe.close().await;
    sqlx::raw_sql("DROP OWNED BY rb_open_rls_probe; DROP ROLE rb_open_rls_probe")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(unclaimed, 0);
    assert_eq!(outcome.0, 200, "{outcome:?}");
    assert_eq!(claim, None);
    assert_eq!(after_unclaimed, 0);
    assert_eq!(rows(&pool, &local).await, (1, 0, 1, 1, 0));
}

#[tokio::test]
async fn tenant_cap_retains_one_typed_refusal_and_invitation() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "tenant-cap", 1).await;
    let mut principals = Vec::new();
    for _ in 0..3 {
        let role: AgentRoleId = format!("rol_{}", uuid::Uuid::now_v7()).parse().unwrap();
        issue_for_foreign_role(&pool, &local, role).await;
        principals.push(role.to_string());
    }
    for principal in &principals[..2] {
        for _ in 0..4 {
            let result = post(
                &client,
                &base,
                "/v1/calls",
                principal,
                &call_body(&local, 1, 4),
            )
            .await;
            assert_eq!(result.0, 200, "{result:?}");
        }
    }
    let outcome = post(
        &client,
        &base,
        "/v1/calls",
        &principals[2],
        &call_body(&local, 1, 4),
    )
    .await;
    assert_eq!(outcome.0, 429, "{outcome:?}");
    assert_eq!(rows(&pool, &local).await, (9, 0, 8, 8, 1));
    let recorded: (String,i64,String,String,String) = sqlx::query_as("SELECT control,limit_value,initiator,target,message FROM storm_refusals WHERE tenant_id=$1")
        .bind(&local.tenant).fetch_one(&pool).await.unwrap();
    assert_eq!(
        recorded,
        (
            "open_calls_per_tenant".to_owned(),
            8,
            principals[2].clone(),
            local.thread_id.clone(),
            outcome.1["message"].as_str().unwrap().to_owned()
        )
    );
}

#[tokio::test]
async fn foreign_and_missing_initiating_sources_refuse_before_audience_decode() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "audience-target", 1).await;
    let foreign = call_world(&client, &base, "audience-foreign", 0).await;
    let grant: String = sqlx::query_scalar(
        "SELECT grant_id FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human'",
    )
    .bind(&foreign.tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    // Deliberately corrupt only the foreign audience; the own lookup must not
    // decode it or accept its absent/local audience as an unbounded own grant.
    sqlx::query("UPDATE authority_grants SET auto_bounds='{\"audience\":\"unreadable\"}'::jsonb WHERE grant_id=$1")
        .bind(&grant).execute(&pool).await.unwrap();
    let mut answers = Vec::new();
    for source in [&grant, "grt_missing_open_source"] {
        sqlx::query("UPDATE aggregate_state SET state=jsonb_set(state,'{initiating_grant}',to_jsonb($3::text)) WHERE tenant_id=$1 AND aggregate_id=$2 AND aggregate_type='thread'")
            .bind(&local.tenant).bind(&local.thread_id).bind(source).execute(&pool).await.unwrap();
        answers.push(
            post(
                &client,
                &base,
                "/v1/calls",
                &local.human_id,
                &network(&local),
            )
            .await,
        );
    }
    assert_eq!(answers[0], answers[1]);
    assert_eq!(answers[0].0, 403, "{answers:?}");
    assert_eq!(rows(&pool, &local).await, (2, 0, 0, 0, 0));
    // Existing own unbounded grant remains a positive, distinguished from no row.
    let own: String = sqlx::query_scalar(
        "SELECT grant_id FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human'",
    )
    .bind(&local.tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE aggregate_state SET state=jsonb_set(state,'{initiating_grant}',to_jsonb($3::text)) WHERE tenant_id=$1 AND aggregate_id=$2")
        .bind(&local.tenant).bind(&local.thread_id).bind(own).execute(&pool).await.unwrap();
    let (status, body) = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &network(&local),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(rows(&pool, &local).await, (3, 0, 1, 1, 0));
}

#[tokio::test]
async fn foreign_corrupt_thread_is_hidden_before_projection_decode() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "projection-target", 1).await;
    let foreign = call_world(&client, &base, "projection-foreign", 0).await;
    sqlx::query("UPDATE aggregate_state SET state='{\"malformed\":true}'::jsonb WHERE tenant_id=$1 AND aggregate_id=$2")
        .bind(&foreign.tenant).bind(&foreign.thread_id).execute(&pool).await.unwrap();
    let mut body = call_body(&local, 1, 4);
    body["thread_id"] = json!(foreign.thread_id);
    let foreign_answer = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
    body["thread_id"] = json!(format!("thr_{}", uuid::Uuid::now_v7()));
    let missing_answer = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
    assert_eq!(foreign_answer, missing_answer);
    assert_eq!(foreign_answer.0, 404, "{foreign_answer:?}");
    let (status, body) = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &call_body(&local, 1, 4),
    )
    .await;
    assert_eq!(status, 200, "{body}");
}

#[tokio::test]
async fn accepted_thread_aliases_use_the_checked_canonical_identity() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "canonical-call", 1).await;
    let thread: reasonbraid_core::ThreadId = local.thread_id.parse().unwrap();
    let tenant: TenantId = local.tenant.parse().unwrap();
    let compact = format!("thr_{}", thread.as_uuid().simple());
    let uppercase = format!(
        "thr_{}",
        thread.as_uuid().hyphenated().to_string().to_uppercase()
    );
    let mut observed = Vec::new();
    // Canonical and both accepted UUID spellings all name the same real thread.
    // Collect the effects before assertions so a negative retains every witness.
    for wire in [&local.thread_id, &uppercase, &compact, &local.thread_id] {
        assert_eq!(wire.parse::<reasonbraid_core::ThreadId>().unwrap(), thread);
        let mut body = call_body(&local, 1, 4);
        body["tenant_id"] = json!(format!("ten_{}", tenant.as_uuid().simple()));
        body["thread_id"] = json!(wire);
        let outcome = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
        let stored: Option<(String, String, bool)> = sqlx::query_as(
            "SELECT c.tenant_id, c.thread_id, EXISTS(SELECT 1 FROM aggregate_state a \
             WHERE a.tenant_id=c.tenant_id AND a.aggregate_id=c.thread_id \
               AND a.aggregate_type='thread') FROM recruitment_calls c WHERE c.call_id=$1",
        )
        .bind(outcome.1["call_id"].as_str().unwrap_or("missing"))
        .fetch_optional(&pool)
        .await
        .unwrap();
        observed.push((wire.clone(), outcome, stored));
    }
    let mut refused_body = call_body(&local, 1, 4);
    refused_body["thread_id"] = json!(compact);
    let refusal = post(&client, &base, "/v1/calls", &local.human_id, &refused_body).await;
    let targets: Vec<String> =
        sqlx::query_scalar("SELECT target FROM storm_refusals WHERE tenant_id=$1")
            .bind(&local.tenant)
            .fetch_all(&pool)
            .await
            .unwrap();
    let counts = rows(&pool, &local).await;
    eprintln!("canonical open identities: observed={observed:?}, refusal={refusal:?}, targets={targets:?}, rows={counts:?}");
    assert_eq!(refusal.0, 429, "{refusal:?}");
    assert_eq!(counts, (5, 0, 4, 4, 1));
    for (wire, outcome, stored) in observed {
        assert_eq!(outcome.0, 200, "{wire}: {outcome:?}");
        assert_eq!(
            stored,
            Some((local.tenant.clone(), local.thread_id.clone(), true)),
            "{wire}"
        );
        assert_eq!(outcome.1["thread_id"], json!(local.thread_id), "{wire}");
    }
    assert_eq!(targets, vec![local.thread_id]);
}

async fn fault(table: &str, deferred: bool) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "atomic-open", 1).await;
    let refusal = table == "storm_refusals";
    if refusal {
        for _ in 0..4 {
            let result = post(
                &client,
                &base,
                "/v1/calls",
                &local.human_id,
                &call_body(&local, 1, 4),
            )
            .await;
            assert_eq!(result.0, 200, "{result:?}");
        }
    }
    let before = rows(&pool, &local).await;
    // Only fixed test-owned table names reach this fixture's DDL.
    assert!(matches!(
        table,
        "authorization_records" | "recruitment_calls" | "recruitment_offers" | "storm_refusals"
    ));
    let trigger = if deferred {
        "CREATE CONSTRAINT TRIGGER rb_open_fault AFTER INSERT"
    } else {
        "CREATE TRIGGER rb_open_fault BEFORE INSERT"
    };
    let timing = if deferred {
        "DEFERRABLE INITIALLY DEFERRED"
    } else {
        ""
    };
    sqlx::raw_sql(&format!("CREATE FUNCTION rb_open_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'controlled atomic open fault'; END $$; {trigger} ON {table} {timing} FOR EACH ROW EXECUTE FUNCTION rb_open_fault()"))
        .execute(&pool).await.unwrap();
    let outcome = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &call_body(&local, 1, 4),
    )
    .await;
    sqlx::raw_sql(&format!(
        "DROP TRIGGER rb_open_fault ON {table}; DROP FUNCTION rb_open_fault()"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let after = rows(&pool, &local).await;
    eprintln!("open fault table={table} deferred={deferred}: before={before:?}, after={after:?}, outcome={outcome:?}");
    assert_eq!(outcome.0, 500, "{outcome:?}");
    if deferred {
        assert_eq!(outcome.1["code"], "commit_outcome_unconfirmed");
    }
    assert_eq!(
        after, before,
        "this controlled SQL exception rolls back all provisional rows"
    );
    let positive = post(
        &client,
        &base,
        "/v1/calls",
        &local.human_id,
        &call_body(&local, 1, 4),
    )
    .await;
    assert_eq!(positive.0, if refusal { 429 } else { 200 }, "{positive:?}");
    let after = rows(&pool, &local).await;
    assert_eq!(after.0, before.0 + 1);
    if refusal {
        assert_eq!(after, (before.0 + 1, 0, 4, 4, 1));
        let recorded: (String, i64, String, String) = sqlx::query_as(
            "SELECT control,limit_value,target,message FROM storm_refusals WHERE tenant_id=$1",
        )
        .bind(&local.tenant)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            recorded,
            (
                "open_calls_per_initiator".to_owned(),
                4,
                local.thread_id.clone(),
                positive.1["message"].as_str().unwrap().to_owned()
            )
        );
    } else {
        assert_eq!(after, (1, 0, 1, 1, 0));
    }
}

#[tokio::test]
async fn immediate_invitation_record_fault_rolls_back_open() {
    fault("authorization_records", false).await;
}
#[tokio::test]
async fn deferred_invitation_record_fault_reports_uncertainty_and_observed_rollback() {
    fault("authorization_records", true).await;
}
#[tokio::test]
async fn immediate_call_fault_rolls_back_invitation() {
    fault("recruitment_calls", false).await;
}
#[tokio::test]
async fn deferred_call_fault_reports_uncertainty_and_observed_rollback() {
    fault("recruitment_calls", true).await;
}
#[tokio::test]
async fn immediate_offer_fault_rolls_back_invitation_and_call() {
    fault("recruitment_offers", false).await;
}
#[tokio::test]
async fn deferred_offer_fault_reports_uncertainty_and_observed_rollback() {
    fault("recruitment_offers", true).await;
}
#[tokio::test]
async fn immediate_storm_record_fault_rolls_back_refused_invitation() {
    fault("storm_refusals", false).await;
}
#[tokio::test]
async fn deferred_storm_record_fault_reports_uncertainty_and_observed_rollback() {
    fault("storm_refusals", true).await;
}
