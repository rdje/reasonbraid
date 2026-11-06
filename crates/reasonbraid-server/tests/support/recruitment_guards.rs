//! Public recruitment ordering, scope and rollback regression controls.
use super::*;

// Exercise the canonical primitive without a production pause hook.
#[allow(dead_code)]
#[path = "../../src/authority/transaction.rs"]
pub(super) mod tenant_transaction;

// The response INSERT is after the bilateral consent read and card mint. A
// test-owned table lock exposes that boundary without a production pause hook.
#[derive(Clone, Copy, Debug)]
enum RecruitmentRevokeOrder {
    JoinFirst(lock_wait::ExpireDirection),
    WriterFirst(lock_wait::ExpireDirection),
    Live,
}

async fn recruitment_revocation_case(order: RecruitmentRevokeOrder) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "revoke-call", 0).await;
    let remote = call_world(&client, &base, "revoke-respondent", 1).await;
    let role = &remote.roles[0];
    let mut outward = visibility_profile();
    outward["visibility"]["capabilities"] = json!("network");
    let (status, body) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role}"),
        role,
        &outward,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = post(
        &client,
        &base,
        &format!("/v1/profiles/{role}/attest"),
        &remote.human_id,
        &json!({ "taxonomy_id": "code_review", "evidence_ref": "evt_revoke-respondent/network" }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let directions = [
        (&local.human_id, &local.tenant, &remote.tenant),
        (&remote.human_id, &remote.tenant, &local.tenant),
    ];
    for (admin, tenant, remote) in directions {
        let (status, body) = post(
            &client,
            &base,
            "/v1/federation-agreements",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote,
                     "directory_visibility": true, "recruitment": true }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    for (admin, tenant, remote) in directions {
        let (status, body) = post(
            &client,
            &base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    let mut body = call_body(&local, 1, 4);
    body["expression"]["scope"] = json!("network");
    let (status, opened) = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
    assert_eq!(status, 200, "{opened}");
    assert_eq!(opened["offered_to"], 1, "{opened}");
    let call = opened["call_id"].as_str().unwrap();
    let direction = match order {
        RecruitmentRevokeOrder::JoinFirst(d) | RecruitmentRevokeOrder::WriterFirst(d) => Some(d),
        RecruitmentRevokeOrder::Live => None,
    };
    let revoke = direction.map(|d| {
        let (admin, tenant, remote) = match d {
            lock_wait::ExpireDirection::Local => directions[0],
            lock_wait::ExpireDirection::Remote => directions[1],
        };
        (
            admin,
            json!({ "tenant_id": tenant, "remote_tenant_id": remote }),
        )
    });
    if matches!(order, RecruitmentRevokeOrder::WriterFirst(_)) {
        let (admin, body) = revoke.as_ref().unwrap();
        let (status, body) = post(
            &client,
            &base,
            "/v1/federation-agreements/revoke",
            admin,
            body,
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["revoked"], 1, "{body}");
        let (status, body) = post(
            &client,
            &base,
            &format!("/v1/calls/{call}/respond"),
            role,
            &json!({ "kind": "join" }),
        )
        .await;
        let rows: i64 =
            sqlx::query_scalar("SELECT count(*) FROM recruitment_responses WHERE call_id = $1")
                .bind(call)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(status, 403, "writer-first {order:?}: rows={rows}, {body}");
        assert_eq!(body["code"], "unauthorized", "{body}");
        assert_eq!(rows, 0);
        return;
    }

    let mut holder = reasonbraid_server::db::begin(&pool).await.unwrap();
    sqlx::query("LOCK TABLE recruitment_responses IN SHARE MODE")
        .execute(&mut *holder)
        .await
        .unwrap();
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let request = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        role,
        json!({ "kind": "join" }),
    );
    let observed = close_guard_wait(&pool, blocker, &request).await;
    let writer = revoke.as_ref().map(|(admin, body)| {
        spawn_post(
            &client,
            &base,
            "/v1/federation-agreements/revoke",
            admin,
            body.clone(),
        )
    });
    let writer_wait = if let Some(writer) = writer.as_ref() {
        Some(
            close_guard_wait(
                &pool,
                observed.as_ref().map(|r| r.0).unwrap_or(blocker),
                writer,
            )
            .await,
        )
    } else {
        None
    };
    let status_before: Result<Vec<(String, String)>, sqlx::Error> = sqlx::query_as(
        "SELECT tenant_id, status FROM federation_agreements \
         WHERE (tenant_id = $1 AND remote_tenant_id = $2) \
            OR (tenant_id = $2 AND remote_tenant_id = $1) ORDER BY tenant_id",
    )
    .bind(&local.tenant)
    .bind(&remote.tenant)
    .fetch_all(&pool)
    .await;
    let fixture_result = holder.commit().await;
    let request_result = consume_http(request).await;
    let writer_result = if let Some(writer) = writer {
        Some(consume_http(writer).await)
    } else {
        None
    };
    fixture_result.expect("fixture commits before assertions");
    let observed = observed.expect("actual request INSERT wait");
    assert!(
        observed.1.starts_with("INSERT INTO recruitment_responses"),
        "{observed:?}"
    );
    let (status, body) = request_result.expect("join consumed after release");
    let writer_result = writer_result.map(|result| result.expect("writer consumed after release"));
    let status_before = status_before.expect("directions read while response held");
    let rows: Vec<(String, Value)> = sqlx::query_as(
        "SELECT response_kind, payload FROM recruitment_responses WHERE call_id = $1",
    )
    .bind(call)
    .fetch_all(&pool)
    .await
    .unwrap();
    let local_roles: i64 =
        sqlx::query_scalar("SELECT count(*) FROM agent_roles WHERE tenant_id = $1")
            .bind(&local.tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status, 200, "{order:?}: {body}");
    assert_eq!(body["response"], "join_request");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, "join_request");
    assert_eq!(rows[0].1["card"]["origin_role_id"], *role);
    assert_eq!(rows[0].1["origin_tenant_id"], remote.tenant);
    assert_eq!(local_roles, 0, "request creates no local authority");
    if let Some((status, body)) = writer_result {
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["revoked"], 1, "{body}");
        let waited = writer_wait
            .expect("writer observation exists")
            .expect("actual writer guard wait");
        assert!(
            waited.1.contains("tenant_authority_guards"),
            "{order:?}: {waited:?}"
        );
        assert!(status_before.iter().all(|(_, status)| status == "accepted"));
    }
}

#[tokio::test]
async fn recruitment_revocation_call_writer_waits_for_post_read_join() {
    recruitment_revocation_case(RecruitmentRevokeOrder::JoinFirst(
        lock_wait::ExpireDirection::Local,
    ))
    .await;
}

#[tokio::test]
async fn recruitment_revocation_respondent_writer_waits_for_post_read_join() {
    recruitment_revocation_case(RecruitmentRevokeOrder::JoinFirst(
        lock_wait::ExpireDirection::Remote,
    ))
    .await;
}

#[tokio::test]
async fn recruitment_revocation_call_writer_first_refuses_join() {
    recruitment_revocation_case(RecruitmentRevokeOrder::WriterFirst(
        lock_wait::ExpireDirection::Local,
    ))
    .await;
}

#[tokio::test]
async fn recruitment_revocation_respondent_writer_first_refuses_join() {
    recruitment_revocation_case(RecruitmentRevokeOrder::WriterFirst(
        lock_wait::ExpireDirection::Remote,
    ))
    .await;
}

#[tokio::test]
async fn recruitment_revocation_live_join_survives_post_read_wait() {
    recruitment_revocation_case(RecruitmentRevokeOrder::Live).await;
}

async fn consume_http(
    mut job: tokio::task::JoinHandle<(u16, Value)>,
) -> Result<(u16, Value), String> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut job).await {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("HTTP job exceeded its completion bound after fixture release".to_owned())
        }
    }
}

/// A bounded observer returns its error so all owned jobs are consumed before
/// an assertion can unwind the test. The blocker is an actual fixture backend.
async fn close_guard_wait<T>(
    pool: &PgPool,
    blocker: i32,
    request: &tokio::task::JoinHandle<T>,
) -> Result<(i32, String), String> {
    guard_wait_excluding(pool, &[blocker], request, &[]).await
}

async fn guard_wait_excluding<T>(
    pool: &PgPool,
    blockers: &[i32],
    request: &tokio::task::JoinHandle<T>,
    exclude: &[i32],
) -> Result<(i32, String), String> {
    let observed = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if request.is_finished() {
                return Err("request finished before the owned wait was observed".to_string());
            }
            let row: Option<(i32, String)> = sqlx::query_as(
                "SELECT pid, query FROM pg_stat_activity \
                 WHERE datname = current_database() \
                   AND pg_blocking_pids(pid) && $1 AND NOT pid = ANY($2)",
            )
            .bind(blockers)
            .bind(exclude)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?;
            if let Some(row) = row {
                return Ok(row);
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await;
    match observed {
        Ok(result) => result,
        Err(_) => {
            let waits: Vec<(i32, String, Vec<i32>)> = sqlx::query_as(
                "SELECT pid, query, pg_blocking_pids(pid) FROM pg_stat_activity \
                 WHERE datname = current_database() AND cardinality(pg_blocking_pids(pid)) > 0 \
                   AND query LIKE '%tenant_authority_guards%' LIMIT 12",
            )
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
            Err(format!("no owned wait for {blockers:?}, excluding {exclude:?}; actual guard waits {waits:?}"))
        }
    }
}

/// Hold the canonical tenant guard and prove the public close has not acquired
/// the call row. Success and minimum refusal both preserve admission records.
async fn close_guard_order_case(panel_success: bool) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "close-guard-order", 2).await;
    let (status, opened) = post(
        &client,
        &base,
        "/v1/calls",
        &world.human_id,
        &call_body(&world, 1, 3),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    let call = opened["call_id"].as_str().unwrap().to_string();
    if panel_success {
        let (status, joined) = post(
            &client,
            &base,
            &format!("/v1/calls/{call}/respond"),
            &world.roles[0],
            &json!({ "kind": "join" }),
        )
        .await;
        assert_eq!(status, 200, "{joined}");
    }
    let admissions_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id = $1")
            .bind(&world.tenant)
            .fetch_one(&pool)
            .await
            .unwrap();

    let tenant = world.tenant.parse::<reasonbraid_core::TenantId>().unwrap();
    let held_pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, release_rx) = tokio::sync::oneshot::channel();
    let mut holder = tokio::spawn(async move {
        tenant_transaction::transact(
            &held_pool,
            &[(tenant, tenant_transaction::GuardMode::Exclusive)],
            move |tx| {
                Box::pin(async move {
                    let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                        .fetch_one(tx.connection(tenant, tenant_transaction::GuardMode::Exclusive)?)
                        .await?;
                    let _ = entered_tx.send(backend);
                    let _ = release_rx.await;
                    Ok::<_, tenant_transaction::GuardError>(())
                })
            },
        )
        .await
    });
    let blocker = tokio::time::timeout(std::time::Duration::from_secs(5), entered)
        .await
        .expect("canonical fixture guard acquired")
        .expect("holder reports its actual backend");
    let mut close = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &world.human_id,
        json!({}),
    );
    let close_wait = close_guard_wait(&pool, blocker, &close).await;
    // NOWAIT proves row ownership without another timing inference or a
    // lingering probe transaction. Unexpected SQL errors remain distinct.
    let probe: Result<Option<String>, sqlx::Error> = sqlx::query_scalar(
        "SELECT call_id FROM recruitment_calls WHERE call_id = $1 FOR SHARE NOWAIT",
    )
    .bind(&call)
    .fetch_optional(&pool)
    .await;
    let probe_description = match &probe {
        Ok(row) => format!("available:{row:?}"),
        Err(error) => format!(
            "refused:{}:{error}",
            error
                .as_database_error()
                .and_then(|e| e.code())
                .unwrap_or_default()
        ),
    };
    let mut response = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &world.roles[1],
        json!({ "kind": "join" }),
    );
    // The response waits on the fixture or the queued close's tuple lock.
    // Observe actual PostgreSQL blockers, without assuming a direct edge.
    let response_wait = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if response.is_finished() {
                return Err("response finished before its wait was observed".to_string());
            }
            let row: Option<(i32, String, Vec<i32>)> = sqlx::query_as(
                "SELECT pid, query, pg_blocking_pids(pid) FROM pg_stat_activity \
                 WHERE datname = current_database() AND cardinality(pg_blocking_pids(pid)) > 0 \
                   AND pg_blocking_pids(pid) && $1 AND pid <> $2",
            )
            .bind(vec![
                blocker,
                close_wait.as_ref().map(|r| r.0).unwrap_or(-1),
            ])
            .bind(close_wait.as_ref().map(|r| r.0).unwrap_or(-1))
            .fetch_optional(&pool)
            .await
            .map_err(|e| e.to_string())?;
            if let Some(row) = row {
                return Ok(row);
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await;

    let _ = release.send(());
    let holder_result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut holder).await;
    if holder_result.is_err() {
        holder.abort();
        let _ = holder.await;
    }
    let close_result = tokio::time::timeout(std::time::Duration::from_secs(10), &mut close).await;
    if close_result.is_err() {
        close.abort();
        let _ = close.await;
    }
    let response_result =
        tokio::time::timeout(std::time::Duration::from_secs(10), &mut response).await;
    if response_result.is_err() {
        response.abort();
        let _ = response.await;
    }
    let holder_result = holder_result
        .expect("holder finishes")
        .expect("holder joins");
    holder_result.expect("canonical fixture commits");
    let close = close_result.expect("close finishes").expect("close joins");
    let response = response_result
        .expect("response finishes")
        .expect("response joins");
    let close_wait = close_wait.expect("actual close guard wait observed");
    let response_wait = response_wait
        .expect("response observation finishes")
        .expect("actual response row or guard wait observed");
    assert!(
        close_wait.1.contains("tenant_authority_guards"),
        "{close_wait:?}"
    );
    let effects: (String, i64, i64, i64) = sqlx::query_as(
        "SELECT status, \
          (SELECT count(*) FROM recruitment_panels WHERE call_id = $1), \
          (SELECT count(*) FROM recruitment_responses WHERE call_id = $1), \
          (SELECT count(*) FROM authorization_records WHERE tenant_id = $2) \
         FROM recruitment_calls WHERE call_id = $1",
    )
    .bind(&call)
    .bind(&world.tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    eprintln!(
        "CLOSE_GUARD_ORDER panel_success={panel_success} fixture_backend={blocker} \
         close_wait={close_wait:?} probe={probe_description} response_wait={response_wait:?} \
         close={close:?} response={response:?} effects={effects:?} admissions_before={admissions_before}"
    );
    if panel_success {
        assert_eq!(close.0, 200, "{close:?}");
        assert_eq!(close.1["panel"], json!([world.roles[0]]));
        assert_eq!(response.0, 409, "{response:?}");
        assert_eq!(effects, ("closed".to_string(), 1, 1, admissions_before + 2));
    } else {
        assert_eq!(close.0, 409, "{close:?}");
        assert_eq!(response.0, 200, "{response:?}");
        assert_eq!(effects, ("open".to_string(), 0, 1, admissions_before + 2));
    }
    assert!(
        matches!(probe, Ok(Some(_))),
        "close must acquire authority before the call row; actual NOWAIT probe {probe_description}"
    );
}

#[tokio::test]
async fn a_successful_close_takes_the_tenant_guard_before_the_call_row() {
    close_guard_order_case(true).await;
}

#[tokio::test]
async fn a_minimum_refusal_takes_the_tenant_guard_before_the_call_row() {
    close_guard_order_case(false).await;
}

struct HeldGuard {
    backend: i32,
    release: tokio::sync::oneshot::Sender<()>,
    job: tokio::task::JoinHandle<Result<(), tenant_transaction::GuardError>>,
}

async fn hold_tenant(pool: &PgPool, tenant: &str) -> HeldGuard {
    let tenant = tenant.parse::<reasonbraid_core::TenantId>().unwrap();
    let pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, released) = tokio::sync::oneshot::channel();
    let mut job = tokio::spawn(async move {
        tenant_transaction::transact(
            &pool,
            &[(tenant, tenant_transaction::GuardMode::Exclusive)],
            move |tx| {
                Box::pin(async move {
                    let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
                        .fetch_one(tx.connection(tenant, tenant_transaction::GuardMode::Exclusive)?)
                        .await?;
                    let _ = entered_tx.send(backend);
                    let _ = released.await;
                    Ok(())
                })
            },
        )
        .await
    });
    let entered = tokio::time::timeout(std::time::Duration::from_secs(5), entered).await;
    if !matches!(entered, Ok(Ok(_))) {
        let _ = release.send(());
        job.abort();
        let _ = (&mut job).await;
        panic!("fixture guard failed to report its backend: {entered:?}");
    }
    HeldGuard {
        backend: entered.unwrap().unwrap(),
        release,
        job,
    }
}

async fn release_tenant(held: HeldGuard) {
    let _ = held.release.send(());
    held.job.await.unwrap().unwrap();
}

async fn open_for(client: &reqwest::Client, base: &str, world: &CallWorld, min: i32) -> String {
    let (status, opened) = post(
        client,
        base,
        "/v1/calls",
        &world.human_id,
        &call_body(world, min, 32),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    opened["call_id"].as_str().unwrap().to_string()
}

async fn admission_count(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id = $1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn call_effects(pool: &PgPool, call: &str) -> (String, i64, i64) {
    sqlx::query_as(
        "SELECT status, (SELECT count(*) FROM recruitment_panels WHERE call_id = $1), \
         (SELECT count(*) FROM recruitment_responses WHERE call_id = $1) \
         FROM recruitment_calls WHERE call_id = $1",
    )
    .bind(call)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn retirement_path(role: &str) -> String {
    format!("/v1/admin/roles/{role}/retire")
}

fn retirement_body(tenant: &str) -> Value {
    json!({ "tenant_id": tenant, "reason": "guarded recruitment regression control" })
}

/// The retirement writer queues before a decline while the HTTP middleware
/// still sees an active role. The guarded core must see the committed act.
#[tokio::test]
async fn a_decline_rechecks_retirement_after_its_guard_wait_and_mcp_uses_the_same_refusal() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "retired-reply", 1).await;
    let role = &world.roles[0];
    let call = open_for(&client, &base, &world, 1).await;
    let held = hold_tenant(&pool, &world.tenant).await;
    let writer = spawn_post(
        &client,
        &base,
        &retirement_path(role),
        &world.human_id,
        retirement_body(&world.tenant),
    );
    let writer_wait = close_guard_wait(&pool, held.backend, &writer).await;
    let reply = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        role,
        json!({"kind":"decline"}),
    );
    let reply_wait = close_guard_wait(
        &pool,
        writer_wait.as_ref().map(|r| r.0).unwrap_or(held.backend),
        &reply,
    )
    .await;
    release_tenant(held).await;
    let writer = writer.await.unwrap();
    let reply = reply.await.unwrap();
    assert!(writer_wait.unwrap().1.contains("tenant_authority_guards"));
    assert!(reply_wait.unwrap().1.contains("tenant_authority_guards"));
    assert_eq!(writer.0, 200, "{writer:?}");
    assert_eq!(reply.0, 403, "{reply:?}");
    assert_eq!(reply.1["code"], "unauthorized");
    assert_eq!(
        reply.1["message"],
        format!("role `{role}` is retired; a retired role acts on nothing")
    );
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 0));

    // The qualified MCP gate counts admitted attempts separately from effects.
    let configured = sqlx::query("UPDATE usage_quotas SET ceiling=10, window_seconds=3600 WHERE tenant_id=$1 AND scope_kind='principal' AND scope_id=$2")
        .bind(&world.tenant).bind(role).execute(&pool).await.unwrap();
    assert_eq!(
        configured.rows_affected(),
        1,
        "enrollment seeded the principal quota"
    );
    let subject = reasonbraid_core::GrantSubject::Role(role.parse().unwrap());
    let refused = reasonbraid_server::mcp_write_internal::join_call(
        &pool,
        &world.tenant,
        &subject,
        &call,
        json!({"kind":"decline"}),
    )
    .await
    .expect_err("retired MCP role is refused by the same core");
    assert_eq!(refused.family, "handler:unauthorized");
    assert_eq!(refused.message, reply.1["message"].as_str().unwrap());
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 0));
    let uses: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM quota_events q JOIN usage_quotas u ON u.quota_id=q.quota_id \
         WHERE u.tenant_id=$1 AND u.scope_kind='principal' AND u.scope_id=$2 AND q.kind='use'",
    )
    .bind(&world.tenant)
    .bind(role)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        uses, 1,
        "the qualified gate retains its admitted-attempt use"
    );
}

/// A response owns Shared A until its held INSERT commits. A queued Exclusive
/// writer then retires the role before the queued close evaluates its panel.
#[tokio::test]
async fn a_response_then_a_queued_writer_then_close_finishes_without_lock_inversion() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "reply-writer-close", 1).await;
    let call = open_for(&client, &base, &world, 1).await;
    let mut held = reasonbraid_server::db::begin(&pool).await.unwrap();
    sqlx::query("LOCK TABLE recruitment_responses IN SHARE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let reply = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &world.roles[0],
        json!({"kind":"join"}),
    );
    let reply_wait = close_guard_wait(&pool, backend, &reply).await;
    let writer = spawn_post(
        &client,
        &base,
        &retirement_path(&world.roles[0]),
        &world.human_id,
        retirement_body(&world.tenant),
    );
    let writer_wait = close_guard_wait(
        &pool,
        reply_wait.as_ref().map(|r| r.0).unwrap_or(backend),
        &writer,
    )
    .await;
    let close = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &world.human_id,
        json!({}),
    );
    let close_wait = close_guard_wait(
        &pool,
        writer_wait.as_ref().map(|r| r.0).unwrap_or(backend),
        &close,
    )
    .await;
    held.commit().await.unwrap();
    let reply = reply.await.unwrap();
    let writer = writer.await.unwrap();
    let close = close.await.unwrap();
    assert!(reply_wait
        .unwrap()
        .1
        .starts_with("INSERT INTO recruitment_responses"));
    assert!(writer_wait.unwrap().1.contains("tenant_authority_guards"));
    assert!(close_wait.unwrap().1.contains("tenant_authority_guards"));
    assert_eq!(reply.0, 200, "{reply:?}");
    assert_eq!(writer.0, 200, "{writer:?}");
    assert_eq!(close.0, 409, "{close:?}");
    assert!(close.1["message"]
        .as_str()
        .unwrap()
        .contains("0 remain eligible of 1"));
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 1));
}

async fn recruit_pair(client: &reqwest::Client, base: &str, a: &CallWorld, b: &CallWorld) {
    for step in [
        "/v1/federation-agreements",
        "/v1/federation-agreements/accept",
    ] {
        for (own, remote) in [(a, b), (b, a)] {
            let mut body = json!({"tenant_id":own.tenant,"remote_tenant_id":remote.tenant});
            if step == "/v1/federation-agreements" {
                body["directory_visibility"] = json!(true);
                body["recruitment"] = json!(true);
            }
            let (status, answer) = post(client, base, step, &own.human_id, &body).await;
            assert_eq!(status, 200, "{answer}");
        }
    }
}

async fn import_origin(
    client: &reqwest::Client,
    base: &str,
    local: &CallWorld,
    origin: &str,
) -> String {
    let (status, exported) =
        get(client, base, &format!("/v1/profiles/{origin}/card"), origin).await;
    assert_eq!(status, 200, "{exported}");
    let (status, imported) = post(client, base, "/v1/profiles/cards/import", &local.human_id,
        &json!({"tenant_id":local.tenant,"card":exported["card"],"digest":exported["digest"],"execution":"origin"})).await;
    assert_eq!(status, 200, "{imported}");
    let role = imported["role_id"].as_str().unwrap().to_string();
    let (status, attested) = post(
        client,
        base,
        &format!("/v1/profiles/{role}/attest"),
        &local.human_id,
        &json!({"taxonomy_id":"code_review","evidence_ref":"evt_guarded-import/attestation"}),
    )
    .await;
    assert_eq!(status, 200, "{attested}");
    role
}

#[tokio::test]
async fn a_foreign_join_holds_its_third_origin_tenant_until_the_card_request_commits() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let a = call_world(&client, &base, "third-call", 0).await;
    let b = call_world(&client, &base, "third-importer", 0).await;
    let c = call_world(&client, &base, "third-origin", 1).await;
    recruit_pair(&client, &base, &a, &b).await;
    recruit_pair(&client, &base, &b, &c).await;
    let role = import_origin(&client, &base, &b, &c.roles[0]).await;
    let mut profile = visibility_profile();
    profile["visibility"]["capabilities"] = json!("network");
    let (status, answer) = put(
        &client,
        &base,
        &format!("/v1/profiles/{role}"),
        &role,
        &profile,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let (status, answer) = post(
        &client,
        &base,
        &format!("/v1/profiles/{role}/attest"),
        &b.human_id,
        &json!({"taxonomy_id":"code_review","evidence_ref":"evt_third/network"}),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    let mut body = call_body(&a, 1, 4);
    body["expression"]["scope"] = json!("network");
    let (status, opened) = post(&client, &base, "/v1/calls", &a.human_id, &body).await;
    assert_eq!(status, 200, "{opened}");
    assert_eq!(opened["offered_to"], 1, "{opened}");
    let call = opened["call_id"].as_str().unwrap();
    let mut held = reasonbraid_server::db::begin(&pool).await.unwrap();
    sqlx::query("LOCK TABLE recruitment_responses IN SHARE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let reply = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &role,
        json!({"kind":"join"}),
    );
    let reply_wait = close_guard_wait(&pool, backend, &reply).await;
    let writer = spawn_post(
        &client,
        &base,
        &retirement_path(&c.roles[0]),
        &c.human_id,
        retirement_body(&c.tenant),
    );
    let writer_wait = close_guard_wait(
        &pool,
        reply_wait.as_ref().map(|r| r.0).unwrap_or(backend),
        &writer,
    )
    .await;
    held.commit().await.unwrap();
    let reply = reply.await.unwrap();
    let writer = writer.await.unwrap();
    assert!(reply_wait
        .unwrap()
        .1
        .starts_with("INSERT INTO recruitment_responses"));
    assert!(writer_wait.unwrap().1.contains("tenant_authority_guards"));
    assert_eq!(reply.0, 200, "{reply:?}");
    assert_eq!(reply.1["response"], "join_request");
    assert_eq!(writer.0, 200, "{writer:?}");
    let payload: Value =
        sqlx::query_scalar("SELECT payload FROM recruitment_responses WHERE call_id=$1")
            .bind(call)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(payload["card"]["origin_role_id"], role);
    assert_eq!(payload["origin_tenant_id"], b.tenant);
    // Writer-first: the retired origin node cannot supply a participating role.
    let (status, refused) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &role,
        &json!({"kind":"join"}),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    assert_eq!(call_effects(&pool, call).await, ("open".into(), 0, 1));
}

#[tokio::test]
async fn close_supports_eight_unique_scopes_and_refuses_nine_without_truncation() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "scope-call", 0).await;
    let mut roles = Vec::new();
    let mut last_origin = None;
    for n in 0..8 {
        let origin = call_world(
            &client,
            &base,
            &format!("scope-origin-{n}"),
            if n == 0 { 2 } else { 1 },
        )
        .await;
        recruit_pair(&client, &base, &local, &origin).await;
        for origin_role in &origin.roles {
            let mut profile = visibility_profile();
            profile["display_label"] = json!(format!("scope origin {origin_role}"));
            let (status, answer) = put(
                &client,
                &base,
                &format!("/v1/profiles/{origin_role}"),
                origin_role,
                &profile,
            )
            .await;
            assert_eq!(status, 200, "unique origin label: {answer}");
            let (status, answer) = post(
                &client,
                &base,
                &format!("/v1/profiles/{origin_role}/attest"),
                &origin.human_id,
                &json!({"taxonomy_id":"code_review","evidence_ref":"evt_scope-label/attestation"}),
            )
            .await;
            assert_eq!(status, 200, "{answer}");
            roles.push(import_origin(&client, &base, &local, origin_role).await);
        }
        if n == 6 {
            let call = open_for(&client, &base, &local, 8).await;
            for role in &roles {
                let (status, answer) = post(
                    &client,
                    &base,
                    &format!("/v1/calls/{call}/respond"),
                    role,
                    &json!({"kind":"join"}),
                )
                .await;
                assert_eq!(status, 200, "{answer}");
            }
            let before = admission_count(&pool, &local.tenant).await;
            let (status, closed) = post(
                &client,
                &base,
                &format!("/v1/calls/{call}/close"),
                &local.human_id,
                &json!({}),
            )
            .await;
            assert_eq!(status, 200, "{closed}");
            assert_eq!(closed["panel"].as_array().unwrap().len(), 8);
            assert_eq!(admission_count(&pool, &local.tenant).await, before + 2);
            assert_eq!(call_effects(&pool, &call).await, ("closed".into(), 1, 8));
        }
        last_origin = Some(origin);
    }
    let call = open_for(&client, &base, &local, 9).await;
    for role in &roles {
        let (status, answer) = post(
            &client,
            &base,
            &format!("/v1/calls/{call}/respond"),
            role,
            &json!({"kind":"join"}),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
    }
    let before = admission_count(&pool, &local.tenant).await;
    let (status, refused) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &local.human_id,
        &json!({}),
    )
    .await;
    assert_eq!(status, 400, "{refused}");
    assert_eq!(refused["code"], "invalid_command");
    assert_eq!(
        refused["message"],
        "the call requires 9 tenant scopes; one close supports at most 8"
    );
    assert_eq!(admission_count(&pool, &local.tenant).await, before + 2);
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 9));
    let (status, refused) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        STRANGER,
        &json!({}),
    )
    .await;
    assert_eq!(status, 404, "{refused}");
    assert_eq!(refused["code"], "not_found");
    assert_eq!(refused["message"], format!("no call `{call}`"));
    assert!(!refused["message"].as_str().unwrap().contains("scopes"));
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 9));
    super::recruitment_close_role_retirement_coordination::scope_refusal_retains_principal_guard(
        &pool,
        &client,
        &base,
        &local,
        &last_origin.unwrap(),
        &roles,
    )
    .await;
}

#[tokio::test]
async fn close_does_not_confuse_a_large_local_panel_with_the_tenant_scope_bound() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "large-local", 10).await;
    let call = open_for(&client, &base, &world, 10).await;
    for role in &world.roles {
        let (status, reply) = post(
            &client,
            &base,
            &format!("/v1/calls/{call}/respond"),
            role,
            &json!({"kind":"join"}),
        )
        .await;
        assert_eq!(status, 200, "{reply}");
    }
    let (status, closed) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &world.human_id,
        &json!({}),
    )
    .await;
    assert_eq!(status, 200, "{closed}");
    assert_eq!(closed["panel"].as_array().unwrap().len(), 10);
    assert_eq!(call_effects(&pool, &call).await, ("closed".into(), 1, 10));
}

#[tokio::test]
async fn close_excludes_a_legacy_foreign_join_without_granting_a_local_seat() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "legacy-local", 1).await;
    let foreign = call_world(&client, &base, "legacy-foreign", 1).await;
    let call = open_for(&client, &base, &local, 1).await;
    // Current public foreign responses create join_request, never this row.
    sqlx::query("INSERT INTO recruitment_responses (response_id,call_id,respondent,response_kind,payload) VALUES ('rsp_' || gen_random_uuid()::text,$1,$2,'join','{}')")
        .bind(&call).bind(&foreign.roles[0]).execute(&pool).await.unwrap();
    let (status, refused) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &local.human_id,
        &json!({}),
    )
    .await;
    assert_eq!(status, 409, "{refused}");
    assert!(refused["message"]
        .as_str()
        .unwrap()
        .contains("0 remain eligible of 1"));
    let (status, reply) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &local.roles[0],
        &json!({"kind":"join"}),
    )
    .await;
    assert_eq!(status, 200, "{reply}");
    let (status, closed) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &local.human_id,
        &json!({}),
    )
    .await;
    assert_eq!(status, 200, "{closed}");
    assert_eq!(closed["panel"], json!(local.roles));
}

/// Fault the second admission and then the panel INSERT. Both must roll back
/// the first provisional admission and leave the call open, without a panel.
#[tokio::test]
async fn close_rolls_back_admissions_on_owner_audit_and_panel_storage_errors() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "close-storage-error", 1).await;
    let call = open_for(&client, &base, &world, 1).await;
    let (status, reply) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &world.roles[0],
        &json!({"kind":"join"}),
    )
    .await;
    assert_eq!(status, 200, "{reply}");
    for (table, condition) in [
        ("authorization_records", "NEW.action = 'tenant_admin'"),
        ("recruitment_panels", "true"),
    ] {
        let before = admission_count(&pool, &world.tenant).await;
        sqlx::query(&format!("CREATE FUNCTION recruitment_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF {condition} THEN RAISE EXCEPTION 'owned recruitment storage fault'; END IF; RETURN NEW; END $$"))
            .execute(&pool).await.unwrap();
        sqlx::query(&format!("CREATE TRIGGER recruitment_fault BEFORE INSERT ON {table} FOR EACH ROW EXECUTE FUNCTION recruitment_fault()"))
            .execute(&pool).await.unwrap();
        let result = post(
            &client,
            &base,
            &format!("/v1/calls/{call}/close"),
            &world.human_id,
            &json!({}),
        )
        .await;
        sqlx::query(&format!("DROP TRIGGER recruitment_fault ON {table}"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DROP FUNCTION recruitment_fault()")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(result.0, 500, "{table}: {result:?}");
        assert_eq!(admission_count(&pool, &world.tenant).await, before);
        assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 1));
    }
    let (status, closed) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &world.human_id,
        &json!({}),
    )
    .await;
    assert_eq!(status, 200, "fault removed: {closed}");
}

#[tokio::test]
async fn a_new_origin_join_requires_an_explicit_close_retry_with_complete_guards() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "binding-call", 0).await;
    let origin = call_world(&client, &base, "binding-origin", 1).await;
    recruit_pair(&client, &base, &local, &origin).await;
    let role = import_origin(&client, &base, &local, &origin.roles[0]).await;
    let call = open_for(&client, &base, &local, 1).await;
    let before = admission_count(&pool, &local.tenant).await;
    let held = hold_tenant(&pool, &local.tenant).await;
    let reply = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &role,
        json!({"kind":"join"}),
    );
    let reply_wait = close_guard_wait(&pool, held.backend, &reply).await;
    let close = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &local.human_id,
        json!({}),
    );
    // The close can wait on the fixture or the first reader's tuple lock.
    // Exclude that reader so only the new close's actual wait can qualify.
    let close_wait = guard_wait_excluding(
        &pool,
        &[held.backend, reply_wait.as_ref().map(|r| r.0).unwrap_or(-1)],
        &close,
        &[reply_wait.as_ref().map(|r| r.0).unwrap_or(-1)],
    )
    .await;
    release_tenant(held).await;
    let reply = reply.await.unwrap();
    let close = close.await.unwrap();
    assert!(reply_wait.unwrap().1.contains("tenant_authority_guards"));
    assert!(close_wait.unwrap().1.contains("tenant_authority_guards"));
    assert_eq!(reply.0, 200, "{reply:?}");
    assert_eq!(close.0, 409, "{close:?}");
    assert!(close.1["message"]
        .as_str()
        .unwrap()
        .contains("execution bindings changed"));
    assert_eq!(admission_count(&pool, &local.tenant).await, before + 2);
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 1));

    // The explicit retry discovers the new origin scope before any call lock.
    let held = hold_tenant(&pool, &origin.tenant).await;
    let close = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &local.human_id,
        json!({}),
    );
    let wait = close_guard_wait(&pool, held.backend, &close).await;
    let probe: Result<Option<String>, sqlx::Error> = sqlx::query_scalar(
        "SELECT call_id FROM recruitment_calls WHERE call_id=$1 FOR SHARE NOWAIT",
    )
    .bind(&call)
    .fetch_optional(&pool)
    .await;
    release_tenant(held).await;
    let close = close.await.unwrap();
    assert!(wait.unwrap().1.contains("tenant_authority_guards"));
    assert!(
        matches!(probe, Ok(Some(_))),
        "all origin guards precede the call lock: {probe:?}"
    );
    assert_eq!(close.0, 200, "{close:?}");
    assert_eq!(close.1["panel"], json!([role]));
    assert_eq!(call_effects(&pool, &call).await, ("closed".into(), 1, 1));
}

/// Call tenants are immutable through the public API. This adversarial fixture
/// changes that route while the response waits; no foreign expression may be
/// decoded or row locked under the stale declared scope.
#[tokio::test]
async fn a_changed_call_route_refuses_before_decoding_its_foreign_payload() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "route-call", 1).await;
    let foreign = call_world(&client, &base, "route-foreign", 0).await;
    let call = open_for(&client, &base, &local, 1).await;
    let held = hold_tenant(&pool, &local.tenant).await;
    let reply = spawn_post(
        &client,
        &base,
        &format!("/v1/calls/{call}/respond"),
        &local.roles[0],
        json!({"kind":"decline"}),
    );
    let wait = close_guard_wait(&pool, held.backend, &reply).await;
    sqlx::query("UPDATE recruitment_calls SET tenant_id=$2, expression='\"unreadable foreign policy\"'::jsonb WHERE call_id=$1")
        .bind(&call).bind(&foreign.tenant).execute(&pool).await.unwrap();
    release_tenant(held).await;
    let reply = reply.await.unwrap();
    assert!(wait.unwrap().1.contains("tenant_authority_guards"));
    assert_eq!(reply.0, 409, "{reply:?}");
    assert!(reply.1["message"]
        .as_str()
        .unwrap()
        .contains("execution bindings changed"));
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 0));
}

/// An adversarial stored concurrency value faults the candidate SELECT cast.
/// It is a storage error, not absent enrollment; close's admissions roll back.
#[tokio::test]
async fn candidate_storage_errors_propagate_and_leave_no_partial_close_or_response() {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let world = call_world(&client, &base, "candidate-storage", 1).await;
    let role = &world.roles[0];
    let call = open_for(&client, &base, &world, 1).await;
    let respond = format!("/v1/calls/{call}/respond");
    let (status, reply) = post(&client, &base, &respond, role, &json!({"kind":"join"})).await;
    assert_eq!(status, 200, "{reply}");
    let stored: (i32, Value) = sqlx::query_as(
        "SELECT v.version, v.profile FROM profile_versions v JOIN agent_profiles p \
         ON p.role_id=v.role_id AND p.current_version=v.version WHERE v.role_id=$1",
    )
    .bind(role)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE profile_versions SET profile=jsonb_set(profile,'{availability}','{\"concurrency\":\"unreadable\"}'::jsonb) WHERE role_id=$1 AND version=$2")
        .bind(role).bind(stored.0).execute(&pool).await.unwrap();
    let before = admission_count(&pool, &world.tenant).await;
    let close = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &world.human_id,
        &json!({}),
    )
    .await;
    let join = post(&client, &base, &respond, role, &json!({"kind":"join"})).await;
    // Non-participation still skips profile eligibility even on this fixture.
    let decline = post(&client, &base, &respond, role, &json!({"kind":"decline"})).await;
    sqlx::query("UPDATE profile_versions SET profile=$3 WHERE role_id=$1 AND version=$2")
        .bind(role)
        .bind(stored.0)
        .bind(&stored.1)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(close.0, 500, "{close:?}");
    assert_eq!(join.0, 500, "{join:?}");
    assert_eq!(decline.0, 200, "{decline:?}");
    assert_eq!(admission_count(&pool, &world.tenant).await, before);
    assert_eq!(call_effects(&pool, &call).await, ("open".into(), 0, 1));
    let kind: String =
        sqlx::query_scalar("SELECT response_kind FROM recruitment_responses WHERE call_id=$1")
            .bind(&call)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kind, "decline");
    let (status, reply) = post(&client, &base, &respond, role, &json!({"kind":"join"})).await;
    assert_eq!(status, 200, "restored profile: {reply}");
    let (status, closed) = post(
        &client,
        &base,
        &format!("/v1/calls/{call}/close"),
        &world.human_id,
        &json!({}),
    )
    .await;
    assert_eq!(status, 200, "{closed}");
}
