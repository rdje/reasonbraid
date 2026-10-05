//! Ordinary guarded-open controls adapted from the immutable historical producer.
use super::*;
use lock_wait::ExpireDirection;

#[derive(Clone, Copy, Debug)]
enum Case {
    ExpireAfterWait(ExpireDirection),
    LiveAfterWait,
    ExpiredBefore(ExpireDirection),
    TenantScopeExpired,
}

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
        let wait = sqlx::query_as::<_, Wait>(
            "SELECT a.pid, a.xact_start AS began_at, a.query \
             FROM pg_stat_activity a WHERE a.datname = current_database() \
               AND a.xact_start IS NOT NULL AND $1 = ANY(pg_blocking_pids(a.pid))",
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

pub(super) async fn past_expiry(
    pool: &PgPool,
    expires: chrono::DateTime<chrono::Utc>,
) -> Result<chrono::DateTime<chrono::Utc>, String> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let now =
            sqlx::query_scalar::<_, chrono::DateTime<chrono::Utc>>("SELECT clock_timestamp()")
                .fetch_one(pool)
                .await
                .map_err(|e| e.to_string())?;
        if now > expires {
            return Ok(now);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err("database clock did not pass the finite fixture expiry".to_owned());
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
            Err("open HTTP task exceeded its consumed deadline".to_owned())
        }
    }
}

pub(super) async fn finite_pair(
    pool: &PgPool,
    client: &reqwest::Client,
    base: &str,
    local: &CallWorld,
    remote: &CallWorld,
) {
    let directions = [
        (&local.human_id, &local.tenant, &remote.tenant),
        (&remote.human_id, &remote.tenant, &local.tenant),
    ];
    for (admin, tenant, counterpart) in directions {
        let (status, proposed) = post(
            client, base, "/v1/federation-agreements", admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": counterpart,
                     "directory_visibility": true, "recruitment": false,
                     "expires_at": (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339() }),
        ).await;
        assert_eq!(status, 200, "public finite proposal: {proposed}");
    }
    for (admin, tenant, counterpart) in directions {
        let (status, accepted) = post(
            client,
            base,
            "/v1/federation-agreements/accept",
            admin,
            &json!({ "tenant_id": tenant, "remote_tenant_id": counterpart }),
        )
        .await;
        assert_eq!(status, 200, "public acceptance: {accepted}");
    }
    lock_wait::assert_finite_pair(pool, &local.tenant, &remote.tenant).await;
}

/// Only the lifetime changes bypass public writers. The rows and finite consent
/// shape were established by the actual proposal/accept routes before any hold.
pub(super) async fn set_expiry(
    pool: &PgPool,
    local: &CallWorld,
    remote: &CallWorld,
    direction: ExpireDirection,
    after: bool,
) -> Result<chrono::DateTime<chrono::Utc>, sqlx::Error> {
    let (tenant, counterpart) = match direction {
        ExpireDirection::Local => (&local.tenant, &remote.tenant),
        ExpireDirection::Remote => (&remote.tenant, &local.tenant),
    };
    sqlx::query_scalar(
        "UPDATE federation_agreements SET expires_at = \
         clock_timestamp() + CASE WHEN $3 THEN interval '200 milliseconds' \
                                 ELSE interval '-1 millisecond' END \
         WHERE tenant_id = $1 AND remote_tenant_id = $2 RETURNING expires_at",
    )
    .bind(tenant)
    .bind(counterpart)
    .bind(after)
    .fetch_one(pool)
    .await
}

async fn run(case: Case) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    // Native client/server initialization precedes finite expiry and all holds.
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "open-clock-local", 1).await;
    let remote = call_world(&client, &base, "open-clock-remote", 1).await;
    finite_pair(&pool, &client, &base, &local, &remote).await;
    let finite: Vec<(String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT tenant_id, expires_at FROM federation_agreements \
         WHERE (tenant_id = $1 AND remote_tenant_id = $2) \
            OR (tenant_id = $2 AND remote_tenant_id = $1) ORDER BY tenant_id",
    )
    .bind(&local.tenant)
    .bind(&remote.tenant)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        finite.len(),
        2,
        "both actual proposals have finite lifetime"
    );
    if let Case::ExpiredBefore(direction) = case {
        set_expiry(&pool, &local, &remote, direction, false)
            .await
            .unwrap();
    } else if matches!(case, Case::TenantScopeExpired) {
        set_expiry(&pool, &local, &remote, ExpireDirection::Local, false)
            .await
            .unwrap();
        set_expiry(&pool, &local, &remote, ExpireDirection::Remote, false)
            .await
            .unwrap();
    }
    let mut body = call_body(&local, 1, 4);
    if !matches!(case, Case::TenantScopeExpired) {
        body["expression"]["scope"] = json!("network");
    }
    let waited = matches!(case, Case::ExpireAfterWait(_) | Case::LiveAfterWait);
    let mut observed = None;
    let mut expiry = None;
    let mut clock = None;
    let outcome = if waited {
        let mut holder = reasonbraid_server::db::begin(&pool).await.unwrap();
        // Exact source contract: recruitment::OPEN_CALL_LOCK_CLASS (0x5EC5)
        // and serialize_opens' two-key SQL. An actual blocker query qualifies it.
        sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2))")
            .bind(0x5EC5_i32)
            .bind(&local.tenant)
            .execute(&mut *holder)
            .await
            .unwrap();
        let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *holder)
            .await
            .unwrap();
        let request = spawn_post(&client, &base, "/v1/calls", &local.human_id, body);
        let wait = observe(&pool, blocker, &request).await;
        if let Case::ExpireAfterWait(direction) = case {
            let changed = set_expiry(&pool, &local, &remote, direction, true).await;
            if let Ok(expires) = &changed {
                clock = Some(past_expiry(&pool, *expires).await);
            }
            expiry = Some(changed);
        }
        let still_blocked = !request.is_finished();
        let calls_while_held: Result<i64, _> =
            sqlx::query_scalar("SELECT count(*) FROM recruitment_calls WHERE tenant_id = $1")
                .bind(&local.tenant)
                .fetch_one(&pool)
                .await;
        let released = holder.commit().await;
        let consumed = consume(request).await;
        // All request/holder lifetimes end before the desired-clock assertions.
        released.expect("serialization fixture releases");
        let wait = wait
            .expect("blocker observation query")
            .expect("actual serialized-open wait");
        let calls_while_held = calls_while_held.unwrap();
        assert_ne!(wait.pid, blocker, "the observed waiter is the open backend");
        assert!(wait.query.contains("pg_advisory_xact_lock"), "{wait:?}");
        assert!(
            still_blocked,
            "open stays blocked until the fixture releases"
        );
        assert_eq!(calls_while_held, 0);
        observed = Some((blocker, wait));
        consumed.expect("open request consumed after release")
    } else {
        post(&client, &base, "/v1/calls", &local.human_id, &body).await
    };
    let (status, opened) = outcome;
    assert_eq!(status, 200, "{case:?}: {opened}");
    let call = opened["call_id"].as_str().unwrap();
    let offers: Vec<(String, String)> = sqlx::query_as(
        "SELECT r.role_id, r.tenant_id FROM recruitment_offers o \
         JOIN agent_roles r ON r.role_id = o.role_id WHERE o.call_id = $1 ORDER BY r.role_id",
    )
    .bind(call)
    .fetch_all(&pool)
    .await
    .unwrap();
    let local_count = offers
        .iter()
        .filter(|(_, tenant)| tenant == &local.tenant)
        .count();
    let remote_count = offers
        .iter()
        .filter(|(_, tenant)| tenant == &remote.tenant)
        .count();
    let now: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let expires = expiry.map(|x| x.expect("controlled expiry update"));
    let past = clock.map(|x| x.expect("database clock passed expiry before release"));
    eprintln!("open clock coordination {case:?}: observed={observed:?}, expiry={expires:?}, clock_before_release={past:?}, clock_after={now}, finite={finite:?}, offers={offers:?}, local={local_count}, remote={remote_count}, opened={opened}");
    assert_eq!(local_count, 1, "the local subscriber keeps its offer");
    assert_eq!(opened["offered_to"], offers.len());
    if let Case::ExpireAfterWait(_) = case {
        let began = observed.as_ref().unwrap().1.began_at;
        let expires = expires.unwrap();
        assert!(
            began < expires,
            "actual BEGIN precedes expiry: {began}, {expires}"
        );
        assert!(
            past.unwrap() > expires,
            "database clock passed expiry while held"
        );
        assert_eq!(remote_count, 0,
            "{case:?} expired directory consent must exclude the foreign offer after the actual serialization wait; began={began}, expiry={expires}, offers={offers:?}");
    } else if matches!(case, Case::LiveAfterWait) {
        assert!(finite.iter().all(|(_, expires)| *expires > now));
        assert_eq!(
            remote_count, 1,
            "finite live bilateral consent still offers"
        );
    } else {
        assert_eq!(
            remote_count, 0,
            "expired consent or tenant scope offers only locally"
        );
    }
}

#[tokio::test]
async fn open_clock_local_expiry_after_serialization_excludes_the_foreign_offer() {
    run(Case::ExpireAfterWait(ExpireDirection::Local)).await;
}

#[tokio::test]
async fn open_clock_remote_expiry_after_serialization_excludes_the_foreign_offer() {
    run(Case::ExpireAfterWait(ExpireDirection::Remote)).await;
}

#[tokio::test]
async fn open_clock_finite_live_consent_after_serialization_keeps_both_offers() {
    run(Case::LiveAfterWait).await;
}

#[tokio::test]
async fn open_clock_already_expired_local_consent_offers_only_locally() {
    run(Case::ExpiredBefore(ExpireDirection::Local)).await;
}

#[tokio::test]
async fn open_clock_already_expired_remote_consent_offers_only_locally() {
    run(Case::ExpiredBefore(ExpireDirection::Remote)).await;
}

#[tokio::test]
async fn open_clock_tenant_scope_preserves_local_offers_with_expired_foreign_consent() {
    run(Case::TenantScopeExpired).await;
}
