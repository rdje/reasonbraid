//! Actual private administrative composition; boundary setup is fixture DATA.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::mailbox::ledger;
use serde_json::Value;
use sqlx::PgPool;
use std::time::{Duration, Instant};
use time::{Duration as SignedDuration, OffsetDateTime};

fn reason() -> AdministrativeReason {
    AdministrativeReason::new(
        "Explicit finite recipient policy; protected local opt-in remains separate",
    )
    .unwrap()
}
async fn run(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    recipient: AgentRoleId,
    expected_version: Option<i64>,
    config: Config,
) -> Result<Outcome, Error> {
    transact_with_error(
        pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                configure_in_tx(
                    context,
                    &Request {
                        tenant,
                        principal: &principal,
                        recipient,
                        expected_version,
                        config: &config,
                        reason: &reason(),
                    },
                )
                .await
            })
        },
    )
    .await
}
async fn history(pool: &PgPool, tenant: TenantId, recipient: AgentRoleId) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_object('versions',(SELECT jsonb_agg(to_jsonb(p) ORDER BY policy_version) FROM mailbox_policy_versions p WHERE tenant_id=$1 AND recipient_role=$2),'allocation',(SELECT to_jsonb(a) FROM mailbox_allocations a WHERE tenant_id=$1 AND recipient_role=$2))")
        .bind(tenant.to_string()).bind(recipient.to_string()).fetch_one(pool).await.unwrap()
}
async fn summary(pool: &PgPool, tenant: TenantId) -> Value {
    serde_json::to_value(
        ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap()
}

async fn expiry(
    pool: &PgPool,
    tenant: TenantId,
    administrator: &GrantSubject,
    recipient: AgentRoleId,
    version: i64,
    config: &Config,
) {
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let original: Vec<(String, OffsetDateTime)> = sqlx::query_as("SELECT grant_id,expires_at FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
        .bind(tenant.to_string()).bind(administrator.id_string()).fetch_all(&mut *fixture).await.unwrap();
    assert!(!original.is_empty());
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '2 seconds' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
        .bind(tenant.to_string()).bind(administrator.id_string()).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let before = history(pool, tenant, recipient).await;
    let mut holder = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut holder, tenant, GuardMode::Shared)
        .await
        .unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let (db, caller, mut next) = (pool.clone(), administrator.clone(), config.clone());
    next.enabled = false;
    let waiting =
        tokio::spawn(async move { run(&db, tenant, caller, recipient, Some(version), next).await });
    let deadline = Instant::now() + Duration::from_secs(5);
    let waiter = loop {
        let blocked: Vec<(i32, OffsetDateTime)> = sqlx::query_as("SELECT pid,xact_start FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid))")
            .bind(holder_pid).fetch_all(pool).await.unwrap();
        if !blocked.is_empty() {
            assert_eq!(blocked.len(), 1, "one actual owned policy waiter");
            let first_expiry: OffsetDateTime = sqlx::query_scalar("SELECT min(expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
                .bind(tenant.to_string()).bind(administrator.id_string()).fetch_one(pool).await.unwrap();
            assert!(
                blocked[0].1 < first_expiry,
                "BEGIN-time mutation must start while administration is still live"
            );
            break blocked[0].0;
        }
        assert!(
            Instant::now() < deadline,
            "actual policy transaction must wait on the retained tenant guard"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    loop {
        let expired: bool = sqlx::query_scalar("SELECT bool_and(clock_timestamp()>=expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"tenant_admin\"]'::jsonb")
            .bind(tenant.to_string()).bind(administrator.id_string()).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "owned administration expires during the actual wait"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let result = waiting.await.unwrap().unwrap();
    assert!(
        matches!(result.change, Change::Denied { .. }),
        "post-wait administration must deny before a policy version is created: {result:?}"
    );
    let fresh: bool = sqlx::query_scalar("SELECT decision='denied' AND decided_at>=(SELECT max(expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$3 AND actions @> '[\"tenant_admin\"]'::jsonb) FROM authorization_records WHERE tenant_id=$1 AND record_id=$2")
        .bind(tenant.to_string()).bind(result.record_id).bind(administrator.id_string()).fetch_one(pool).await.unwrap();
    assert!(fresh);
    assert_eq!(history(pool, tenant, recipient).await, before);
    // Restore only these owned fixture grant instants, not live issuance.
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    for (id, expires_at) in original {
        sqlx::query("UPDATE authority_grants SET expires_at=$3 WHERE tenant_id=$1 AND grant_id=$2")
            .bind(tenant.to_string())
            .bind(id)
            .bind(expires_at)
            .execute(&mut *fixture)
            .await
            .unwrap();
    }
    fixture.commit().await.unwrap();
    println!("mailbox policy guard wait witness: holder={holder_pid} waiter={waiter}; actual administration expires after BEGIN/before final evaluation, denial creates no version");
}

pub(crate) async fn finite_policy_versions(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
) {
    let GrantSubject::Role(recipient) = role else {
        panic!("local recipient Role fixture")
    };
    let recipient = *recipient;
    let before = history(pool, tenant, recipient).await;
    let amounts = summary(pool, tenant).await;
    let version = before["allocation"]["policy_version"].as_i64().unwrap();
    let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    let one = MailboxResources {
        calls: 1,
        input_tokens: 1,
        output_tokens: 1,
        wall_clock_seconds: 1,
    };
    let submitted_expiry = at + SignedDuration::hours(1) + SignedDuration::nanoseconds(123);
    let config = Config {
        enabled: true,
        // A hard recipient zero disables new spending without erasing old
        // holds/known charges. Root and recipient are independent gate caps.
        total_dimensions: MailboxResources {
            calls: 0,
            input_tokens: 0,
            output_tokens: 0,
            wall_clock_seconds: 0,
        },
        per_attempt: one,
        per_root: one,
        max_reply_depth: 2,
        max_concurrent: NonZeroU32::new(1).unwrap(),
        expires_at: crate::db::decode_utc_timestamp(submitted_expiry, "expires_at").unwrap(),
    };
    let denied = run(
        pool,
        tenant,
        role.clone(),
        recipient,
        Some(version),
        config.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(denied.change, Change::Denied { .. }));
    let effects: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(tenant.to_string())
    .bind(denied.record_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(effects, 0);
    assert_eq!(history(pool, tenant, recipient).await, before);
    let (caller, next) = (administrator.clone(), config.clone());
    let rollback: Result<(), Error> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Exclusive)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                let result = configure_in_tx(
                    context,
                    &Request {
                        tenant,
                        principal: &caller,
                        recipient,
                        expected_version: Some(version),
                        config: &next,
                        reason: &reason(),
                    },
                )
                .await?;
                assert!(matches!(result.change, Change::Applied { .. }));
                Err(Error::from(sqlx::Error::Protocol(
                    "owned policy caller rollback".into(),
                )))
            })
        },
    )
    .await;
    assert!(
        matches!(rollback,Err(Error::Guard(GuardError::Storage(ref e))) if e.to_string().contains("owned policy caller rollback"))
    );
    assert_eq!(history(pool, tenant, recipient).await, before);
    let applied = run(
        pool,
        tenant,
        administrator.clone(),
        recipient,
        Some(version),
        config.clone(),
    )
    .await
    .unwrap();
    let Change::Applied { policy, allocation } = &applied.change else {
        panic!("actual admin configures finite version: {applied:?}")
    };
    assert_eq!(policy.policy_version, version + 1);
    assert_eq!(allocation.policy_version, policy.policy_version);
    assert_eq!(policy.issued_at, policy.created_at);
    assert_eq!(policy.issued_at, allocation.updated_at);
    assert_eq!(policy.expires_at.unix_nanoseconds() % 1_000, 0);
    assert_ne!(
        policy.expires_at, config.expires_at,
        "stored expiry is not a nanosecond input echo"
    );
    assert_eq!(
        policy.expires_at.unix_nanoseconds(),
        submitted_expiry.unix_timestamp_nanos().div_euclid(1_000) * 1_000
    );
    let (actor, decision, decided_at, effected_at, outcome): (
        String,
        String,
        OffsetDateTime,
        OffsetDateTime,
        Value,
    ) = sqlx::query_as(
        "SELECT a.actor, a.decision, a.decided_at, e.effected_at, e.outcome
         FROM authorization_records a JOIN administrative_effects e USING (tenant_id, record_id)
         WHERE a.tenant_id = $1 AND a.record_id = $2",
    )
    .bind(tenant.to_string())
    .bind(&applied.record_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(actor, actor_handle_for_subject(administrator).to_string());
    assert_eq!(decision, "allowed");
    assert_eq!(
        decided_at.unix_timestamp_nanos(),
        policy.issued_at.unix_nanoseconds()
    );
    assert_eq!(
        effected_at.unix_timestamp_nanos(),
        policy.issued_at.unix_nanoseconds()
    );
    assert_eq!(outcome["kind"], "applied");
    let committed = history(pool, tenant, recipient).await;
    for old in before["versions"].as_array().unwrap() {
        assert!(
            committed["versions"].as_array().unwrap().contains(old),
            "old immutable versions remain exact"
        );
    }
    assert_eq!(
        summary(pool, tenant).await,
        amounts,
        "a new zero-total version never resets old unknown holds or known/overrun amounts"
    );
    let replay = run(
        pool,
        tenant,
        administrator.clone(),
        recipient,
        Some(version + 1),
        config.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(replay.change, Change::NoOp { .. }));
    assert_eq!(history(pool, tenant, recipient).await, committed);
    let stale = run(
        pool,
        tenant,
        administrator.clone(),
        recipient,
        Some(version),
        config.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        stale.change,
        Change::Refused {
            code: AdministrativeRefusal::InvalidTransition,
            ..
        }
    ));
    let missing = run(
        pool,
        tenant,
        administrator.clone(),
        AgentRoleId::new(),
        None,
        config.clone(),
    )
    .await
    .unwrap();
    assert!(matches!(
        missing.change,
        Change::Refused {
            code: AdministrativeRefusal::NotFound,
            ..
        }
    ));
    let mut invalid = config.clone();
    invalid.per_attempt.calls = 0;
    let invalid = run(
        pool,
        tenant,
        administrator.clone(),
        recipient,
        Some(version + 1),
        invalid,
    )
    .await
    .unwrap();
    assert!(matches!(
        invalid.change,
        Change::Refused {
            code: AdministrativeRefusal::InvalidCommand,
            ..
        }
    ));
    let (caller, next) = (administrator.clone(), config.clone());
    let boundary:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move{
        // Owned boundary DATA attenuation only; never legitimate root issuance.
        sqlx::query("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions-'message_handle' WHERE tenant_id=$1 AND status='active'")
            .bind(tenant.to_string()).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        assert!(matches!(configure_in_tx(context,&Request {tenant,principal:&caller,recipient,expected_version:Some(version+1),config:&next,reason:&reason()}).await?.change, Change::Refused {code:AdministrativeRefusal::Unauthorized,..}),"admin cannot widen its existing boundary");
        Err(Error::from(sqlx::Error::Protocol("owned boundary rollback".into())))
    })).await;
    assert!(
        matches!(boundary,Err(Error::Guard(GuardError::Storage(ref e))) if e.to_string().contains("owned boundary rollback"))
    );
    // Real final-effect storage fault after provisional policy/pointer writes.
    sqlx::query("CREATE FUNCTION test_mailbox_policy_effect_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned mailbox policy effect fault'; END $$").execute(pool).await.unwrap();
    sqlx::query("CREATE TRIGGER test_mailbox_policy_effect_fault BEFORE INSERT ON administrative_effects FOR EACH ROW WHEN (NEW.operation->>'kind'='mailbox_policy_provision') EXECUTE FUNCTION test_mailbox_policy_effect_fault()")
        .execute(pool).await.unwrap();
    let mut disabled = config.clone();
    disabled.enabled = false;
    let fault = run(
        pool,
        tenant,
        administrator.clone(),
        recipient,
        Some(version + 1),
        disabled,
    )
    .await;
    assert!(
        matches!(fault,Err(Error::Guard(GuardError::Storage(ref e))) if e.to_string().contains("owned mailbox policy effect fault")),
        "final storage fault requires whole rollback: {fault:?}"
    );
    sqlx::query("DROP TRIGGER test_mailbox_policy_effect_fault ON administrative_effects")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION test_mailbox_policy_effect_fault()")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(history(pool, tenant, recipient).await, committed);
    expiry(pool, tenant, administrator, recipient, version + 1, &config).await;
    assert_eq!(summary(pool, tenant).await, amounts);
    println!("mailbox policy witness: actual tenant-admin/unchanged Handle boundary, immutable finite version/CAS and NoOp, canonical stored expiry, whole caller/effect-fault rollback, old unknown/spent untouched; no grant issuer or protected local opt-in proof");
}
