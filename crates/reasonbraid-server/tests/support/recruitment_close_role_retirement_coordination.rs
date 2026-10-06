//! Closing-principal retirement controls, owned by PEER-COLLAB .18.2.
use super::recruitment_guards::tenant_transaction;
use super::*;
use reasonbraid_core::{actor_handle_for_subject, AgentRoleId, GrantSubject, TenantId};

const PANEL_HOLD: i64 = 70_021_451;

#[derive(Clone, Copy, Debug)]
enum Order {
    Live,
    Minimum,
    FreshWriterFirst,
    QueuedWriterFirst,
    CloseFirst,
}

#[derive(Debug, sqlx::FromRow)]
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
        let row = sqlx::query_as(
            "SELECT pid,query,pg_blocking_pids(pid) AS blockers FROM pg_stat_activity \
             WHERE datname=current_database() AND wait_event_type='Lock' \
               AND $1=ANY(pg_blocking_pids(pid)) AND NOT (pid=ANY($2))",
        )
        .bind(blocker)
        .bind(exclude)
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
            Err("close-role HTTP task exceeded consumed deadline".to_owned())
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
            panic!("close fixture did not enter canonical guard: {error:?}");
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

type Admission = (String, String, Option<String>, Option<String>);

#[derive(Debug)]
struct Snapshot {
    grant_status: String,
    identity_grants: Vec<(String, String)>,
    retired: i64,
    epochs: Vec<(String, i64)>,
    admissions: Vec<Admission>,
    call_status: String,
    panels: Vec<Value>,
    retirements: Vec<(Value, Value, String, String)>,
}

async fn snapshot(
    pool: &PgPool,
    call: &CallWorld,
    identity: &CallWorld,
    grant: &str,
    actor: &str,
    call_id: &str,
) -> Result<Snapshot, sqlx::Error> {
    let grant_status = sqlx::query_scalar("SELECT status FROM authority_grants WHERE grant_id=$1")
        .bind(grant)
        .fetch_one(pool)
        .await?;
    let identity_grants = sqlx::query_as(
        "SELECT grant_id,status FROM authority_grants \
         WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 ORDER BY grant_id",
    )
    .bind(&identity.tenant)
    .bind(&identity.roles[0])
    .fetch_all(pool)
    .await?;
    let retired = sqlx::query_scalar(
        "SELECT count(*) FROM role_retirements WHERE tenant_id=$1 AND role_id=$2",
    )
    .bind(&identity.tenant)
    .bind(&identity.roles[0])
    .fetch_one(pool)
    .await?;
    let epochs = sqlx::query_as(
        "SELECT tenant_id,revocation_epoch FROM tenants WHERE tenant_id=ANY($1) ORDER BY tenant_id",
    )
    .bind(vec![call.tenant.clone(), identity.tenant.clone()])
    .fetch_all(pool)
    .await?;
    let admissions = sqlx::query_as(
        "SELECT action,decision,grant_id,boundary_id FROM authorization_records \
         WHERE tenant_id=$1 AND actor=$2 AND action IN ('thread_invite','tenant_admin') \
         ORDER BY decided_at,record_id",
    )
    .bind(&call.tenant)
    .bind(actor)
    .fetch_all(pool)
    .await?;
    let call_status = sqlx::query_scalar("SELECT status FROM recruitment_calls WHERE call_id=$1")
        .bind(call_id)
        .fetch_one(pool)
        .await?;
    let panels = sqlx::query_scalar("SELECT panel FROM recruitment_panels WHERE call_id=$1")
        .bind(call_id)
        .fetch_all(pool)
        .await?;
    let retirements = sqlx::query_as(
        "SELECT e.operation,e.outcome,a.decision,a.action FROM administrative_effects e \
         JOIN authorization_records a ON a.record_id=e.record_id \
         WHERE e.tenant_id=$1 AND e.operation->>'kind'='role_retire' \
           AND e.operation->>'role_id'=$2",
    )
    .bind(&identity.tenant)
    .bind(&identity.roles[0])
    .fetch_all(pool)
    .await?;
    Ok(Snapshot {
        grant_status,
        identity_grants,
        retired,
        epochs,
        admissions,
        call_status,
        panels,
        retirements,
    })
}

fn epoch(snapshot: &Snapshot, tenant: &str) -> i64 {
    snapshot
        .epochs
        .iter()
        .find(|row| row.0 == tenant)
        .unwrap()
        .1
}

#[derive(Clone, Copy)]
struct CloseFixture<'a> {
    call: &'a CallWorld,
    identity: &'a CallWorld,
    grant: &'a reasonbraid_core::AuthorityGrant,
    actor: &'a str,
    call_id: &'a str,
    pool: &'a PgPool,
}

struct Evidence {
    before: Snapshot,
    during: Snapshot,
    outcome: (u16, Value),
    writer_result: Option<(u16, Value)>,
    observed: Option<(i32, Wait)>,
    writer_wait: Option<Result<Option<Wait>, sqlx::Error>>,
    writer_finished_while_held: Option<bool>,
}

async fn run(order: Order) {
    let _guard = guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let base = server.base();
    let client = reqwest::Client::new();
    let call = call_world(&client, &base, "close-role-call", 1).await;
    let identity = call_world(&client, &base, "close-role-identity", 1).await;
    let call_scope: TenantId = call.tenant.parse().unwrap();
    assert!(
        call_scope < identity.tenant.parse::<TenantId>().unwrap(),
        "fixture holds the first sorted key"
    );
    let role: AgentRoleId = identity.roles[0].parse().unwrap();
    let actor = actor_handle_for_subject(&GrantSubject::Role(role)).to_string();
    let grant = super::recruitment_open_role_retirement_coordination::issue_for_foreign_role(
        &pool, &call, role,
    )
    .await;
    let minimum = if matches!(order, Order::Minimum) {
        2
    } else {
        1
    };
    let opened = post(
        &client,
        &base,
        "/v1/calls",
        &identity.roles[0],
        &call_body(&call, minimum, 3),
    )
    .await;
    assert_eq!(opened.0, 200, "trusted foreign initiator: {opened:?}");
    let call_id = opened.1["call_id"].as_str().unwrap().to_owned();
    let joined = post(
        &client,
        &base,
        &format!("/v1/calls/{call_id}/respond"),
        &call.roles[0],
        &json!({"kind":"join"}),
    )
    .await;
    assert_eq!(joined.0, 200, "real local panel candidate: {joined:?}");
    let before = snapshot(&pool, &call, &identity, &grant.grant_id, &actor, &call_id)
        .await
        .unwrap();
    assert_eq!(before.retired, 0);
    assert_eq!(before.grant_status, "active");
    assert!(!before.identity_grants.is_empty());
    assert!(before.identity_grants.iter().all(|row| row.1 == "active"));
    assert_eq!(before.admissions.len(), 1);
    assert_eq!(before.call_status, "open");
    assert!(before.panels.is_empty() && before.retirements.is_empty());
    let path = format!("/v1/calls/{call_id}/close");
    let retire_path = format!("/v1/admin/roles/{role}/retire");
    let retire_body =
        json!({"tenant_id":identity.tenant,"reason":"owned closing-principal control"});
    let fixture = CloseFixture {
        call: &call,
        identity: &identity,
        grant: &grant,
        actor: &actor,
        call_id: &call_id,
        pool: &pool,
    };
    let mut observed = None;
    let mut writer_wait = None;
    let mut writer_finished_while_held = None;
    let during;
    let outcome;
    let writer_result;
    if matches!(order, Order::FreshWriterFirst | Order::Minimum) {
        writer_result = if matches!(order, Order::FreshWriterFirst) {
            Some(
                post(
                    &client,
                    &base,
                    &retire_path,
                    &identity.human_id,
                    &retire_body,
                )
                .await,
            )
        } else {
            None
        };
        during = snapshot(&pool, &call, &identity, &grant.grant_id, &actor, &call_id)
            .await
            .unwrap();
        outcome = post(&client, &base, &path, &identity.roles[0], &json!({})).await;
    } else {
        let (held_tenant, held_insert, blocker) = if matches!(order, Order::QueuedWriterFirst) {
            let held = hold_tenant(&pool, call_scope).await;
            let pid = held.backend;
            (Some(held), None, pid)
        } else {
            let mut held = hold_inserts(&pool, "recruitment_panels", PANEL_HOLD).await;
            let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *held)
                .await
                .unwrap();
            (None, Some(held), pid)
        };
        let close = spawn_post(&client, &base, &path, &identity.roles[0], json!({}));
        let close_wait = observe(&pool, blocker, &[], &close).await;
        let writer = if matches!(order, Order::Live) {
            None
        } else {
            let job = spawn_post(
                &client,
                &base,
                &retire_path,
                &identity.human_id,
                retire_body,
            );
            if matches!(order, Order::CloseFirst) {
                if let Ok(Some(wait)) = &close_wait {
                    writer_wait = Some(observe(&pool, wait.pid, &[wait.pid], &job).await);
                }
            } else {
                // The queued close is behind A; B's public writer finishes first.
                let wait_result = consume(job).await;
                writer_finished_while_held = Some(true);
                let snap =
                    snapshot(&pool, &call, &identity, &grant.grant_id, &actor, &call_id).await;
                let still_held = !close.is_finished();
                let released = release_tenant(held_tenant.unwrap()).await;
                let closed = consume(close).await;
                released.expect("canonical fixture hold consumed");
                let wait = close_wait.unwrap().expect("actual queued close guard wait");
                assert!(
                    still_held
                        && wait.query.contains("tenant_authority_guards")
                        && wait.blockers.contains(&blocker),
                    "{wait:?}"
                );
                observed = Some((blocker, wait));
                during = snap.unwrap();
                outcome = closed.unwrap();
                writer_result = Some(wait_result.unwrap());
                return finish(
                    order,
                    &fixture,
                    Evidence {
                        before,
                        during,
                        outcome,
                        writer_result,
                        observed,
                        writer_wait,
                        writer_finished_while_held,
                    },
                )
                .await;
            }
            writer_finished_while_held = Some(job.is_finished());
            Some(job)
        };
        let snap = snapshot(&pool, &call, &identity, &grant.grant_id, &actor, &call_id).await;
        let still_held = !close.is_finished();
        release_inserts(&pool, "recruitment_panels", held_insert.unwrap()).await;
        let closed = consume(close).await;
        let retired = match writer {
            Some(job) => Some(consume(job).await),
            None => None,
        };
        let wait = close_wait.unwrap().expect("actual close panel INSERT wait");
        assert!(
            still_held
                && wait.query.contains("INSERT INTO recruitment_panels")
                && wait.blockers.contains(&blocker),
            "{wait:?}"
        );
        observed = Some((blocker, wait));
        during = snap.unwrap();
        outcome = closed.unwrap();
        writer_result = retired.map(|result| result.unwrap());
    }
    finish(
        order,
        &fixture,
        Evidence {
            before,
            during,
            outcome,
            writer_result,
            observed,
            writer_wait,
            writer_finished_while_held,
        },
    )
    .await;
}

async fn finish(order: Order, fixture: &CloseFixture<'_>, evidence: Evidence) {
    let CloseFixture {
        call,
        identity,
        grant,
        actor,
        call_id,
        pool,
    } = *fixture;
    let Evidence {
        before,
        during,
        outcome,
        writer_result,
        observed,
        writer_wait,
        writer_finished_while_held,
    } = evidence;
    let after = snapshot(pool, call, identity, &grant.grant_id, actor, call_id)
        .await
        .unwrap();
    eprintln!("CLOSE_ROLE {order:?} call_tenant={} identity_tenant={} role={role} grant={} actor={actor} before={before:?} during={during:?} after={after:?} observed={observed:?} writer_wait={writer_wait:?} writer_finished={writer_finished_while_held:?} close={outcome:?} writer={writer_result:?}",call.tenant,identity.tenant,grant.grant_id,role=identity.roles[0]);
    assert_eq!(
        after.grant_status, "active",
        "B retirement leaves the A-issued grant"
    );
    assert_eq!(epoch(&after, &call.tenant), epoch(&before, &call.tenant));
    if let Some((status, retired)) = writer_result {
        assert_eq!(status, 200, "{retired}");
        assert_eq!(retired["role_id"], identity.roles[0]);
        assert_eq!(retired["revoked_grants"], before.identity_grants.len());
        assert_eq!(after.retired, 1);
        assert!(after.identity_grants.iter().all(|row| row.1 == "revoked"));
        assert_eq!(
            epoch(&after, &identity.tenant),
            epoch(&before, &identity.tenant) + 1
        );
        assert_eq!(after.retirements.len(), 1);
        let (operation, effect, decision, action) = &after.retirements[0];
        assert_eq!(operation["role_id"], identity.roles[0]);
        assert_eq!(effect["kind"], "applied");
        assert_eq!(decision, "allowed");
        assert_eq!(action, "tenant_admin");
    } else {
        assert_eq!(after.retired, 0);
        assert_eq!(after.epochs, before.epochs);
    }
    let invitations: Vec<_> = after
        .admissions
        .iter()
        .filter(|row| row.0 == "thread_invite")
        .collect();
    assert!(invitations.iter().all(|row| row.1 == "allowed"
        && row.2.as_deref() == Some(grant.grant_id.as_str())
        && row.3.as_deref() == Some(grant.boundary_id.as_str())));
    match order {
        Order::FreshWriterFirst | Order::QueuedWriterFirst => {
            assert_eq!(during.retired, 1);
            assert_eq!(
                outcome.0, 403,
                "retired principal must not close with surviving foreign grant: {outcome:?}"
            );
            assert_eq!(outcome.1["code"], "unauthorized");
            assert_eq!(after.call_status, "open");
            assert!(after.panels.is_empty());
            assert_eq!(after.admissions.len(), 1);
        }
        Order::Minimum => {
            assert_eq!(outcome.0, 409, "{outcome:?}");
            assert_eq!(outcome.1["code"], "invalid_transition");
            assert_eq!(after.call_status, "open");
            assert!(after.panels.is_empty());
            assert_eq!(after.admissions.len(), 3);
            assert_eq!(invitations.len(), 2);
        }
        Order::Live | Order::CloseFirst => {
            assert_eq!(outcome.0, 200, "{outcome:?}");
            assert_eq!(outcome.1["panel"], json!([call.roles[0]]));
            assert_eq!(after.call_status, "closed");
            assert_eq!(after.panels, vec![json!([call.roles[0]])]);
            assert_eq!(after.admissions.len(), 3);
            assert_eq!(invitations.len(), 2);
            assert_eq!(
                during.admissions.len(),
                1,
                "provisional close admissions stay uncommitted"
            );
            if matches!(order, Order::CloseFirst) {
                assert!(
                    !writer_finished_while_held.unwrap(),
                    "B retirement must wait for earlier close by its B principal"
                );
                assert_eq!(during.retired, 0);
                let wait = writer_wait
                    .unwrap()
                    .unwrap()
                    .expect("actual B writer guard wait");
                let close_pid = observed.as_ref().unwrap().1.pid;
                assert!(
                    wait.query.contains("tenant_authority_guards")
                        && wait.blockers.contains(&close_pid),
                    "{wait:?}"
                );
            }
        }
    }
    if matches!(order, Order::Live | Order::Minimum | Order::CloseFirst) {
        let owner_checks: Vec<_> = after
            .admissions
            .iter()
            .filter(|row| row.0 == "tenant_admin")
            .collect();
        assert_eq!(owner_checks.len(), 1);
        assert_eq!(owner_checks[0].1, "denied");
    }
}

/// Scope overflow still writes close admissions, so its bounded refusal context
/// must retain the foreign principal's coordination even without candidate guards.
pub(super) async fn scope_refusal_retains_principal_guard(
    pool: &PgPool,
    client: &reqwest::Client,
    base: &str,
    call: &CallWorld,
    identity: &CallWorld,
    joiners: &[String],
) {
    let role: AgentRoleId = identity.roles[0].parse().unwrap();
    let actor = actor_handle_for_subject(&GrantSubject::Role(role)).to_string();
    let grant = super::recruitment_open_role_retirement_coordination::issue_for_foreign_role(
        pool, call, role,
    )
    .await;
    let opened = post(
        client,
        base,
        "/v1/calls",
        &identity.roles[0],
        &call_body(call, 9, 9),
    )
    .await;
    assert_eq!(opened.0, 200, "foreign scope-control initiator: {opened:?}");
    let call_id = opened.1["call_id"].as_str().unwrap();
    for joiner in joiners {
        let joined = post(
            client,
            base,
            &format!("/v1/calls/{call_id}/respond"),
            joiner,
            &json!({"kind":"join"}),
        )
        .await;
        assert_eq!(joined.0, 200, "{joined:?}");
    }
    let before = snapshot(pool, call, identity, &grant.grant_id, &actor, call_id)
        .await
        .unwrap();
    let mut held = hold_inserts(pool, "authorization_records", PANEL_HOLD + 1).await;
    let blocker: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *held)
        .await
        .unwrap();
    let close = spawn_post(
        client,
        base,
        &format!("/v1/calls/{call_id}/close"),
        &identity.roles[0],
        json!({}),
    );
    let close_wait = observe(pool, blocker, &[], &close).await;
    let writer = spawn_post(
        client,
        base,
        &format!("/v1/admin/roles/{role}/retire"),
        &identity.human_id,
        json!({"tenant_id":identity.tenant,"reason":"owned close scope-refusal control"}),
    );
    let writer_wait = match &close_wait {
        Ok(Some(wait)) => Some(observe(pool, wait.pid, &[wait.pid], &writer).await),
        _ => None,
    };
    let writer_finished = writer.is_finished();
    let during = snapshot(pool, call, identity, &grant.grant_id, &actor, call_id).await;
    let still_held = !close.is_finished();
    release_inserts(pool, "authorization_records", held).await;
    let closed = consume(close).await;
    let retired = consume(writer).await;
    let after = snapshot(pool, call, identity, &grant.grant_id, &actor, call_id)
        .await
        .unwrap();
    eprintln!("CLOSE_ROLE ScopeRefusal before={before:?} during={during:?} after={after:?} close_wait={close_wait:?} writer_wait={writer_wait:?} writer_finished={writer_finished} close={closed:?} writer={retired:?}");
    let close_wait = close_wait
        .unwrap()
        .expect("actual close admission INSERT wait");
    assert!(
        still_held
            && close_wait
                .query
                .contains("INSERT INTO authorization_records")
            && close_wait.blockers.contains(&blocker),
        "{close_wait:?}"
    );
    let writer_wait = writer_wait
        .unwrap()
        .unwrap()
        .expect("actual principal guard wait on bounded refusal");
    assert!(
        !writer_finished
            && writer_wait.query.contains("tenant_authority_guards")
            && writer_wait.blockers.contains(&close_wait.pid),
        "{writer_wait:?}"
    );
    let during = during.unwrap();
    assert_eq!(during.retired, 0);
    assert_eq!(during.admissions, before.admissions);
    let closed = closed.unwrap();
    assert_eq!(closed.0, 400, "{closed:?}");
    assert_eq!(closed.1["code"], "invalid_command");
    assert_eq!(
        closed.1["message"],
        "the call requires 9 tenant scopes; one close supports at most 8"
    );
    let retired = retired.unwrap();
    assert_eq!(retired.0, 200, "{retired:?}");
    assert_eq!(retired.1["revoked_grants"], before.identity_grants.len());
    assert_eq!(after.retired, 1);
    assert_eq!(after.grant_status, "active");
    assert!(after.identity_grants.iter().all(|row| row.1 == "revoked"));
    assert_eq!(epoch(&after, &call.tenant), epoch(&before, &call.tenant));
    assert_eq!(
        epoch(&after, &identity.tenant),
        epoch(&before, &identity.tenant) + 1
    );
    assert_eq!(after.call_status, "open");
    assert!(after.panels.is_empty());
    assert_eq!(after.admissions.len(), before.admissions.len() + 2);
    let invitations: Vec<_> = after
        .admissions
        .iter()
        .filter(|row| row.0 == "thread_invite")
        .collect();
    assert_eq!(invitations.len(), 2);
    assert!(invitations.iter().all(|row| row.1 == "allowed"
        && row.2.as_deref() == Some(grant.grant_id.as_str())
        && row.3.as_deref() == Some(grant.boundary_id.as_str())));
    let owner_checks: Vec<_> = after
        .admissions
        .iter()
        .filter(|row| row.0 == "tenant_admin")
        .collect();
    assert_eq!(owner_checks.len(), 1);
    assert_eq!(owner_checks[0].1, "denied");
    assert_eq!(after.retirements.len(), 1);
    assert_eq!(after.retirements[0].0["role_id"], identity.roles[0]);
    assert_eq!(after.retirements[0].1["kind"], "applied");
    assert_eq!(after.retirements[0].2, "allowed");
    assert_eq!(after.retirements[0].3, "tenant_admin");
}

#[tokio::test]
async fn live_foreign_initiator_closes_with_two_admissions() {
    run(Order::Live).await;
}
#[tokio::test]
async fn foreign_initiator_minimum_refusal_keeps_two_admissions() {
    run(Order::Minimum).await;
}
#[tokio::test]
async fn already_retired_foreign_initiator_is_refused_by_http() {
    run(Order::FreshWriterFirst).await;
}
#[tokio::test]
async fn queued_close_rechecks_foreign_principal_retirement() {
    run(Order::QueuedWriterFirst).await;
}
#[tokio::test]
async fn earlier_close_retains_foreign_principal_guard_through_panel_insert() {
    run(Order::CloseFirst).await;
}
