//! R0748 ordinary enrollment-token caller-lifetime and Shared-mode controls.
//! Promotes only R0747's four token orders; no other node-admin branch.
use super::*;
use reasonbraid_core::{
    actor_handle_for_subject, AgentRoleId, AuthorityGrant, GrantAction, GrantStatus, GrantSubject,
    RiskClass, TargetSelector,
};

const EFFECT_HOLD: i64 = 70_048_761;
type Reply = (u16, Option<String>, Value);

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
        grant_id: format!("grt_admin_token_{caller}"),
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
    eprintln!("ADMIN_TOKEN_ISSUANCE parent_actions={actions} parent_window={starts:?}/{ends:?} grant={grant:?}");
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

async fn hold_target(pool: &PgPool, tenant: TenantId, mode: GuardMode) -> HeldTarget {
    let pool = pool.clone();
    let (entered_tx, entered) = oneshot::channel();
    let (release, released) = oneshot::channel();
    let mut job = tokio::spawn(async move {
        transact(&pool, &[(tenant, mode)], move |tx| {
            Box::pin(async move {
                let backend = sqlx::query_scalar("SELECT pg_backend_pid()")
                    .fetch_one(tx.connection(tenant, mode)?)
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
async fn hold_effect(pool: &PgPool, a: &World) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(EFFECT_HOLD)
        .execute(&mut *held)
        .await
        .unwrap();
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION peer_admin_token_hold() RETURNS trigger LANGUAGE plpgsql AS $$ \
         BEGIN IF NEW.tenant_id='{}' AND NEW.operation->>'kind'='{}' THEN \
         PERFORM pg_advisory_xact_lock({EFFECT_HOLD}); END IF; RETURN NEW; END $$; \
         CREATE TRIGGER peer_admin_token_hold BEFORE INSERT ON administrative_effects \
         FOR EACH ROW EXECUTE FUNCTION peer_admin_token_hold()",
        a.tenant, "node_enroll_token_issue"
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
        "DROP TRIGGER peer_admin_token_hold ON administrative_effects; \
         DROP FUNCTION peer_admin_token_hold()",
    )
    .execute(pool)
    .await?;
    Ok(())
}

struct Target {
    node: String,
}

async fn rows(pool: &PgPool, query: &str, key: &str) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar(query).bind(key).fetch_all(pool).await
}

#[derive(Debug, PartialEq)]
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

fn check_applied(t: &Target, before: &Snapshot, after: &Snapshot, reply: &Reply) {
    let record = &after.admissions[0];
    let effect = &after.effects[0];
    assert_eq!(effect["operation"]["node_id"], t.node);
    assert_eq!(before.target["nodes"], after.target["nodes"]);
    let token = only_row(&after.target, "tokens");
    assert!(before.target["tokens"].as_array().unwrap().is_empty());
    assert_eq!(token["token_id"], reply.2["token_id"]);
    assert_eq!(token["nonce"], reply.2["nonce"]);
    assert_eq!(token["issued_under"], record["record_id"]);
    assert_eq!(token["host_claim"], "controlled.example");
    assert_eq!(token["tenant_id"], record["tenant_id"]);
    assert!(token["used_at"].is_null() && token["superseded_at"].is_null());
    assert!(effect["submitted_reason"].is_null());
    let expiry: UtcTimestamp = reply.2["expires_at"].as_str().unwrap().parse().unwrap();
    let decided: UtcTimestamp = record["decided_at"].as_str().unwrap().parse().unwrap();
    assert_eq!(expiry.signed_millis_since(decided) / 1_000, 1_800);
}

async fn run(order: Order) {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let a = world(&client, &base, "foreign-admin-target").await;
    let b = world(&client, &base, "foreign-admin-caller").await;
    let caller: AgentRoleId = b.role.parse().unwrap();
    let grant = issue(&pool, &a, caller).await;
    let target = Target {
        node: reasonbraid_core::NodeId::new().to_string(),
    };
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
    let path = "/v1/nodes/enroll-tokens";
    let body = json!({"tenant_id":a.tenant,"node_id":target.node,"host_claim":"controlled.example","ttl_seconds":1800});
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
            let holder = hold_target(&pool, a.tenant.parse().unwrap(), GuardMode::Exclusive).await;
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
    eprintln!("ADMIN_TOKEN {order:?} result={result:?} retired={retired:?} observed={observed:?} writer_wait={writer_wait:?} writer_finished={writer_finished:?} before={before:?} during={during:?} after={after:?}");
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
            assert_eq!(effect["operation"]["kind"], "node_enroll_token_issue");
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
async fn case_1_1_token_issue_live() {
    run(Order::Live).await;
}

#[tokio::test]
async fn case_1_2_token_issue_fresh_retired() {
    run(Order::FreshRetired).await;
}

#[tokio::test]
async fn case_1_3_token_issue_queued_retired() {
    run(Order::QueuedRetired).await;
}

#[tokio::test]
async fn case_1_4_token_issue_earlier_action() {
    run(Order::EarlierAction).await;
}

// A compatible living holder distinguishes Shared from accidentally widened
// Exclusive acquisition for direct Humans and coincident Role/target scopes.
async fn shared_issuance(role: bool) {
    let Some(pool) = pool().await else { return };
    let base = format!("http://{}", serve(&pool).await);
    let client = reqwest::Client::new();
    let a = world(&client, &base, "shared-token-target").await;
    let granted = if role {
        Some(issue(&pool, &a, a.role.parse().unwrap()).await)
    } else {
        None
    };
    let principal = if role { &a.role } else { &a.human };
    let node = reasonbraid_core::NodeId::new().to_string();
    let holder = hold_target(&pool, a.tenant.parse().unwrap(), GuardMode::Shared).await;
    let holder_pid = holder.backend;
    let action = spawn_request(
        &client,
        &base,
        "/v1/nodes/enroll-tokens",
        principal,
        json!({"tenant_id":a.tenant,"node_id":node,"host_claim":"compatible.example","ttl_seconds":1800}),
    );
    let result = consume(action).await;
    let holder_present: Result<bool, sqlx::Error> = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1 AND datname=current_database())",
    )
    .bind(holder_pid)
    .fetch_one(&pool)
    .await;
    let tokens = rows(
        &pool,
        "SELECT to_jsonb(t) FROM node_enrollment_tokens t WHERE node_id=$1",
        &node,
    )
    .await;
    let released = holder.release().await;
    released.expect("compatible Shared holder consumed before assertions");
    let result = result.unwrap();
    assert!(
        holder_present.unwrap(),
        "the compatible holder was still living when issuance returned"
    );
    assert_eq!(result.0, 200, "compatible Shared issuance: {result:?}");
    let tokens = tokens.unwrap();
    assert_eq!(tokens.len(), 1);
    let token = &tokens[0];
    assert_eq!(token["node_id"], node);
    assert_eq!(token["tenant_id"], a.tenant);
    assert_eq!(token["issued_under"].as_str(), result.1.as_deref());
    assert_eq!(token["token_id"], result.2["token_id"]);
    assert_eq!(token["nonce"], result.2["nonce"]);
    let record: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM authorization_records r WHERE record_id=$1")
            .bind(result.1.as_ref().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(record["decision"], "allowed");
    assert_eq!(record["action"], "tenant_admin");
    assert_eq!(record["tenant_id"], a.tenant);
    assert_eq!(record["boundary_id"], a.boundary);
    let selected: Value =
        sqlx::query_scalar("SELECT to_jsonb(g) FROM authority_grants g WHERE grant_id=$1")
            .bind(record["grant_id"].as_str().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(selected["subject_id"], *principal);
    assert_eq!(
        selected["subject_kind"],
        if role { "role" } else { "human" }
    );
    if let Some(grant) = granted {
        assert_eq!(record["grant_id"], grant.grant_id);
    }
    let effect = load_tenant_administrative_effect(
        &pool,
        a.tenant.parse().unwrap(),
        result.1.as_ref().unwrap().parse().unwrap(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        effect.operation,
        AdministrativeOperation::NodeEnrollTokenIssue {
            node_id: AdministrativeTargetId::new(node).unwrap(),
        }
    );
    assert!(effect.outcome.changed_protected_state());
    assert!(effect.submitted_reason.is_none());
    let epoch: i64 = sqlx::query_scalar("SELECT revocation_epoch FROM tenants WHERE tenant_id=$1")
        .bind(&a.tenant)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(epoch, 0);
    eprintln!("ADMIN_TOKEN_SHARED role={role} holder={holder_pid} result={result:?} record={record:?} token={token:?} epoch={epoch}");
}

#[tokio::test]
async fn a_human_keeps_the_original_compatible_shared_target_mode() {
    shared_issuance(false).await;
}

#[tokio::test]
async fn a_same_tenant_role_keeps_the_compatible_shared_target_mode() {
    shared_issuance(true).await;
}
