//! Ordinary guarded-open controls adapted from the immutable historical producer.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Source {
    Grant,
    Boundary,
}

#[derive(Debug, sqlx::FromRow)]
struct Wait {
    pid: i32,
    began_at: chrono::DateTime<chrono::Utc>,
    query: String,
}

async fn blocked<T>(
    pool: &PgPool,
    blocker: i32,
    request: &tokio::task::JoinHandle<T>,
) -> Result<Option<Wait>, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if request.is_finished() {
            return Ok(None);
        }
        let waiter = sqlx::query_as(
            "SELECT a.pid, a.xact_start AS began_at, a.query \
             FROM pg_stat_activity a WHERE a.datname = current_database() \
               AND a.xact_start IS NOT NULL AND $1 = ANY(pg_blocking_pids(a.pid))",
        )
        .bind(blocker)
        .fetch_optional(pool)
        .await?;
        if waiter.is_some() || tokio::time::Instant::now() >= deadline {
            return Ok(waiter);
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

async fn consume(mut job: tokio::task::JoinHandle<(u16, Value)>) -> Result<(u16, Value), String> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut job).await {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("HTTP task exceeded the consumed deadline".to_owned())
        }
    }
}

async fn invitations(pool: &PgPool, world: &CallWorld) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE decision = 'allowed'), \
                count(*) FILTER (WHERE decision = 'denied') \
         FROM authorization_records WHERE tenant_id = $1 \
           AND action = 'thread_invite' AND target_thread = $2",
    )
    .bind(&world.tenant)
    .bind(&world.thread_id)
    .fetch_one(pool)
    .await
}

async fn effects(pool: &PgPool, tenant: &str) -> Result<(i64, i64), sqlx::Error> {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM recruitment_calls WHERE tenant_id = $1), \
                (SELECT count(*) FROM recruitment_offers o \
                 JOIN recruitment_calls c ON c.call_id = o.call_id WHERE c.tenant_id = $1)",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
}

async fn source_ids(pool: &PgPool, world: &CallWorld) -> (String, String) {
    let grants: Vec<(String, String)> = sqlx::query_as(
        "SELECT grant_id, boundary_id FROM authority_grants \
         WHERE tenant_id = $1 AND subject_kind = 'human' AND subject_id = $2 \
           AND status = 'active' ORDER BY grant_id",
    )
    .bind(&world.tenant)
    .bind(&world.human_id)
    .fetch_all(pool)
    .await
    .expect("resolve the public enrolment's actual authority source");
    assert_eq!(grants.len(), 1, "one actual public human grant: {grants:?}");
    grants.into_iter().next().unwrap()
}

fn revoke_path(source: Source, grant: &str, boundary: &str) -> String {
    match source {
        Source::Grant => format!("/v1/admin/grants/{grant}/revoke"),
        Source::Boundary => format!("/v1/admin/boundaries/{boundary}/revoke"),
    }
}

async fn source_status(
    pool: &PgPool,
    source: Source,
    grant: &str,
    boundary: &str,
) -> Result<String, sqlx::Error> {
    let (sql, id) = match source {
        Source::Grant => (
            "SELECT status FROM authority_grants WHERE grant_id = $1",
            grant,
        ),
        Source::Boundary => (
            "SELECT status FROM enrollment_boundaries WHERE boundary_id = $1",
            boundary,
        ),
    };
    sqlx::query_scalar(sql).bind(id).fetch_one(pool).await
}

async fn open_first(source: Source) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "open-source-coordination", 1).await;
    let (grant, boundary) = source_ids(&pool, &world).await;
    let before = invitations(&pool, &world).await.unwrap();
    let epoch_before: i64 =
        sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id = $1")
            .bind(&world.tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut holder = hold_inserts(&pool, "recruitment_calls", 76_314_101).await;
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let open = spawn_post(
        &client,
        &base,
        "/v1/calls",
        &world.human_id,
        call_body(&world, 1, 2),
    );
    let open_wait = blocked(&pool, holder_pid, &open).await;
    let admitted_while_held = invitations(&pool, &world).await;
    let effects_while_held = effects(&pool, &world.tenant).await;
    let writer = spawn_post(
        &client,
        &base,
        &revoke_path(source, &grant, &boundary),
        &world.human_id,
        json!({ "tenant_id": world.tenant, "reason": "measure open authority ordering" }),
    );
    let writer_wait = match &open_wait {
        Ok(Some(wait)) => blocked(&pool, wait.pid, &writer).await,
        _ => Ok(None),
    };
    let writer_finished_while_held = writer.is_finished();
    let status_while_held = source_status(&pool, source, &grant, &boundary).await;
    let epoch_while_held: Result<i64, _> =
        sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id = $1")
            .bind(&world.tenant)
            .fetch_one(&pool)
            .await;
    // Release and consume every request before any desired-order assertion.
    release_inserts(&pool, "recruitment_calls", holder).await;
    let open_result = consume(open).await;
    let writer_result = consume(writer).await;
    let admitted_while_held = admitted_while_held.expect("read held admissions after cleanup");
    let effects_while_held = effects_while_held.expect("read held effects after cleanup");
    let open_wait = open_wait
        .expect("open blocker query succeeds")
        .expect("actual open INSERT wait");
    let writer_wait = writer_wait.expect("writer blocker query succeeds");
    let status_while_held = status_while_held.unwrap();
    let epoch_while_held = epoch_while_held.unwrap();
    let (open_status, opened) = open_result.expect("open request consumed");
    let (writer_status, revoked) = writer_result.expect("writer request consumed");
    let after = effects(&pool, &world.tenant).await.unwrap();
    let admission_after = invitations(&pool, &world).await.unwrap();
    let selected: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT decision,grant_id,boundary_id FROM authorization_records \
         WHERE tenant_id=$1 AND action='thread_invite' AND target_thread=$2",
    )
    .bind(&world.tenant)
    .bind(&world.thread_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    let final_source = source_status(&pool, source, &grant, &boundary)
        .await
        .unwrap();
    let administrative: Vec<(Value, Value)> = sqlx::query_as(
        "SELECT operation, outcome FROM administrative_effects \
         WHERE tenant_id = $1 AND operation->>'kind' IN ('grant_revoke','boundary_revoke')",
    )
    .bind(&world.tenant)
    .fetch_all(&pool)
    .await
    .unwrap();
    eprintln!("open source coordination {source:?}: holder={holder_pid}, open={open_wait:?}, began_at={}, writer_wait={writer_wait:?}, writer_finished_while_held={writer_finished_while_held}, source_while_held={status_while_held}, epoch={epoch_before}->{epoch_while_held}, admissions={before:?}->{admitted_while_held:?}->{admission_after:?}, effects_held={effects_while_held:?}, effects_after={after:?}, final_source={final_source}, administrative={administrative:?}, open_status={open_status}, opened={opened}, writer_status={writer_status}, revoked={revoked}", open_wait.began_at);
    assert!(open_wait.query.starts_with("INSERT INTO recruitment_calls"));
    assert_eq!(effects_while_held, (0, 0));
    assert_eq!(
        admitted_while_held, before,
        "provisional admission is not visible"
    );
    assert_eq!(admission_after, (before.0 + 1, before.1));
    assert_eq!(
        selected,
        vec![(
            "allowed".to_owned(),
            Some(grant.clone()),
            Some(boundary.clone())
        )]
    );
    assert_eq!(open_status, 200, "{opened}");
    assert_eq!(writer_status, 200, "{revoked}");
    assert_eq!(after, (1, 1), "one call and local subscriber offer");
    assert_eq!(final_source, "revoked");
    assert_eq!(administrative.len(), 1);
    assert_eq!(administrative[0].1["kind"], "applied");
    assert!(!writer_finished_while_held,
        "{source:?} writer must wait for the previously admitted open's transaction; observed source={status_while_held}, epoch={epoch_before}->{epoch_while_held}, admissions={before:?}->{admitted_while_held:?}, effects={after:?}");
    assert_eq!(status_while_held, "active");
    assert_eq!(epoch_while_held, epoch_before);
    let writer_wait = writer_wait.expect("writer's actual guard wait before release");
    assert!(writer_wait.query.contains("tenant_authority_guards"));
}

async fn writer_first(source: Source) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "open-writer-first", 1).await;
    let (grant, boundary) = source_ids(&pool, &world).await;
    let before = invitations(&pool, &world).await.unwrap();
    let (status, revoked) = post(
        &client,
        &base,
        &revoke_path(source, &grant, &boundary),
        &world.human_id,
        &json!({ "tenant_id": world.tenant, "reason": "writer first open coordination" }),
    )
    .await;
    assert_eq!(status, 200, "{revoked}");
    let (status, refused) = post(
        &client,
        &base,
        "/v1/calls",
        &world.human_id,
        &call_body(&world, 1, 2),
    )
    .await;
    let after = invitations(&pool, &world).await.unwrap();
    assert_eq!(status, 403, "{source:?}: {refused}");
    assert_eq!(refused["code"], "unauthorized");
    assert_eq!(effects(&pool, &world.tenant).await.unwrap(), (0, 0));
    assert_eq!(after, (before.0, before.1 + 1));
}

#[tokio::test]
async fn open_admission_grant_writer_waits_for_the_admitted_call() {
    open_first(Source::Grant).await;
}

#[tokio::test]
async fn open_admission_boundary_writer_waits_for_the_admitted_call() {
    open_first(Source::Boundary).await;
}

#[tokio::test]
async fn open_admission_grant_writer_first_refuses_without_effects() {
    writer_first(Source::Grant).await;
}

#[tokio::test]
async fn open_admission_boundary_writer_first_refuses_without_effects() {
    writer_first(Source::Boundary).await;
}

#[tokio::test]
async fn open_admission_live_authority_commits_the_call_and_offer() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "open-live-coordination", 1).await;
    let before = invitations(&pool, &world).await.unwrap();
    let (status, opened) = post(
        &client,
        &base,
        "/v1/calls",
        &world.human_id,
        &call_body(&world, 1, 2),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    assert_eq!(opened["offered_to"], 1);
    assert_eq!(effects(&pool, &world.tenant).await.unwrap(), (1, 1));
    assert_eq!(
        invitations(&pool, &world).await.unwrap(),
        (before.0 + 1, before.1)
    );
}
