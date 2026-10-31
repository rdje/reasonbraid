//! Actual current permission conjunction, not original completion or issuer proof.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::messages::SendRefusal;
use sqlx::PgPool;
use std::time::{Duration, Instant};

fn draft<'a>(recipient: &'a str, input: &'a str, key: &'a str) -> Draft<'a> {
    Draft {
        recipient_role: recipient,
        kind: "reply",
        body: "  coherent role é🦀\nanswer  ",
        reply_to: Some(input),
        idempotency_key: key,
        expires_in_seconds: None,
    }
}

async fn run(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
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
                    &draft(&recipient, &input, &key),
                )
                .await
            })
        },
    )
    .await
}

async fn counts(pool: &PgPool, tenant: TenantId, sender: &str) -> (i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM role_messages WHERE tenant_id=$1 AND sender_id=$2),(SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=$1 AND q.scope_kind='sender' AND q.scope_id=$2)")
        .bind(tenant.to_string()).bind(sender).fetch_one(pool).await.unwrap()
}

pub(in crate::messages::send) async fn coherent_role_send(
    pool: &PgPool,
    tenant: TenantId,
    principal: &GrantSubject,
    recipient: &str,
    input: &str,
    human: &str,
    transport: (&reqwest::Client, &str),
) {
    let sender = principal.id_string();
    let before = counts(pool, tenant, &sender).await;
    for key in ["handling-answer", "compose-answer"] {
        let SendOutcome::Refused(SendRefusal::Authorization { record_id, .. }) =
            run(pool, tenant, principal.clone(), recipient, input, key)
                .await
                .unwrap()
        else {
            panic!("default MessageSend must not borrow absent explicit MessageHandle, including cached key")
        };
        let actual:bool=sqlx::query_scalar("SELECT action='message_handle' AND decision='denied' AND subject_id IS NULL FROM authorization_records WHERE tenant_id=$1 AND record_id=$2")
            .bind(tenant.to_string()).bind(record_id).fetch_one(pool).await.unwrap();
        assert!(actual);
    }
    assert_eq!(counts(pool, tenant, &sender).await, before);
    // Owned explicit boundary/grant configuration, not legitimate live issuance.
    let grant = format!("grt_{}", uuid::Uuid::now_v7().simple());
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    sqlx::query("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || '[\"message_handle\"]'::jsonb WHERE tenant_id=$1 AND status='active'")
        .bind(tenant.to_string()).execute(&mut *fixture).await.unwrap();
    let changed=sqlx::query("INSERT INTO authority_grants (grant_id,boundary_id,tenant_id,issuer,subject_kind,subject_id,actions,selector,risk_ceiling,spend_limits,delegable,valid_from,expires_at,status) SELECT $1,boundary_id,tenant_id,issuer,subject_kind,subject_id,'[\"message_handle\"]'::jsonb,selector,risk_ceiling,spend_limits,false,valid_from,expires_at,status FROM authority_grants WHERE tenant_id=$2 AND subject_kind='role' AND subject_id=$3 AND status='active' AND actions @> '[\"message_send\"]'::jsonb LIMIT 1")
        .bind(&grant).bind(tenant.to_string()).bind(&sender).execute(&mut *fixture).await.unwrap();
    assert_eq!(changed.rows_affected(), 1);
    fixture.commit().await.unwrap();

    let aborted: Result<(), SendError> = {
        let principal = principal.clone();
        let recipient = recipient.to_owned();
        let input = input.to_owned();
        transact_with_error(
            pool,
            &[(tenant, GuardMode::Shared)],
            Limits::default(),
            move |context| {
                Box::pin(async move {
                    assert!(matches!(
                        send_in_tx(
                            context,
                            tenant,
                            &principal,
                            &draft(&recipient, &input, "handling-answer")
                        )
                        .await?,
                        SendOutcome::Inserted { .. }
                    ));
                    Err(GuardError::ScopeMismatch.into())
                })
            },
        )
        .await
    };
    assert!(aborted.is_err());
    assert_eq!(
        counts(pool, tenant, &sender).await,
        before,
        "rollback includes conjunctive audits/reply/quota"
    );
    let SendOutcome::Inserted { message, .. } = run(
        pool,
        tenant,
        principal.clone(),
        recipient,
        input,
        "handling-answer",
    )
    .await
    .unwrap() else {
        panic!("both independent explicit permissions allow")
    };
    assert_eq!(message.sender_id, sender);
    assert!(message.answers(
        &draft(recipient, input, "handling-answer"),
        crate::messages::DEFAULT_TTL_SECONDS
    ));
    let actor = actor_handle_for_subject(principal).to_string();
    let actions:Vec<String>=sqlx::query_scalar("SELECT a.action FROM authorization_records a JOIN role_messages m ON m.tenant_id=a.tenant_id AND m.created_at=a.decided_at WHERE a.tenant_id=$1 AND a.actor=$2 AND a.subject_id IS NULL AND a.decision='allowed' AND m.message_id=$3 ORDER BY a.action")
        .bind(tenant.to_string()).bind(&actor).bind(&message.message_id).fetch_all(pool).await.unwrap();
    assert_eq!(
        actions,
        vec!["message_handle", "message_send"],
        "both actual permission decisions use EXACT inserted message instant"
    );
    let committed = (before.0 + 1, before.1 + 1);
    assert_eq!(counts(pool, tenant, &sender).await, committed);
    let SendOutcome::Existing {
        message: replay, ..
    } = run(
        pool,
        tenant,
        principal.clone(),
        recipient,
        input,
        "handling-answer",
    )
    .await
    .unwrap()
    else {
        panic!("current authorized exact key lookup")
    };
    assert_eq!(replay.message_id, message.message_id);
    assert_eq!(
        counts(pool, tenant, &sender).await,
        committed,
        "current conjunction replay consumes no extra quota"
    );

    assert!(matches!(
        run(
            pool,
            tenant,
            GrantSubject::Human(human.parse().unwrap()),
            recipient,
            input,
            "handling-human"
        )
        .await,
        Err(SendError::Handling(Error::NotLocalRole))
    ));
    let originals = crate::mailbox::settlement::report::publication::tests::original_gates(
        pool, tenant, principal, recipient, transport,
    )
    .await;
    expire_handle_across_quota(
        pool,
        tenant,
        principal.clone(),
        (recipient, input),
        &grant,
        &sender,
    )
    .await;
    assert_eq!(counts(pool, tenant, &sender).await, committed);
    crate::mailbox::settlement::report::completion::tests::terminal_flow(
        pool, tenant, principal, recipient, transport, &originals,
    )
    .await;
    println!("handling conjunction witness: actual role/scope, cached-key Handle denial, explicit fixture permissions, same final audit/message instant, rollback/commit/replay, post-quota Handle expiry while Send remains live");
}

async fn expire_handle_across_quota(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    target: (&str, &str),
    grant: &str,
    sender: &str,
) {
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
        .bind(tenant.to_string()).bind(sender).fetch_one(&mut *holder).await.unwrap();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let (waiting_pool, recipient, input) = (pool.clone(), target.0.to_owned(), target.1.to_owned());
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
                    send_in_tx(
                        context,
                        tenant,
                        &principal,
                        &draft(&recipient, &input, "handling-expired"),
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
            "actual role send must wait on sender quota"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    loop {
        let expired:bool=sqlx::query_scalar("SELECT clock_timestamp()>=expires_at FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2")
            .bind(tenant.to_string()).bind(grant).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(Instant::now() < deadline, "owned Handle grant must expire");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let outcome = waiting.await.unwrap().unwrap();
    let SendOutcome::Refused(SendRefusal::Authorization { record_id, .. }) = outcome else {
        panic!("Handle expiry across quota wait must deny despite live Send: {outcome:?}")
    };
    let fresh:bool=sqlx::query_scalar("SELECT a.action='message_handle' AND a.decision='denied' AND a.decided_at>=g.expires_at AND EXISTS(SELECT 1 FROM authority_grants s WHERE s.tenant_id=a.tenant_id AND s.subject_kind='role' AND s.subject_id=$4 AND s.status='active' AND s.actions @> '[\"message_send\"]'::jsonb AND s.valid_from<=a.decided_at AND a.decided_at<s.expires_at) FROM authorization_records a JOIN authority_grants g ON g.tenant_id=a.tenant_id WHERE a.tenant_id=$1 AND a.record_id=$2 AND g.grant_id=$3")
        .bind(tenant.to_string()).bind(record_id).bind(grant).bind(sender).fetch_one(pool).await.unwrap();
    assert!(
        fresh,
        "final Handle denies at advancing time while actual Send remains valid"
    );
    println!("handling quota wait witness: holder={holder_pid} waiter={waiter_pid}; expired Handle/live Send deny at one fresh instant");
}
