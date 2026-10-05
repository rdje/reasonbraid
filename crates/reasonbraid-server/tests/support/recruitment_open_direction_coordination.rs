//! Ordinary guarded-open controls adapted from the immutable historical producer.
use super::*;

const FIXTURE_KEY: i64 = 70_021_422;

#[derive(Clone, Copy, Debug)]
enum Side {
    Local,
    Remote,
}

#[derive(Clone, Copy, Debug)]
enum Order {
    OpenFirst(Side),
    WriterFirst(Side),
    Live,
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

async fn consume(mut job: tokio::task::JoinHandle<(u16, Value)>) -> Result<(u16, Value), String> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), &mut job).await {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(_) => {
            job.abort();
            let _ = job.await;
            Err("HTTP task exceeded its consumed deadline".to_owned())
        }
    }
}

type Direction = (String, String, bool, bool, chrono::DateTime<chrono::Utc>);
type Administration = (Value, Value, String, String);

#[derive(Debug)]
struct Snapshot {
    directions: Vec<Direction>,
    epochs: Vec<(String, i64)>,
    invitations: (i64, i64),
    effects: (i64, i64),
    revocations: Vec<Administration>,
    clock: chrono::DateTime<chrono::Utc>,
}

async fn snapshot(
    pool: &PgPool,
    local: &CallWorld,
    remote: &CallWorld,
    writer_tenant: &str,
) -> Result<Snapshot, sqlx::Error> {
    let directions = sqlx::query_as(
        "SELECT tenant_id, status, directory_visibility, recruitment, expires_at \
         FROM federation_agreements WHERE (tenant_id = $1 AND remote_tenant_id = $2) \
            OR (tenant_id = $2 AND remote_tenant_id = $1) ORDER BY tenant_id",
    )
    .bind(&local.tenant)
    .bind(&remote.tenant)
    .fetch_all(pool)
    .await?;
    let epochs = sqlx::query_as(
        "SELECT tenant_id, revocation_epoch FROM tenants \
         WHERE tenant_id = ANY($1) ORDER BY tenant_id",
    )
    .bind(vec![local.tenant.clone(), remote.tenant.clone()])
    .fetch_all(pool)
    .await?;
    let invitations = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE decision = 'allowed'), \
                count(*) FILTER (WHERE decision = 'denied') \
         FROM authorization_records WHERE tenant_id = $1 \
           AND action = 'thread_invite' AND target_thread = $2",
    )
    .bind(&local.tenant)
    .bind(&local.thread_id)
    .fetch_one(pool)
    .await?;
    let effects = sqlx::query_as(
        "SELECT (SELECT count(*) FROM recruitment_calls WHERE tenant_id = $1), \
                (SELECT count(*) FROM recruitment_offers o \
                 JOIN recruitment_calls c ON c.call_id = o.call_id WHERE c.tenant_id = $1)",
    )
    .bind(&local.tenant)
    .fetch_one(pool)
    .await?;
    let revocations = sqlx::query_as(
        "SELECT e.operation, e.outcome, a.decision, a.action \
         FROM administrative_effects e JOIN authorization_records a ON a.record_id = e.record_id \
         WHERE e.tenant_id = $1 AND e.operation->>'kind' = 'federation_direction_revoke'",
    )
    .bind(writer_tenant)
    .fetch_all(pool)
    .await?;
    let clock = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await?;
    Ok(Snapshot {
        directions,
        epochs,
        invitations,
        effects,
        revocations,
        clock,
    })
}

async fn finite_pair(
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

async fn install(pool: &PgPool, role: reasonbraid_core::AgentRoleId) -> Result<(), sqlx::Error> {
    // AgentRoleId's canonical Display is the only interpolated value. The conditional
    // fires for this foreign row, regardless of whether a local row came first.
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION open_direction_coordination_pause() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.role_id = '{role}' THEN \
           PERFORM pg_advisory_xact_lock({FIXTURE_KEY}::bigint); END IF; RETURN NEW; END; $$; \
         CREATE TRIGGER open_direction_coordination_pause BEFORE INSERT ON recruitment_offers \
         FOR EACH ROW EXECUTE FUNCTION open_direction_coordination_pause()"
    ))
    .execute(pool)
    .await?;
    Ok(())
}

async fn uninstall(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(
        "DROP TRIGGER open_direction_coordination_pause ON recruitment_offers; \
         DROP FUNCTION open_direction_coordination_pause()",
    )
    .execute(pool)
    .await?;
    Ok(())
}

fn direction_status<'a>(snapshot: &'a Snapshot, tenant: &str) -> &'a str {
    &snapshot
        .directions
        .iter()
        .find(|row| row.0 == tenant)
        .unwrap()
        .1
}

async fn run(order: Order) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    // Initialize native client/server before creating expiry or holding locks.
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let local = call_world(&client, &base, "open-direction-local", 1).await;
    let remote = call_world(&client, &base, "open-direction-remote", 1).await;
    finite_pair(&pool, &client, &base, &local, &remote).await;
    let side = match order {
        Order::OpenFirst(side) | Order::WriterFirst(side) => Some(side),
        Order::Live => None,
    };
    let (admin, writer_tenant, counterpart) = match side.unwrap_or(Side::Local) {
        Side::Local => (&local.human_id, &local.tenant, &remote.tenant),
        Side::Remote => (&remote.human_id, &remote.tenant, &local.tenant),
    };
    let revoke = json!({ "tenant_id": writer_tenant, "remote_tenant_id": counterpart });
    let before = snapshot(&pool, &local, &remote, writer_tenant)
        .await
        .unwrap();
    assert_eq!(before.directions.len(), 2);
    assert!(before
        .directions
        .iter()
        .all(|r| r.1 == "accepted" && r.2 && !r.3 && r.4 > before.clock));
    assert_eq!(before.invitations, (0, 0));
    assert_eq!(before.effects, (0, 0));
    assert!(before.revocations.is_empty());
    let mut body = call_body(&local, 1, 4);
    body["expression"]["scope"] = json!("network");

    let mut observed = None;
    let mut writer_wait = None;
    let mut writer_finished_while_held = None;
    let writer_result;
    let during;
    let outcome;
    if matches!(order, Order::WriterFirst(_)) {
        writer_result = Some(
            post(
                &client,
                &base,
                "/v1/federation-agreements/revoke",
                admin,
                &revoke,
            )
            .await,
        );
        during = snapshot(&pool, &local, &remote, writer_tenant)
            .await
            .unwrap();
        outcome = post(&client, &base, "/v1/calls", &local.human_id, &body).await;
    } else {
        let foreign: reasonbraid_core::AgentRoleId = remote.roles[0].parse().unwrap();
        install(&pool, foreign).await.unwrap();
        let mut holder = reasonbraid_server::db::begin(&pool).await.unwrap();
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(FIXTURE_KEY)
            .execute(&mut *holder)
            .await
            .unwrap();
        let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *holder)
            .await
            .unwrap();
        let open = spawn_post(&client, &base, "/v1/calls", &local.human_id, body);
        let open_wait = observe(&pool, blocker, &open).await;
        let writer = if matches!(order, Order::OpenFirst(_)) {
            let job = spawn_post(
                &client,
                &base,
                "/v1/federation-agreements/revoke",
                admin,
                revoke,
            );
            if let Ok(Some(wait)) = &open_wait {
                writer_wait = Some(observe(&pool, wait.pid, &job).await);
            }
            writer_finished_while_held = Some(job.is_finished());
            Some(job)
        } else {
            None
        };
        let during_result = snapshot(&pool, &local, &remote, writer_tenant).await;
        let open_still_held = !open.is_finished();
        let release = holder.commit().await;
        let open_result = consume(open).await;
        let revoke_result = match writer {
            Some(job) => Some(consume(job).await),
            None => None,
        };
        let cleanup = uninstall(&pool).await;
        // No desired assertion occurs until both HTTP jobs, holder and trigger
        // are consumed/removed, including the error-observation paths.
        release.expect("foreign-offer fixture releases");
        cleanup.expect("foreign-offer fixture trigger/function removed");
        let wait = open_wait
            .expect("actual blocker query")
            .expect("selected foreign row waits");
        assert_ne!(wait.pid, blocker);
        assert!(
            wait.query.contains("INSERT INTO recruitment_offers"),
            "{wait:?}"
        );
        assert!(wait.began_at < before.directions[0].4);
        assert!(
            open_still_held,
            "open remains at the selected foreign INSERT"
        );
        observed = Some((blocker, wait));
        during = during_result.expect("observe while the offer is held");
        outcome = open_result.expect("open HTTP task consumed");
        writer_result = revoke_result.map(|r| r.expect("writer HTTP task consumed"));
    }

    let (status, opened) = outcome;
    let after = snapshot(&pool, &local, &remote, writer_tenant)
        .await
        .unwrap();
    let offers: Vec<(String, String)> = sqlx::query_as(
        "SELECT r.role_id, r.tenant_id FROM recruitment_offers o \
         JOIN agent_roles r ON r.role_id = o.role_id WHERE o.call_id = $1 ORDER BY r.role_id",
    )
    .bind(opened["call_id"].as_str().unwrap_or(""))
    .fetch_all(&pool)
    .await
    .unwrap();
    let local_count = offers.iter().filter(|r| r.1 == local.tenant).count();
    let remote_count = offers.iter().filter(|r| r.1 == remote.tenant).count();
    eprintln!("open direction coordination {order:?}: foreign_role={}, observed={observed:?}, writer_wait={writer_wait:?}, writer_finished_while_held={writer_finished_while_held:?}, before={before:?}, during={during:?}, after={after:?}, open_status={status}, opened={opened}, writer_result={writer_result:?}, offers={offers:?}, local={local_count}, remote={remote_count}", remote.roles[0]);
    assert_eq!(status, 200, "{opened}");
    assert_eq!(local_count, 1, "local subscriber keeps its offer");
    assert_eq!(opened["offered_to"], offers.len());
    assert_eq!(after.effects, (1, offers.len() as i64));
    assert_eq!(after.invitations, (1, 0));
    assert_eq!(before.epochs, during.epochs);
    assert_eq!(
        before.epochs, after.epochs,
        "direction verbs do not bump epochs"
    );
    assert!(
        after.directions.iter().all(|r| r.4 > after.clock),
        "no expiry confound"
    );
    if let Some((writer_status, revoked)) = &writer_result {
        assert_eq!(*writer_status, 200, "{revoked}");
        assert_eq!(revoked["revoked"], 1);
        assert_eq!(direction_status(&after, writer_tenant), "revoked");
        assert_eq!(after.revocations.len(), 1);
        let (operation, effect, decision, action) = &after.revocations[0];
        assert_eq!(operation["remote_tenant_id"], *counterpart);
        assert_eq!(effect["kind"], "applied");
        assert_eq!(decision, "allowed");
        assert_eq!(action, "tenant_admin");
    }
    match order {
        Order::WriterFirst(_) => {
            assert_eq!(direction_status(&during, writer_tenant), "revoked");
            assert_eq!(during.effects, (0, 0));
            assert_eq!(during.invitations, (0, 0));
            assert_eq!(during.revocations.len(), 1);
            assert_eq!(remote_count, 0, "writer-first keeps only the local offer");
        }
        Order::Live => {
            assert_eq!(during.effects, (0, 0));
            assert_eq!(during.invitations, (0, 0));
            assert!(after.revocations.is_empty());
            assert!(after.directions.iter().all(|r| r.1 == "accepted"));
            assert_eq!(
                remote_count, 1,
                "live consent retains the selected foreign offer"
            );
        }
        Order::OpenFirst(side) => {
            assert_eq!(during.effects, (0, 0));
            assert_eq!(during.invitations, (0, 0));
            assert_eq!(
                remote_count, 1,
                "earlier selected foreign offer commits on release"
            );
            assert!(!writer_finished_while_held.unwrap(),
                "{side:?} public direction writer must wait for the earlier selected foreign offer transaction; during={during:?}, after={after:?}");
            assert_eq!(direction_status(&during, writer_tenant), "accepted");
            assert!(during.revocations.is_empty());
            let wait = writer_wait
                .unwrap()
                .expect("writer blocker query")
                .expect("actual writer guard wait");
            assert!(wait.query.contains("tenant_authority_guards"), "{wait:?}");
        }
    }
}

#[tokio::test]
async fn open_directory_call_direction_writer_waits_for_selected_foreign_offer() {
    run(Order::OpenFirst(Side::Local)).await;
}

#[tokio::test]
async fn open_directory_foreign_direction_writer_waits_for_selected_foreign_offer() {
    run(Order::OpenFirst(Side::Remote)).await;
}

#[tokio::test]
async fn open_directory_call_direction_writer_first_keeps_only_local_offer() {
    run(Order::WriterFirst(Side::Local)).await;
}

#[tokio::test]
async fn open_directory_foreign_direction_writer_first_keeps_only_local_offer() {
    run(Order::WriterFirst(Side::Remote)).await;
}

#[tokio::test]
async fn open_directory_live_consent_keeps_selected_foreign_offer() {
    run(Order::Live).await;
}
