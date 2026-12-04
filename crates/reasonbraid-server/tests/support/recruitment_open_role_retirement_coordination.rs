//! Ordinary guarded-open controls adapted from the immutable historical producer.
use super::*;
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorityGrant, GrantAction, GrantStatus, GrantSubject,
    RiskClass, TargetSelector, TenantId,
};

// The fixture uses the same canonical bounded transaction owner as existing controls.
use super::recruitment_guards::tenant_transaction;

const FIXTURE_KEY: i64 = 70_021_431;

#[derive(Clone, Copy, Debug)]
enum Order {
    Live,
    FreshWriterFirst,
    OpenFirst,
    QueuedWriterFirst,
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
        let row = sqlx::query_as(
            "SELECT pid, xact_start AS began_at, query FROM pg_stat_activity \
             WHERE datname = current_database() AND xact_start IS NOT NULL \
               AND $1 = ANY(pg_blocking_pids(pid))",
        )
        .bind(blocker)
        .fetch_optional(pool)
        .await?;
        if row.is_some() || tokio::time::Instant::now() >= deadline {
            return Ok(row);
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
            Err("HTTP task exceeded its consumed deadline".to_owned())
        }
    }
}

struct HeldTenant {
    backend: i32,
    release: tokio::sync::oneshot::Sender<()>,
    job: tokio::task::JoinHandle<Result<(), tenant_transaction::GuardError>>,
}

async fn hold_first_tenant(pool: &PgPool, tenant: TenantId) -> HeldTenant {
    let pool = pool.clone();
    let (entered_tx, entered) = tokio::sync::oneshot::channel();
    let (release, released) = tokio::sync::oneshot::channel();
    let mut job = tokio::spawn(async move {
        tenant_transaction::transact(
            &pool,
            &[(tenant, tenant_transaction::GuardMode::Exclusive)],
            move |tx| {
                Box::pin(async move {
                    let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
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
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), entered).await;
    match result {
        Ok(Ok(backend)) => HeldTenant {
            backend,
            release,
            job,
        },
        error => {
            let _ = release.send(());
            job.abort();
            let _ = (&mut job).await;
            panic!("fixture did not enter its canonical guard: {error:?}");
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct Source {
    tenant_id: String,
    subject_kind: String,
    subject_id: String,
    boundary_id: String,
    status: String,
    valid_from: chrono::DateTime<chrono::Utc>,
    expires_at: chrono::DateTime<chrono::Utc>,
}

type Admission = (String, Option<String>, Option<String>, String);
type Administration = (Value, Value, String, String);

#[derive(Debug)]
struct Snapshot {
    source: Source,
    identity_grants: Vec<(String, String)>,
    retired: i64,
    epochs: Vec<(String, i64)>,
    invitations: Vec<Admission>,
    effects: (i64, i64),
    retirements: Vec<Administration>,
    clock: chrono::DateTime<chrono::Utc>,
}

async fn snapshot(
    pool: &PgPool,
    call: &CallWorld,
    identity: &CallWorld,
    grant_id: &str,
) -> Result<Snapshot, sqlx::Error> {
    let source = sqlx::query_as(
        "SELECT tenant_id, subject_kind, subject_id, boundary_id, status, valid_from, expires_at \
         FROM authority_grants WHERE grant_id = $1",
    )
    .bind(grant_id)
    .fetch_one(pool)
    .await?;
    let identity_grants = sqlx::query_as(
        "SELECT grant_id, status FROM authority_grants \
         WHERE tenant_id = $1 AND subject_kind = 'role' AND subject_id = $2 ORDER BY grant_id",
    )
    .bind(&identity.tenant)
    .bind(&identity.roles[0])
    .fetch_all(pool)
    .await?;
    let retired = sqlx::query_scalar(
        "SELECT count(*) FROM role_retirements WHERE tenant_id = $1 AND role_id = $2",
    )
    .bind(&identity.tenant)
    .bind(&identity.roles[0])
    .fetch_one(pool)
    .await?;
    let epochs = sqlx::query_as(
        "SELECT tenant_id, revocation_epoch FROM tenants WHERE tenant_id = ANY($1) ORDER BY tenant_id",
    )
    .bind(vec![call.tenant.clone(), identity.tenant.clone()])
    .fetch_all(pool)
    .await?;
    let invitations = sqlx::query_as(
        "SELECT decision, grant_id, boundary_id, actor FROM authorization_records \
         WHERE tenant_id = $1 AND action = 'thread_invite' AND target_thread = $2 \
         ORDER BY decided_at, record_id",
    )
    .bind(&call.tenant)
    .bind(&call.thread_id)
    .fetch_all(pool)
    .await?;
    let effects = sqlx::query_as(
        "SELECT (SELECT count(*) FROM recruitment_calls WHERE tenant_id = $1), \
                (SELECT count(*) FROM recruitment_offers o \
                 JOIN recruitment_calls c ON c.call_id = o.call_id WHERE c.tenant_id = $1)",
    )
    .bind(&call.tenant)
    .fetch_one(pool)
    .await?;
    let retirements = sqlx::query_as(
        "SELECT e.operation, e.outcome, a.decision, a.action \
         FROM administrative_effects e JOIN authorization_records a ON a.record_id = e.record_id \
         WHERE e.tenant_id = $1 AND e.operation->>'kind' = 'role_retire' \
           AND e.operation->>'role_id' = $2",
    )
    .bind(&identity.tenant)
    .bind(&identity.roles[0])
    .fetch_all(pool)
    .await?;
    let clock = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await?;
    Ok(Snapshot {
        source,
        identity_grants,
        retired,
        epochs,
        invitations,
        effects,
        retirements,
        clock,
    })
}

pub(super) async fn issue_for_foreign_role(
    pool: &PgPool,
    call: &CallWorld,
    role: AgentRoleId,
) -> AuthorityGrant {
    let (boundary_id, starts, ends): (
        String,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    ) = sqlx::query_as(
        "SELECT boundary_id, valid_from, expires_at FROM enrollment_boundaries \
                       WHERE tenant_id = $1 AND status = 'active'",
    )
    .bind(&call.tenant)
    .fetch_one(pool)
    .await
    .unwrap();
    let now: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("grt_open_role_route_{}_{role}", call.thread_id),
        boundary_id,
        tenant_id: call.tenant.parse().unwrap(),
        issuer: call.human_id.parse().unwrap(),
        subject: GrantSubject::Role(role),
        actions: vec![GrantAction::ThreadInvite],
        selector: TargetSelector::Threads {
            threads: vec![call.thread_id.parse().unwrap()],
        },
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
    // This is the published trusted Rust service, not private policy insertion
    // and not a claim that an untrusted HTTP caller can issue this grant.
    reasonbraid_server::create_grant(pool, &grant)
        .await
        .unwrap();
    grant
}

fn epoch(snapshot: &Snapshot, tenant: &str) -> i64 {
    snapshot
        .epochs
        .iter()
        .find(|row| row.0 == tenant)
        .unwrap()
        .1
}

fn assert_invitation(snapshot: &Snapshot, grant: &AuthorityGrant, actor: &str) {
    assert_eq!(snapshot.invitations.len(), 1);
    assert_eq!(
        snapshot.invitations[0],
        (
            "allowed".to_owned(),
            Some(grant.grant_id.clone()),
            Some(grant.boundary_id.clone()),
            actor.to_owned(),
        )
    );
}

async fn run(order: Order) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    // Complete native client/server setup before finite grant windows or holds.
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let call = call_world(&client, &base, "open-role-call", 1).await;
    let identity = call_world(&client, &base, "open-role-identity", 1).await;
    let call_scope: TenantId = call.tenant.parse().unwrap();
    let identity_scope: TenantId = identity.tenant.parse().unwrap();
    assert!(
        call_scope < identity_scope,
        "the fixture holds the first sorted key"
    );
    let role: AgentRoleId = identity.roles[0].parse().unwrap();
    let actor = actor_handle_for_subject(&GrantSubject::Role(role)).to_string();
    let grant = issue_for_foreign_role(&pool, &call, role).await;
    let before = snapshot(&pool, &call, &identity, &grant.grant_id)
        .await
        .unwrap();
    assert_eq!(before.source.tenant_id, call.tenant);
    assert_eq!(before.source.subject_kind, "role");
    assert_eq!(before.source.subject_id, identity.roles[0]);
    assert_eq!(before.source.boundary_id, grant.boundary_id);
    assert_eq!(before.source.status, "active");
    assert!(before.source.valid_from <= before.clock && before.source.expires_at > before.clock);
    assert!(!before.identity_grants.is_empty());
    assert!(before.identity_grants.iter().all(|row| row.1 == "active"));
    assert_eq!(before.retired, 0);
    assert!(before.invitations.is_empty() && before.retirements.is_empty());
    assert_eq!(before.effects, (0, 0));
    let path = format!("/v1/admin/roles/{role}/retire");
    let retirement =
        json!({ "tenant_id": identity.tenant, "reason": "owned cross-tenant role coordination" });
    let body = call_body(&call, 1, 4);

    let mut observed = None;
    let mut writer_wait = None;
    let mut writer_finished_while_held = None;
    let during;
    let outcome;
    let writer_result;
    if matches!(order, Order::FreshWriterFirst) {
        writer_result = Some(post(&client, &base, &path, &identity.human_id, &retirement).await);
        during = snapshot(&pool, &call, &identity, &grant.grant_id)
            .await
            .unwrap();
        outcome = post(&client, &base, "/v1/calls", &identity.roles[0], &body).await;
    } else {
        let (held_insert, held_tenant, blocker) = if matches!(order, Order::QueuedWriterFirst) {
            let held = hold_first_tenant(&pool, call_scope).await;
            let backend = held.backend;
            (None, Some(held), backend)
        } else {
            let mut held = hold_inserts(&pool, "recruitment_calls", FIXTURE_KEY).await;
            let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            (Some(held), None, backend)
        };
        let open = spawn_post(&client, &base, "/v1/calls", &identity.roles[0], body);
        let open_wait = observe(&pool, blocker, &open).await;
        let writer = if matches!(order, Order::Live) {
            None
        } else {
            let job = spawn_post(&client, &base, &path, &identity.human_id, retirement);
            if let Ok(Some(wait)) = &open_wait {
                writer_wait = Some(observe(&pool, wait.pid, &job).await);
            }
            writer_finished_while_held = Some(job.is_finished());
            Some(job)
        };
        let during_result = snapshot(&pool, &call, &identity, &grant.grant_id).await;
        let open_still_held = !open.is_finished();
        let release = match held_insert {
            Some(held) => held.commit().await.map_err(|error| error.to_string()),
            None => {
                let held = held_tenant.unwrap();
                let _ = held.release.send(());
                held.job
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|result| result.map_err(|error| error.to_string()))
            }
        };
        let open_result = consume(open).await;
        let retired_result = match writer {
            Some(job) => Some(consume(job).await),
            None => None,
        };
        let cleanup = if matches!(order, Order::QueuedWriterFirst) {
            Ok(())
        } else {
            sqlx::raw_sql(
                "DROP TRIGGER rb_test_hold_recruitment_calls ON recruitment_calls; \
                 DROP FUNCTION rb_test_hold_recruitment_calls()",
            )
            .execute(&pool)
            .await
            .map(|_| ())
        };
        // Consume all holders and HTTP jobs and remove the trigger before any
        // desired assertion, including when the observer reports an error.
        release.expect("fixture hold consumed");
        cleanup.expect("temporary call trigger removed");
        let wait = open_wait
            .expect("blocker query")
            .expect("actual open waits");
        assert_ne!(wait.pid, blocker);
        assert!(grant.expires_at > wait.began_at.into());
        assert!(open_still_held);
        if matches!(order, Order::QueuedWriterFirst) {
            assert!(wait.query.contains("tenant_authority_guards"), "{wait:?}");
        } else {
            assert!(
                wait.query.starts_with("INSERT INTO recruitment_calls"),
                "{wait:?}"
            );
        }
        observed = Some((blocker, wait));
        during = during_result.expect("observe held phase");
        outcome = open_result.expect("open HTTP task consumed");
        writer_result = retired_result.map(|result| result.expect("retirement HTTP task consumed"));
    }

    let after = snapshot(&pool, &call, &identity, &grant.grant_id)
        .await
        .unwrap();
    let (status, opened) = outcome;
    eprintln!("open role retirement coordination {order:?}: call_tenant={}, identity_tenant={}, role={role}, grant_id={}, observed={observed:?}, writer_wait={writer_wait:?}, writer_finished_while_held={writer_finished_while_held:?}, before={before:?}, during={during:?}, after={after:?}, open_status={status}, opened={opened}, writer_result={writer_result:?}", call.tenant, identity.tenant, grant.grant_id);
    assert_eq!(
        after.source.status, "active",
        "B retirement leaves the A grant"
    );
    assert_eq!(after.source.subject_id, role.to_string());
    assert!(after.source.valid_from <= after.clock && after.source.expires_at > after.clock);
    assert_eq!(epoch(&after, &call.tenant), epoch(&before, &call.tenant));
    if let Some((writer_status, retired)) = &writer_result {
        assert_eq!(*writer_status, 200, "{retired}");
        assert_eq!(retired["role_id"], role.to_string());
        assert_eq!(retired["revoked_grants"], before.identity_grants.len());
        assert_eq!(after.retired, 1);
        assert!(after.identity_grants.iter().all(|row| row.1 == "revoked"));
        assert_eq!(
            epoch(&after, &identity.tenant),
            epoch(&before, &identity.tenant) + 1
        );
        assert_eq!(after.retirements.len(), 1);
        let (operation, effect, decision, action) = &after.retirements[0];
        assert_eq!(operation["role_id"], role.to_string());
        assert_eq!(effect["kind"], "applied");
        assert_eq!(decision, "allowed");
        assert_eq!(action, "tenant_admin");
    }
    match order {
        Order::FreshWriterFirst => {
            assert_eq!(during.retired, 1);
            assert_eq!(status, 403, "{opened}");
            assert!(after.invitations.is_empty());
            assert_eq!(after.effects, (0, 0));
        }
        Order::QueuedWriterFirst => {
            assert!(writer_finished_while_held.unwrap());
            assert_eq!(during.retired, 1);
            assert!(during.invitations.is_empty());
            assert_eq!(during.effects, (0, 0));
            assert_eq!(status, 403,
                "a role retired before post-wait admission must not open using its still-active foreign grant: {opened}");
            assert!(after.invitations.is_empty());
            assert_eq!(after.effects, (0, 0));
        }
        Order::Live | Order::OpenFirst => {
            assert_eq!(status, 200, "{opened}");
            assert_eq!(opened["offered_to"], 1);
            assert_eq!(during.effects, (0, 0));
            assert!(
                during.invitations.is_empty(),
                "provisional admission is not visible"
            );
            assert_invitation(&after, &grant, &actor);
            assert_eq!(after.effects, (1, 1));
            if matches!(order, Order::Live) {
                assert_eq!(before.epochs, after.epochs);
                assert_eq!(after.retired, 0);
                assert!(after.retirements.is_empty());
            } else {
                assert!(
                    !writer_finished_while_held.unwrap(),
                    "public B retirement must wait for the earlier A open by its B principal"
                );
                assert_eq!(during.retired, 0);
                assert!(during.retirements.is_empty());
                let wait = writer_wait
                    .unwrap()
                    .expect("writer blocker query")
                    .expect("writer guard wait");
                assert!(wait.query.contains("tenant_authority_guards"), "{wait:?}");
            }
        }
    }
}

#[tokio::test]
async fn trusted_foreign_role_grant_opens_a_real_thread() {
    run(Order::Live).await;
}

#[tokio::test]
async fn fresh_open_refuses_a_retired_foreign_role_with_a_live_target_grant() {
    run(Order::FreshWriterFirst).await;
}

#[tokio::test]
async fn foreign_role_retirement_waits_for_its_earlier_open() {
    run(Order::OpenFirst).await;
}

#[tokio::test]
async fn queued_open_rechecks_foreign_role_retirement_after_its_guard_wait() {
    run(Order::QueuedWriterFirst).await;
}
