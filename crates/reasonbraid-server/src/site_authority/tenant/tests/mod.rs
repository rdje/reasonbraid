//! Caller-owned site composition, not Handle issuance or identity authentication.

use super::*;
use crate::authority::transaction::{transact_with_error, Limits};
use crate::mailbox::{ledger, policy};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

type TestError = Box<dyn std::error::Error + Send + Sync>;
type Inspection = Outcome<(i64, UtcTimestamp)>;

fn reason() -> Reason {
    Reason::new("Inspect through the actual caller-owned site transaction").unwrap()
}

async fn inspect(
    context: &mut TenantTransaction<'_>,
    tenant: TenantId,
    subject: &GrantSubject,
    calls: Arc<AtomicUsize>,
) -> Result<Inspection, TestError> {
    authorized_in_context(
        context,
        &Request {
            tenant,
            subject,
            action: Action::RegistryInspect,
            target: json!({"registry":"workflow_profiles","caller_tenant":tenant}),
            reason: &reason(),
        },
        move |context, at| {
            Box::pin(async move {
                calls.fetch_add(1, Ordering::SeqCst);
                let count: i64 = sqlx::query_scalar("SELECT count(*) FROM workflow_profiles")
                    .fetch_one(context.connection(tenant, GuardMode::Exclusive)?)
                    .await?;
                Ok(Effect::Inspected((count, at)))
            })
        },
    )
    .await
}

async fn run(
    pool: &PgPool,
    tenant: TenantId,
    subject: GrantSubject,
    calls: Arc<AtomicUsize>,
) -> Result<Inspection, TestError> {
    transact_with_error(
        pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| Box::pin(async move { inspect(context, tenant, &subject, calls).await }),
    )
    .await
}

async fn policy_history(pool: &PgPool, tenant: TenantId, role: &GrantSubject) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('versions',(SELECT jsonb_agg(to_jsonb(p) ORDER BY policy_version) FROM mailbox_policy_versions p WHERE tenant_id=$1 AND recipient_role=$2),'allocation',(SELECT to_jsonb(a) FROM mailbox_allocations a WHERE tenant_id=$1 AND recipient_role=$2))")
        .bind(tenant.to_string()).bind(role.id_string()).fetch_one(pool).await.unwrap()
}

pub(crate) async fn caller_owned_site_gate(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let denied = run(pool, tenant, administrator.clone(), calls.clone())
        .await
        .unwrap();
    assert!(
        matches!(denied, Outcome::Denied { .. }),
        "tenant administration implies no site capability: {denied:?}"
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "unadmitted callback never runs"
    );
    let (caller, counter) = (administrator.clone(), calls.clone());
    let scope: Result<Inspection, TestError> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |context| Box::pin(async move { inspect(context, tenant, &caller, counter).await }),
    )
    .await;
    assert!(
        matches!(scope,Err(ref e) if matches!(e.downcast_ref::<GuardError>(),Some(GuardError::ScopeMismatch))),
        "actual exclusive scope is required: {scope:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let ceiling = Scope {
        actions: vec![Action::RegistryInspect],
        valid_from: crate::db::decode_utc_timestamp(at - time::Duration::seconds(1), "valid_from")
            .unwrap(),
        expires_at: crate::db::decode_utc_timestamp(at + time::Duration::hours(1), "expires_at")
            .unwrap(),
    };
    // These are the actual protected operator APIs: SESSION_USER on the owned
    // server issues root authority explicitly; no tenant grant is upgraded.
    let boundary = crate::site_authority::issue_boundary(pool, &ceiling, &reason())
        .await
        .unwrap();
    let scope = Scope {
        expires_at: crate::db::decode_utc_timestamp(at + time::Duration::seconds(4), "expires_at")
            .unwrap(),
        ..ceiling
    };
    let issued = crate::site_authority::issue_grant(
        pool,
        boundary.result["boundary_id"].as_str().unwrap(),
        administrator,
        &scope,
        &reason(),
    )
    .await
    .unwrap();
    let grant = issued.result["grant_id"].as_str().unwrap().to_owned();
    let (caller, counter) = (administrator.clone(), calls.clone());
    let rollback: Result<(), TestError> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                assert!(matches!(
                    inspect(context, tenant, &caller, counter).await?,
                    Outcome::Completed { .. }
                ));
                Err(std::io::Error::other("owned site caller rollback").into())
            })
        },
    )
    .await;
    assert!(matches!(rollback,Err(ref e) if e.to_string().contains("owned site caller rollback")));
    let completed = run(pool, tenant, administrator.clone(), calls.clone())
        .await
        .unwrap();
    let Outcome::Completed {
        audit_id,
        value: (count, at),
    } = completed
    else {
        panic!("explicit current root grant admits inspection")
    };
    let (outcome, decided_at, grant_id): (String, OffsetDateTime, String) =
        sqlx::query_as("SELECT outcome,decided_at,grant_id FROM site_audit WHERE audit_id=$1")
            .bind(audit_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(outcome, "inspected");
    assert_eq!(
        crate::db::decode_utc_timestamp(decided_at, "decided_at").unwrap(),
        at
    );
    assert_eq!(grant_id, grant);
    assert_eq!(
        count,
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM workflow_profiles")
            .fetch_one(pool)
            .await
            .unwrap()
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "one provisional and one committed callback"
    );
    let (caller, missing) = (
        administrator.clone(),
        format!("unregistered_{}", uuid::Uuid::now_v7().simple()),
    );
    let refused:Outcome<bool> = transact_with_error::<_,TestError,_>(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move {
        authorized_in_context(context,&Request {tenant,subject:&caller,action:Action::RegistryInspect,target:json!({"registry":"workflow_profiles","profile_id":missing}),reason:&reason()},move|context,_at|Box::pin(async move {
            let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workflow_profiles WHERE profile_id=$1)").bind(missing).fetch_one(context.connection(tenant,GuardMode::Exclusive)?).await?;
            assert!(!exists);
            Ok(Effect::Refused {value:false,reason:"workflow_not_found"})
        })).await
    })).await.unwrap();
    let Outcome::Completed {
        audit_id,
        value: false,
    } = refused
    else {
        panic!("current root domain refusal remains distinct from absent capability")
    };
    let domain: (String, String, String) =
        sqlx::query_as("SELECT grant_id,outcome,reason FROM site_audit WHERE audit_id=$1")
            .bind(audit_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(
        domain,
        (grant.clone(), "denied".into(), "workflow_not_found".into())
    );
    let before = policy_history(pool, tenant, role).await;
    let amounts = serde_json::to_value(
        ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap();
    let old:policy::Policy=sqlx::query_as("SELECT p.* FROM mailbox_policy_versions p JOIN mailbox_allocations a USING(tenant_id,recipient_role,policy_version) WHERE p.tenant_id=$1 AND p.recipient_role=$2")
        .bind(tenant.to_string()).bind(role.id_string()).fetch_one(pool).await.unwrap();
    let next = policy::Config {
        enabled: !old.enabled,
        total_dimensions: old.total_dimensions.0,
        per_attempt: old.per_attempt.0,
        per_root: old.per_root.0,
        max_reply_depth: u32::try_from(old.max_reply_depth).unwrap(),
        max_concurrent: std::num::NonZeroU32::new(u32::try_from(old.max_concurrent).unwrap())
            .unwrap(),
        expires_at: old.expires_at,
    };
    sqlx::query("CREATE FUNCTION test_owned_site_audit_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned site composition audit fault'; END $$").execute(pool).await.unwrap();
    sqlx::query("CREATE TRIGGER test_owned_site_audit_fault BEFORE INSERT ON site_audit FOR EACH ROW WHEN (NEW.action='registry_inspect') EXECUTE FUNCTION test_owned_site_audit_fault()")
        .execute(pool).await.unwrap();
    let (caller, recipient, counter) = (
        administrator.clone(),
        role.id_string().parse().unwrap(),
        calls.clone(),
    );
    let fault: Result<(), TestError> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                let result = policy::configure_in_tx(
                    context,
                    &policy::Request {
                        tenant,
                        principal: &caller,
                        recipient,
                        expected_version: Some(old.policy_version),
                        config: &next,
                        reason: &reasonbraid_core::AdministrativeReason::new(
                            "Independent authorized caller mutation before site inspection",
                        )
                        .unwrap(),
                    },
                )
                .await?;
                assert!(matches!(result.change, policy::Change::Applied { .. }));
                inspect(context, tenant, &caller, counter).await?;
                Ok(())
            })
        },
    )
    .await;
    assert!(
        matches!(fault,Err(ref e) if matches!(e.downcast_ref::<crate::site_authority::Error>(),Some(crate::site_authority::Error::Sql(sql)) if sql.to_string().contains("owned site composition audit fault"))),
        "root audit failure preserves its original storage error: {fault:?}"
    );
    sqlx::query("DROP TRIGGER test_owned_site_audit_fault ON site_audit")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_owned_site_audit_fault()")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        policy_history(pool, tenant, role).await,
        before,
        "root audit fault rolls back earlier actual authorized caller policy/allocation/effect"
    );
    let mut holder = crate::db::begin(pool).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT guard_id FROM site_authority_guard WHERE guard_id=1 FOR UPDATE")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let (db, caller, counter) = (pool.clone(), administrator.clone(), calls.clone());
    let waiting = tokio::spawn(async move { run(&db, tenant, caller, counter).await });
    let deadline = Instant::now() + Duration::from_secs(5);
    let waiter = loop {
        let blocked:Vec<(i32,OffsetDateTime)>=sqlx::query_as("SELECT pid,xact_start FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%site_authority_guard%'")
            .bind(holder_pid).fetch_all(pool).await.unwrap();
        if !blocked.is_empty() {
            assert_eq!(blocked.len(), 1);
            let expires: OffsetDateTime =
                sqlx::query_scalar("SELECT expires_at FROM site_grants WHERE grant_id=$1")
                    .bind(&grant)
                    .fetch_one(pool)
                    .await
                    .unwrap();
            assert!(
                blocked[0].1 < expires,
                "root BEGIN-time control starts while its actual site grant is live"
            );
            break blocked[0].0;
        }
        assert!(
            Instant::now() < deadline,
            "caller must actually wait for site guard"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    loop {
        let expired: bool = sqlx::query_scalar(
            "SELECT clock_timestamp()>=expires_at FROM site_grants WHERE grant_id=$1",
        )
        .bind(&grant)
        .fetch_one(pool)
        .await
        .unwrap();
        if expired {
            break;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let before_calls = calls.load(Ordering::SeqCst);
    holder.commit().await.unwrap();
    let result = waiting.await.unwrap().unwrap();
    assert!(
        matches!(result, Outcome::Denied { .. }),
        "post-site-wait current grant must deny without a callback: {result:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), before_calls);
    assert_eq!(policy_history(pool, tenant, role).await, before);
    assert_eq!(
        serde_json::to_value(
            ledger::usage::read_in_tx(pool, &tenant.to_string())
                .await
                .unwrap()
        )
        .unwrap(),
        amounts
    );
    println!("caller-owned site gate witness: explicit protected root grant, target Exclusive before actual site guard, callback/current root audit same DB time, whole caller and audit-fault rollback; holder={holder_pid} waiter={waiter} crosses actual site-grant expiry and callback never runs; no Handle issuance");
}
