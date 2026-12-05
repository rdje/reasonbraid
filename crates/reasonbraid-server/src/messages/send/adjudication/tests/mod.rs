//! Native actual actor and post-quota administrative/send conjunction.
//! Controlled grant windows here do not qualify legitimate live issuance.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::messages::SendRefusal;
use reasonbraid_core::TargetSelector;
use serde_json::Value;
use sqlx::PgPool;
use std::time::{Duration, Instant};

fn constraints(role: &GrantSubject) -> DelegationConstraints {
    DelegationConstraints {
        on_behalf_of: role.clone(),
        purpose: Some("Publish original retained answer".into()),
        scope: TargetSelector::TenantWide,
    }
}
fn draft<'a>(recipient: &'a str, input: &'a str, key: &'a str) -> Draft<'a> {
    Draft {
        recipient_role: recipient,
        kind: "reply",
        body: "  retained é🦀\nanswer  ",
        reply_to: Some(input),
        idempotency_key: key,
        expires_in_seconds: None,
    }
}
async fn counts(pool: &PgPool, tenant: TenantId, role: &GrantSubject) -> (i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM role_messages WHERE tenant_id=$1 AND sender_id=$2),(SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=$1 AND q.scope_kind='sender' AND q.scope_id=$2)")
        .bind(tenant.to_string()).bind(role.id_string()).fetch_one(pool).await.unwrap()
}
async fn run(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    delegation: Option<DelegationConstraints>,
    recipient: &str,
    input: &str,
    key: &str,
) -> Result<SendOutcome, SendError> {
    let (recipient, input, key) = (recipient.to_owned(), input.to_owned(), key.to_owned());
    transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                send_in_tx(
                    context,
                    tenant,
                    &principal,
                    delegation.as_ref(),
                    &draft(&recipient, &input, &key),
                )
                .await
            })
        },
    )
    .await
}

pub(in crate::messages::send) async fn administrative_conjunction(
    pool: &PgPool,
    tenant: TenantId,
    administrator: &Value,
    role: &GrantSubject,
    recipient: &str,
    input: &str,
) {
    let principal = GrantSubject::Human(
        administrator["principal_id"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap(),
    );
    let delegated = constraints(role);
    let before = counts(pool, tenant, role).await;
    let SendOutcome::Refused(SendRefusal::Authorization { record_id, .. }) = run(
        pool,
        tenant,
        role.clone(),
        None,
        recipient,
        input,
        "compose-answer",
    )
    .await
    .unwrap() else {
        panic!("actual role's Send/Handle never supplies TenantAdmin")
    };
    let denied:bool=sqlx::query_scalar("SELECT action='tenant_admin' AND decision='denied' FROM authorization_records WHERE record_id=$1")
        .bind(record_id).fetch_one(pool).await.unwrap();
    assert!(denied);
    assert!(
        matches!(
            run(
                pool,
                tenant,
                principal.clone(),
                Some(delegated.clone()),
                recipient,
                input,
                "compose-answer"
            )
            .await
            .unwrap(),
            SendOutcome::AdjudicatedRefusal {
                reason: SendRefusal::Authorization { .. },
                ..
            }
        ),
        "actual caller's expired own Send cannot borrow role Send or admin, even for a cached key"
    );
    // Previous delegated expiry control intentionally expired this caller's own
    // Send. Restore only this disposable fixture while selecting actual admin.
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '1 hour' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"message_send\"]'::jsonb")
        .bind(tenant.to_string()).bind(principal.id_string()).execute(&mut *fixture).await.unwrap();
    let admin_grant:String=sqlx::query_scalar("SELECT grant_id FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND status='active' AND actions @> '[\"tenant_admin\"]'::jsonb")
        .bind(tenant.to_string()).bind(principal.id_string()).fetch_one(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    expiry(
        pool,
        tenant,
        principal.clone(),
        delegated.clone(),
        role,
        (recipient, input),
        &admin_grant,
    )
    .await;
    assert_eq!(
        counts(pool, tenant, role).await,
        before,
        "expired admin adds no reply/quota while Send remains live"
    );
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '1 hour' WHERE tenant_id=$1 AND grant_id=$2")
        .bind(tenant.to_string()).bind(&admin_grant).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let cached = run(
        pool,
        tenant,
        principal.clone(),
        Some(delegated.clone()),
        recipient,
        input,
        "compose-answer",
    )
    .await
    .unwrap();
    let SendOutcome::Existing {
        administrative_ref: Some(admin_ref),
        at,
        ..
    } = cached
    else {
        panic!("current conjunction precedes existing-key metadata")
    };
    let current:bool=sqlx::query_scalar("SELECT action='tenant_admin' AND decision='allowed' AND actor=$2 AND decided_at=$3 FROM authorization_records WHERE record_id=$1")
        .bind(admin_ref).bind(actor_handle_for_subject(&principal).to_string()).bind(crate::db::encode_utc_timestamp(at).unwrap()).fetch_one(pool).await.unwrap();
    assert!(
        current,
        "cached content has actual fresh admin metadata, never cached permission"
    );
    direct_role(pool, tenant, role, recipient, input, &admin_grant).await;
    let (caller, delegation, recipient, input) = (
        principal.clone(),
        delegated.clone(),
        recipient.to_owned(),
        input.to_owned(),
    );
    let aborted:Result<(),SendError>=transact_with_error(pool,&[(tenant,GuardMode::Shared)],Limits::default(),move|context|Box::pin(async move{
        let SendOutcome::Inserted{message,at,authz_ref,administrative_ref:Some(admin_ref)}=
            send_in_tx(context,tenant,&caller,Some(&delegation),&draft(&recipient,&input,"adjudicated-rollback")).await? else { panic!("actual admin plus caller/source Send must provisionally insert") };
        let coherent:bool=sqlx::query_scalar("SELECT admin.action='tenant_admin' AND admin.decision='allowed' AND admin.actor=$4 AND admin.subject_id IS NULL AND admin.decided_at=$3 AND send.action='message_send' AND send.decision='allowed' AND send.actor=$4 AND send.subject_id=$5 AND send.decided_at=$3 FROM authorization_records admin JOIN authorization_records send ON send.record_id=$2 WHERE admin.record_id=$1")
            .bind(admin_ref).bind(authz_ref).bind(crate::db::encode_utc_timestamp(at)?).bind(actor_handle_for_subject(&caller).to_string()).bind(delegation.on_behalf_of.id_string()).fetch_one(context.connection(tenant,GuardMode::Shared)?).await?;
        assert!(coherent && UtcTimestamp::from(message.created_at)==at && message.sender_id==delegation.on_behalf_of.id_string());
        Err(SendError::Storage(sqlx::Error::Protocol("owned whole caller rollback".into())))
    })).await;
    assert!(matches!(aborted, Err(SendError::Storage(_))));
    assert_eq!(counts(pool, tenant, role).await, before);
    println!("adjudicated send witness: actual role lacks admin; delegated actual caller/admin plus own/source Send, common final audit/reply time and caller rollback; post-quota admin expiry with Send live denies; no original report/correction/host qualification");
}

async fn direct_role(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    recipient: &str,
    input: &str,
    grant: &str,
) {
    let (principal, recipient, input, grant) = (
        role.clone(),
        recipient.to_owned(),
        input.to_owned(),
        grant.to_owned(),
    );
    let aborted:Result<(),SendError>=transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context|Box::pin(async move{
        // Owned rollback-only explicit Role administrative grant; no live issuer claim.
        sqlx::query("INSERT INTO authority_grants (grant_id,boundary_id,tenant_id,issuer,subject_kind,subject_id,actions,selector,risk_ceiling,spend_limits,delegable,valid_from,expires_at,status) SELECT $1,boundary_id,tenant_id,issuer,'role',$2,'[\"tenant_admin\"]'::jsonb,selector,risk_ceiling,spend_limits,false,valid_from,expires_at,status FROM authority_grants WHERE tenant_id=$3 AND grant_id=$4")
            .bind(format!("grt_{}",uuid::Uuid::now_v7().simple())).bind(principal.id_string()).bind(tenant.to_string()).bind(grant).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
        let SendOutcome::Inserted{message,at,administrative_ref:Some(admin_ref),..}=
            send_in_tx(context,tenant,&principal,None,&draft(&recipient,&input,"adjudicated-direct-role")).await? else {panic!("actual role's own explicit admin and Send permit provisional send")};
        assert_eq!(message.sender_id,principal.id_string());
        let actor:bool=sqlx::query_scalar("SELECT actor=$2 AND subject_id IS NULL AND decided_at=$3 FROM authorization_records WHERE record_id=$1")
            .bind(admin_ref).bind(actor_handle_for_subject(&principal).to_string()).bind(crate::db::encode_utc_timestamp(at)?).fetch_one(context.connection(tenant,GuardMode::Shared)?).await?;
        assert!(actor);
        Err(SendError::Storage(sqlx::Error::Protocol("owned direct-role caller rollback".into())))
    })).await;
    assert!(matches!(aborted, Err(SendError::Storage(_))));
}

async fn expiry(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    delegation: DelegationConstraints,
    role: &GrantSubject,
    target: (&str, &str),
    grant: &str,
) {
    let (recipient, input) = target;
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '2 seconds' WHERE tenant_id=$1 AND grant_id=$2")
        .bind(tenant.to_string()).bind(grant).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let mut holder = crate::db::begin(pool).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE")
        .bind(tenant.to_string()).bind(role.id_string()).fetch_one(&mut *holder).await.unwrap();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let (pool_wait, recipient, input) = (pool.clone(), recipient.to_owned(), input.to_owned());
    let waiting = tokio::spawn(async move {
        transact_with_error(
            &pool_wait,
            &[(tenant, GuardMode::Shared)],
            Limits::default(),
            move |context| {
                Box::pin(async move {
                    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                        .fetch_one(context.connection(tenant, GuardMode::Shared)?)
                        .await?;
                    pid_tx.send(pid).unwrap();
                    send_in_tx(
                        context,
                        tenant,
                        &principal,
                        Some(&delegation),
                        &draft(&recipient, &input, "adjudicated-admin-expired"),
                    )
                    .await
                })
            },
        )
        .await
    });
    let waiter_pid = pid_rx.await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let blocked:bool=sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%usage_quotas%')")
            .bind(holder_pid).bind(waiter_pid).fetch_one(pool).await.unwrap();
        if blocked {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "actual adjudicated sender must block on quota"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    loop {
        let expired:bool=sqlx::query_scalar("SELECT clock_timestamp()>=expires_at FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2")
            .bind(tenant.to_string()).bind(grant).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "actual administrative grant must expire"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let outcome = waiting.await.unwrap().unwrap();
    let SendOutcome::Refused(SendRefusal::Authorization { record_id, .. }) = outcome else {
        panic!("admin expiry after actual quota wait must deny despite live Send: {outcome:?}")
    };
    let fresh:bool=sqlx::query_scalar("SELECT a.action='tenant_admin' AND a.decision='denied' AND a.decided_at>=g.expires_at FROM authorization_records a JOIN authority_grants g ON g.grant_id=$2 WHERE a.record_id=$1")
        .bind(record_id).bind(grant).fetch_one(pool).await.unwrap();
    assert!(
        fresh,
        "actual final administrative denial uses advancing time"
    );
    println!("adjudicated admin quota wait witness: holder={holder_pid} waiter={waiter_pid}; admin expired while caller/source Send stayed live");
}
