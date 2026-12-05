//! Focused actual delegated send composition, not legitimate grant issuance.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::messages::SendRefusal;
use reasonbraid_core::TargetSelector;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::time::{Duration, Instant};

fn delegation(role: &str) -> DelegationConstraints {
    DelegationConstraints {
        on_behalf_of: GrantSubject::Role(role.parse().unwrap()),
        purpose: Some("Explicit saved-answer publication".into()),
        scope: TargetSelector::TenantWide,
    }
}

fn draft<'a>(recipient: &'a str, input: &'a str, key: &'a str) -> Draft<'a> {
    Draft {
        recipient_role: recipient,
        kind: "reply",
        body: "  delegated é🦀\nanswer  ",
        reply_to: Some(input),
        idempotency_key: key,
        expires_in_seconds: None,
    }
}

async fn run(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    constraints: DelegationConstraints,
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
                    &constraints,
                    &draft(&recipient, &input, &key),
                )
                .await
            })
        },
    )
    .await
}

async fn counts(pool: &PgPool, tenant: TenantId, sender: &str) -> (i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM role_messages WHERE tenant_id=$1 AND sender_id=$2), (SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=$1 AND q.scope_kind='sender' AND q.scope_id=$2)")
        .bind(tenant.to_string()).bind(sender).fetch_one(pool).await.unwrap()
}

pub(in crate::messages::send) async fn actor_preserving_send(
    pool: &PgPool,
    tenant: TenantId,
    administrator: &Value,
    sender: &str,
    recipient: &str,
    input: &str,
    transport: (&reqwest::Client, &str),
) {
    let (client, base) = transport;
    let human = administrator["principal_id"].as_str().unwrap();
    let principal = GrantSubject::Human(human.parse().unwrap());
    let constraints = delegation(sender);
    let before = counts(pool, tenant, sender).await;
    // Bootstrap humans already hold explicit MessageSend. Attenuate ONLY this
    // disposable fixture under its actual exclusive guard before asserting the
    // no-own-send premise; TenantAdmin remains available independently.
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let changed = sqlx::query("UPDATE authority_grants SET actions=actions-'message_send' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND actions @> '[\"message_send\"]'::jsonb")
        .bind(tenant.to_string()).bind(human).execute(&mut *fixture).await.unwrap();
    assert!(
        changed.rows_affected() > 0,
        "actual bootstrap human carries explicit MessageSend"
    );
    fixture.commit().await.unwrap();
    // TenantAdmin alone cannot borrow the represented role's send authority,
    // including when that role's key already holds committed message content.
    for key in ["delegated-answer", "compose-answer"] {
        let outcome = run(
            pool,
            tenant,
            principal.clone(),
            constraints.clone(),
            recipient,
            input,
            key,
        )
        .await
        .unwrap();
        let SendOutcome::Refused(SendRefusal::Authorization { reason, .. }) = outcome else {
            panic!("actual caller without own MessageSend must deny, even cached key: {outcome:?}")
        };
        assert!(reason.contains("caller's own authority failed"), "{reason}");
    }
    assert_eq!(counts(pool, tenant, sender).await, before);

    // Owned disposable-fixture grant under the real enrollment boundary, copied
    // through its stored columns. This is not a production issuer/mandate API.
    let grant = format!("grt_{}", uuid::Uuid::now_v7().simple());
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let inserted = sqlx::query("INSERT INTO authority_grants (grant_id,boundary_id,tenant_id,issuer,subject_kind,subject_id,actions,selector,risk_ceiling,spend_limits,delegable,valid_from,expires_at,status) SELECT $1,boundary_id,tenant_id,$2,'human',$2,'[\"message_send\"]'::jsonb,selector,risk_ceiling,spend_limits,false,valid_from,expires_at,status FROM authority_grants WHERE tenant_id=$3 AND subject_kind='role' AND subject_id=$4 AND status='active' AND actions @> '[\"message_send\"]'::jsonb LIMIT 1")
        .bind(&grant).bind(human).bind(tenant.to_string()).bind(sender).execute(&mut *fixture).await.unwrap();
    assert_eq!(inserted.rows_affected(), 1);
    fixture.commit().await.unwrap();

    let aborted: Result<(), SendError> = {
        let principal = principal.clone();
        let constraints = constraints.clone();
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
                            &constraints,
                            &draft(&recipient, &input, "delegated-answer")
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
    assert!(matches!(
        aborted,
        Err(SendError::Delegation(Error::Guard(
            GuardError::ScopeMismatch
        )))
    ));
    assert_eq!(
        counts(pool, tenant, sender).await,
        before,
        "caller rollback includes delegated quota and reply"
    );
    let SendOutcome::Inserted { message, .. } = run(
        pool,
        tenant,
        principal.clone(),
        constraints.clone(),
        recipient,
        input,
        "delegated-answer",
    )
    .await
    .unwrap() else {
        panic!("both actual permissions admit role send")
    };
    assert_eq!(message.sender_id, sender);
    assert!(message.answers(
        &draft(recipient, input, "delegated-answer"),
        crate::messages::DEFAULT_TTL_SECONDS
    ));
    let committed = (before.0 + 1, before.1 + 1);
    assert_eq!(counts(pool, tenant, sender).await, committed);
    let actor = actor_handle_for_subject(&principal).to_string();
    let source_grant:String = sqlx::query_scalar("SELECT grant_id FROM authority_grants WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 AND status='active' AND actions @> '[\"message_send\"]'::jsonb LIMIT 1")
        .bind(tenant.to_string()).bind(sender).fetch_one(pool).await.unwrap();
    let audits:i64 = sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1 AND actor=$2 AND subject_kind='role' AND subject_id=$3 AND action='message_send' AND decision='allowed' AND grant_id=$4")
        .bind(tenant.to_string()).bind(&actor).bind(sender).bind(&source_grant).fetch_one(pool).await.unwrap();
    assert_eq!(
        audits, 2,
        "current pre-lookup and post-wait admissions retain caller actor/source grant"
    );
    let SendOutcome::Existing {
        message: replay, ..
    } = run(
        pool,
        tenant,
        principal.clone(),
        constraints.clone(),
        recipient,
        input,
        "delegated-answer",
    )
    .await
    .unwrap()
    else {
        panic!("authorized role replay")
    };
    assert_eq!(replay.message_id, message.message_id);
    assert_eq!(
        counts(pool, tenant, sender).await,
        committed,
        "replay consumes no sender quota"
    );

    // Source revocation cannot borrow the caller's now-valid permission. These
    // fixture changes and their denied audit roll back on the SAME real context.
    let denied_source: Result<(), SendError> = {
        let principal = principal.clone();
        let constraints = constraints.clone();
        let sender = sender.to_owned();
        let recipient = recipient.to_owned();
        let input = input.to_owned();
        transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context| Box::pin(async move {
            sqlx::query("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2")
                .bind(tenant.to_string()).bind(&sender).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
            assert!(matches!(send_in_tx(context,tenant,&principal,&constraints,&draft(&recipient,&input,"delegated-answer")).await?, SendOutcome::Refused(SendRefusal::Authorization { .. })));
            Err(GuardError::ScopeMismatch.into())
        })).await
    };
    assert!(matches!(
        denied_source,
        Err(SendError::Delegation(Error::Guard(
            GuardError::ScopeMismatch
        )))
    ));

    let foreign = super::super::tests::enroll(
        client,
        base,
        json!({"kind":"human","name":"delegated-foreign"}),
    )
    .await;
    let foreign_role = super::super::tests::enroll(
        client,
        base,
        json!({"kind":"role","name":"delegated-foreign-role","tenant_id":foreign["tenant_id"]}),
    )
    .await;
    let foreign_role = foreign_role["principal_id"].as_str().unwrap();
    // Actual foreign caller enrollment requires its own retained guard before
    // any authority is evaluated; same-tenant target alone is insufficient.
    assert!(matches!(
        run(
            pool,
            tenant,
            GrantSubject::Role(foreign_role.parse().unwrap()),
            constraints.clone(),
            recipient,
            input,
            "delegated-scope"
        )
        .await,
        Err(SendError::Delegation(Error::Guard(
            GuardError::ScopeMismatch
        )))
    ));
    let foreign_tenant: TenantId = foreign["tenant_id"].as_str().unwrap().parse().unwrap();
    let not_local: Result<SendOutcome, SendError> = {
        let principal = principal.clone();
        let constraints = delegation(foreign_role);
        let recipient = recipient.to_owned();
        let input = input.to_owned();
        transact_with_error(
            pool,
            &[
                (tenant, GuardMode::Shared),
                (foreign_tenant, GuardMode::Shared),
            ],
            Limits::default(),
            move |context| {
                Box::pin(async move {
                    send_in_tx(
                        context,
                        tenant,
                        &principal,
                        &constraints,
                        &draft(&recipient, &input, "delegated-source-scope"),
                    )
                    .await
                })
            },
        )
        .await
    };
    assert!(matches!(
        not_local,
        Err(SendError::Delegation(Error::SourceNotLocalRole))
    ));

    let retired: Result<(), SendError> = {
        let principal = principal.clone();
        let constraints = constraints.clone();
        let sender = sender.to_owned();
        let recipient = recipient.to_owned();
        let input = input.to_owned();
        transact_with_error(pool,&[(tenant,GuardMode::Exclusive)],Limits::default(),move|context| Box::pin(async move {
            let at=context.database_now_utc().await?;
            let command=CommandAuthz { actor:actor_handle_for_subject(&principal), principal:principal.clone(), delegation:None, action:GrantAction::TenantAdmin, target:ResourceTarget::Tenant { tenant_id:tenant } };
            let authority::AuthorizationOutcome::Allowed { record_id:record,.. } = authority::authorize_in_tx(context.connection(tenant,GuardMode::Exclusive)?,&command,at).await? else {panic!("actual retirement fixture administrator")};
            sqlx::query("INSERT INTO role_retirements(role_id,tenant_id,retired_at,reason,record_id) VALUES($1,$2,clock_timestamp(),'Owned rollback-only delegated source retirement',$3)")
                .bind(&sender).bind(tenant.to_string()).bind(record).execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
            assert!(matches!(send_in_tx(context,tenant,&principal,&constraints,&draft(&recipient,&input,"delegated-answer")).await,Err(SendError::Delegation(Error::Retired(role))) if role.to_string()==sender));
            Err(GuardError::ScopeMismatch.into())
        })).await
    };
    assert!(matches!(
        retired,
        Err(SendError::Delegation(Error::Guard(
            GuardError::ScopeMismatch
        )))
    ));

    expiry_after_quota_wait(
        pool,
        tenant,
        principal,
        constraints,
        (recipient, input),
        &grant,
        sender,
    )
    .await;
    assert_eq!(
        counts(pool, tenant, sender).await,
        committed,
        "scope, retirement, source and post-wait caller refusals add no send/quota"
    );
    println!("delegated send witness: caller owns authority and actor; role owns sender/source/quota; cached-key denial, rollback/commit/replay, source revocation, actual foreign scope and retirement checked");
}

async fn expiry_after_quota_wait(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    constraints: DelegationConstraints,
    target: (&str, &str),
    grant: &str,
    sender: &str,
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
        .bind(tenant.to_string()).bind(sender).fetch_one(&mut *holder).await.unwrap();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let (pool_wait, recipient, input) = (pool.clone(), recipient.to_owned(), input.to_owned());
    let actor = actor_handle_for_subject(&principal).to_string();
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
                        &constraints,
                        &draft(&recipient, &input, "delegated-expired"),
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
            "delegated sender quota must actually block"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    loop {
        let expired:bool=sqlx::query_scalar("SELECT clock_timestamp()>=expires_at FROM authority_grants WHERE tenant_id=$1 AND grant_id=$2")
            .bind(tenant.to_string()).bind(grant).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(Instant::now() < deadline, "owned caller grant must expire");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let outcome = waiting.await.unwrap().unwrap();
    let SendOutcome::Refused(SendRefusal::Authorization { record_id, reason }) = outcome else {
        panic!("caller expiry after actual quota wait must deny: {outcome:?}")
    };
    assert!(reason.contains("caller's own authority failed"));
    let fresh:bool=sqlx::query_scalar("SELECT a.decided_at>=g.expires_at AND a.actor=$3 AND a.subject_kind='role' AND a.decision='denied' FROM authorization_records a JOIN authority_grants g ON g.tenant_id=a.tenant_id WHERE a.tenant_id=$1 AND a.record_id=$2 AND g.grant_id=$4")
        .bind(tenant.to_string()).bind(record_id).bind(actor).bind(grant).fetch_one(pool).await.unwrap();
    assert!(
        fresh,
        "post-wait denial retains actual actor and advancing clock"
    );
    println!("delegated quota wait witness: holder={holder_pid} waiter={waiter_pid}; caller grant expired before fresh denial; no reply/quota use");
}
