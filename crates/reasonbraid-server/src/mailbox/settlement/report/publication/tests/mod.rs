//! Actual role/source/transaction controls, not node/lease/host qualification.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::mailbox::{
    pending::{reserve_in_tx, ExposureOutcome, PendingOutcome},
    reservation::{Request, Stored as Command},
};
use reasonbraid_core::{
    actor_handle_for_subject, MailboxBody, MailboxCommandId, MailboxMessageRef, MailboxUsage,
    NodeId, ProviderAttemptId,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::time::{Duration, Instant};

fn amount(n: u64) -> Value {
    json!({"calls":n,"input_tokens":n,"output_tokens":n,"wall_clock_seconds":n})
}
pub(in crate::mailbox::settlement::report) async fn source(
    transport: (&reqwest::Client, &str),
    sender: &str,
    recipient: &str,
    key: &str,
) -> MailboxMessageRef {
    let response=transport.0.post(format!("{}/v1/messages",transport.1)).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":recipient,"kind":"question","body":"original gated input é🦀","idempotency_key":key})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    MailboxMessageRef::new(body["message_id"].as_str().unwrap()).unwrap()
}
pub(in crate::mailbox::settlement::report) async fn configure(
    pool: &PgPool,
    tenant: TenantId,
    role: &str,
    version: i64,
    audit: &str,
    short: bool,
) {
    let limit = version.max(2);
    let mut tx = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut tx, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_policy_versions (tenant_id,recipient_role,policy_version,enabled,total_dimensions,per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at) VALUES($1,$2,$3,true,$4,$5,$5,1,$8,clock_timestamp()-interval '1 hour',clock_timestamp()+CASE WHEN $7 THEN interval '2 seconds' ELSE interval '1 hour' END,$6,clock_timestamp())")
        .bind(tenant.to_string()).bind(role).bind(version).bind(amount(u64::try_from(limit).unwrap())).bind(amount(1)).bind(audit).bind(short).bind(limit).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO mailbox_allocations VALUES($1,$2,$3,clock_timestamp(),clock_timestamp()) ON CONFLICT(tenant_id,recipient_role) DO UPDATE SET policy_version=EXCLUDED.policy_version,updated_at=EXCLUDED.updated_at")
        .bind(tenant.to_string()).bind(role).bind(version).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
}
pub(in crate::mailbox::settlement::report) async fn offer(
    pool: &PgPool,
    tenant: TenantId,
    principal: &GrantSubject,
    input: &MailboxMessageRef,
) -> Command {
    let request = Request {
        tenant,
        recipient: principal.id_string().parse().unwrap(),
        input,
        command: MailboxCommandId::new(),
        node: NodeId::new(),
        lease_epoch: 1,
        not_after: Utc::now() + chrono::Duration::minutes(1),
    };
    let mut tx = crate::db::begin(pool).await.unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &request).await.unwrap() else {
        panic!("actual fresh original admission")
    };
    let ExposureOutcome::Exposed(offered) = private.expose().await.unwrap() else {
        panic!("actual conservative exposure before original window ends")
    };
    tx.commit().await.unwrap();
    offered.original
}
pub(in crate::mailbox::settlement::report) fn report(original: &Command) -> MailboxReport {
    MailboxReport {
        command_id: original.command_id.parse().unwrap(),
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new("  exact original gated answer é🦀\n  ").unwrap(),
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: None,
            output_tokens: Some(1),
            wall_clock_seconds: Some(1),
        }),
    }
}
pub(in crate::mailbox::settlement::report) fn scope(original: &Command) -> Scope {
    Scope {
        tenant: original.tenant_id.parse().unwrap(),
        node: original.node_id.parse().unwrap(),
    }
}

pub(crate) async fn original_gates(
    pool: &PgPool,
    tenant: TenantId,
    principal: &GrantSubject,
    peer: &str,
    transport: (&reqwest::Client, &str),
) -> [Command; 2] {
    let role = principal.id_string();
    let first = source(transport, peer, &role, "original-publication-first").await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(peer.parse().unwrap())).to_string();
    let audit:String=sqlx::query_scalar("SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND actor=$2 AND action='message_send' AND decision='allowed' ORDER BY decided_at DESC LIMIT 1")
        .bind(tenant.to_string()).bind(actor).fetch_one(pool).await.unwrap();
    // Owned policy/allocation DATA fixture, not legitimate administrative issuance.
    configure(pool, tenant, &role, 1, &audit, false).await;
    let original = offer(pool, tenant, principal, &first).await;
    let original_report = report(&original);
    let (pool_read, caller, original_copy, report_copy) = (
        pool.clone(),
        principal.clone(),
        original.clone(),
        original_report.clone(),
    );
    let positive:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Shared)],Limits::default(),move|context| Box::pin(async move {
        let Outcome::Published(published)=publish_in_tx(context,&caller,&scope(&original_copy),&report_copy).await? else {panic!("current actual original source and permissions permit provisional reply")};
        let correct:bool=sqlx::query_scalar("SELECT a.action='message_send' AND a.decision='allowed' AND a.actor=$4 AND a.subject_id IS NULL AND a.decided_at=reply.created_at AND input.acknowledged_at=reply.created_at AND reply.reply_to=input.message_id AND reply.sender_id=input.recipient_role AND reply.recipient_role=input.sender_id FROM authorization_records a JOIN role_messages reply ON reply.tenant_id=a.tenant_id AND reply.message_id=$3 JOIN role_messages input ON input.tenant_id=a.tenant_id AND input.message_id=$5 WHERE a.tenant_id=$1 AND a.record_id=$2")
            .bind(tenant.to_string()).bind(published.authz_ref.to_string()).bind(&published.message.message_id).bind(actor_handle_for_subject(&caller).to_string()).bind(&original_copy.input_message_id)
            .fetch_one(context.connection(tenant,GuardMode::Shared)?).await?;
        assert!(correct,"actual selected send audit and ACK share fresh source/permission instant");
        let MailboxOutcome::Answer {body}=&report_copy.outcome else {unreachable!()};assert_eq!(published.message.body,body.as_str());
        let outside:bool=sqlx::query_scalar("SELECT acknowledged_at IS NULL AND NOT EXISTS(SELECT 1 FROM role_messages reply WHERE reply.tenant_id=input.tenant_id AND reply.reply_to=input.message_id) FROM role_messages input WHERE tenant_id=$1 AND message_id=$2")
            .bind(tenant.to_string()).bind(&original_copy.input_message_id).fetch_one(&pool_read).await?;
        assert!(outside,"caller has committed no provisional publication/ACK");
        Err(Error::RollbackRequired)
    })).await;
    assert!(matches!(positive, Err(Error::RollbackRequired)));
    for manual_ack in [true, false] {
        let (caller, original, report) =
            (principal.clone(), original.clone(), original_report.clone());
        let result:Result<(),Error>=transact_with_error(pool,&[(tenant,GuardMode::Shared)],Limits::default(),move|context| Box::pin(async move {
            let tx=context.transaction(tenant,GuardMode::Shared)?;
            let locked=lock_original_in_tx(tx,&scope(&original),report.command_id).await?.unwrap();drop(locked);
            if manual_ack {sqlx::query("UPDATE role_messages SET acknowledged_at=clock_timestamp() WHERE tenant_id=$1 AND message_id=$2").bind(tenant.to_string()).bind(&original.input_message_id).execute(context.connection(tenant,GuardMode::Shared)?).await?;}
            else {sqlx::query("UPDATE role_messages SET body='changed source body' WHERE tenant_id=$1 AND message_id=$2").bind(tenant.to_string()).bind(&original.input_message_id).execute(context.connection(tenant,GuardMode::Shared)?).await?;}
            let expected=if manual_ack {MailboxNoReplyReason::InputAcknowledged} else {MailboxNoReplyReason::ReplyRefused};
            assert!(matches!(publish_in_tx(context,&caller,&scope(&original),&report).await?,Outcome::Refused(reason) if reason==expected));
            Err(Error::RollbackRequired)
        })).await;
        assert!(matches!(result, Err(Error::RollbackRequired)));
    }
    let second = source(transport, peer, &role, "original-publication-policy-wait").await;
    configure(pool, tenant, &role, 2, &audit, true).await;
    let expiring = offer(pool, tenant, principal, &second).await;
    policy_wait(pool, tenant, principal.clone(), expiring.clone()).await;
    println!("original publication witness: provided actual role, derived exact reply/key/body, real source hash/manual ACK gates, current audit/quota/ACK caller rollback, policy expiry after actual quota wait");
    [original, expiring]
}

async fn policy_wait(pool: &PgPool, tenant: TenantId, principal: GrantSubject, original: Command) {
    let role = principal.id_string();
    let original_report = report(&original);
    let mut holder = crate::db::begin(pool).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE").bind(tenant.to_string()).bind(&role).fetch_one(&mut *holder).await.unwrap();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let waiting_pool = pool.clone();
    let waiting = tokio::spawn(async move {
        transact_with_error(
            &waiting_pool,
            &[(tenant, GuardMode::Shared)],
            Limits::default(),
            move |context| {
                Box::pin(async move {
                    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                        .fetch_one(context.connection(tenant, GuardMode::Shared)?)
                        .await?;
                    pid_tx.send(pid).unwrap();
                    publish_in_tx(context, &principal, &scope(&original), &original_report).await
                })
            },
        )
        .await
    });
    let waiter_pid = pid_rx.await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        let blocked:bool=sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%usage_quotas%')").bind(holder_pid).bind(waiter_pid).fetch_one(pool).await.unwrap();
        if blocked {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "original publication must actually wait for quota"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    loop {
        let expired:bool=sqlx::query_scalar("SELECT clock_timestamp()>=expires_at FROM mailbox_policy_versions WHERE tenant_id=$1 AND recipient_role=$2 AND policy_version=2").bind(tenant.to_string()).bind(&role).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "original policy must expire during actual quota wait"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let outcome = waiting.await.unwrap().unwrap();
    assert!(
        matches!(
            outcome,
            Outcome::Refused(MailboxNoReplyReason::PolicyChanged)
        ),
        "post-wait source/policy clock must refuse: {outcome:?}"
    );
    println!("original policy wait witness: holder={holder_pid} waiter={waiter_pid}; policy/root expired while role permissions remain live; no reply/ACK");
}
