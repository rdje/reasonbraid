//! Actual enrolled principal/grant evaluation on the retained guarded tx.
//! Grant-window changes below are owned test configuration, never live issuance.

use super::*;
use crate::authority::transaction::{acquire_in_tx, transact_with_error, Limits};
use crate::mailbox::reservation::Stored as Original;
use reasonbraid_core::MailboxReport;
use sqlx::PgPool;
use std::time::{Duration, Instant};

async fn run(
    pool: &PgPool,
    tenant: TenantId,
    principal: GrantSubject,
    event: EventId,
) -> Result<Outcome, Error> {
    transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                assert!(matches!(
                    context.transaction(TenantId::new(), GuardMode::Shared),
                    Err(GuardError::ScopeMismatch)
                ));
                assert!(matches!(
                    context.transaction(tenant, GuardMode::Exclusive),
                    Err(GuardError::ScopeMismatch)
                ));
                let reason = AdministrativeReason::new(
                    "Inspect original saved answer for guarded adjudication",
                )
                .unwrap();
                admit_in_tx(
                    context,
                    &Request {
                        tenant,
                        principal: &principal,
                        event,
                        reason: &reason,
                    },
                )
                .await
            })
        },
    )
    .await
}

async fn audit_count(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM authorization_records WHERE tenant_id=$1 AND action='tenant_admin'",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
    .unwrap()
}

pub(in crate::mailbox) async fn actual_admission(
    pool: &PgPool,
    original: &Original,
    event: EventId,
    administrator: &GrantSubject,
    report: &MailboxReport,
) {
    let tenant = original.tenant_id.parse().unwrap();
    let Outcome::Admitted(admitted) = run(pool, tenant, administrator.clone(), event)
        .await
        .unwrap()
    else {
        panic!("actual enrolled administrator admits")
    };
    let MailboxOutcome::Answer { body } = &report.outcome else {
        panic!("saved answer fixture")
    };
    assert_eq!(&admitted.saved_answer, body);
    assert_eq!(admitted.command_id, original.command_id);
    let allowed:bool=sqlx::query_scalar("SELECT action='tenant_admin' AND decision='allowed' AND target_kind='tenant' AND target_tenant=$1 FROM authorization_records WHERE tenant_id=$1 AND record_id=$2")
        .bind(&original.tenant_id).bind(&admitted.record_id).fetch_one(pool).await.unwrap();
    assert!(allowed);
    let role = GrantSubject::Role(original.recipient_role.parse().unwrap());
    let Outcome::Denied { record_id, .. } = run(pool, tenant, role, event).await.unwrap() else {
        panic!("handling grant is not tenant administration")
    };
    let denied:bool = sqlx::query_scalar("SELECT decision='denied' AND NOT EXISTS(SELECT 1 FROM administrative_effects e WHERE e.record_id=a.record_id) FROM authorization_records a WHERE a.tenant_id=$1 AND a.record_id=$2")
        .bind(&original.tenant_id).bind(record_id).fetch_one(pool).await.unwrap();
    assert!(denied);
    let missing = EventId::new();
    let Outcome::Refused {
        record_id,
        reason: Refusal::NotFound,
    } = run(pool, tenant, administrator.clone(), missing)
        .await
        .unwrap()
    else {
        panic!("allowed missing target records a refusal")
    };
    let effect: (serde_json::Value, serde_json::Value) = sqlx::query_as(
        "SELECT operation,outcome FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(record_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        effect.0,
        serde_json::json!({"kind":"mailbox_saved_answer_adjudicate","report_event_id":missing})
    );
    assert_eq!(effect.1["kind"], "refused");
    assert_eq!(effect.1["code"], "not_found");
    let before = audit_count(pool, &original.tenant_id).await;
    let principal = administrator.clone();
    let aborted: Result<(), Error> = transact_with_error(
        pool,
        &[(tenant, GuardMode::Shared)],
        Limits::default(),
        move |context| {
            Box::pin(async move {
                let reason = AdministrativeReason::new("Owned caller rollback").unwrap();
                assert!(matches!(
                    admit_in_tx(
                        context,
                        &Request {
                            tenant,
                            principal: &principal,
                            event,
                            reason: &reason
                        }
                    )
                    .await?,
                    Outcome::Admitted(_)
                ));
                Err(Error::Transaction(GuardError::ScopeMismatch))
            })
        },
    )
    .await;
    assert!(matches!(
        aborted,
        Err(Error::Transaction(GuardError::ScopeMismatch))
    ));
    assert_eq!(
        audit_count(pool, &original.tenant_id).await,
        before,
        "caller rollback includes admission audit"
    );
    // Owned uncommitted retirement DATA under the actual exclusive scope. The
    // production admission must read it, then the caller rolls the fixture back.
    let retired_role: AgentRoleId = original.recipient_role.parse().unwrap();
    let retirement_audit = admitted.record_id.clone();
    let retirement: Result<(), Error> = transact_with_error(pool, &[(tenant,GuardMode::Exclusive)], Limits::default(), move |context| {
        Box::pin(async move {
            sqlx::query("INSERT INTO role_retirements (role_id,tenant_id,retired_at,reason,record_id) VALUES($1,$2,clock_timestamp(),'Owned rollback-only retirement fixture',$3)")
                .bind(retired_role.to_string()).bind(tenant.to_string()).bind(retirement_audit)
                .execute(context.connection(tenant,GuardMode::Exclusive)?).await?;
            let principal = GrantSubject::Role(retired_role);
            let reason = AdministrativeReason::new("Current retired principal must refuse").unwrap();
            let result = admit_in_tx(context,&Request { tenant,principal:&principal,event,reason:&reason }).await;
            assert!(matches!(result,Err(Error::Retired(role)) if role==retired_role));
            Err(Error::Transaction(GuardError::ScopeMismatch))
        })
    }).await;
    assert!(matches!(
        retirement,
        Err(Error::Transaction(GuardError::ScopeMismatch))
    ));

    // Configure the actual existing human grant to end while the original row
    // is held. No new root, grant, default action or copied audit is supplied.
    let GrantSubject::Human(human) = administrator else {
        panic!("enrolled human fixture")
    };
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let saved:Vec<(String,time::OffsetDateTime)> = sqlx::query_as("SELECT grant_id,expires_at FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND status='active' AND actions @> '[\"tenant_admin\"]'::jsonb FOR UPDATE")
        .bind(&original.tenant_id).bind(human.to_string()).fetch_all(&mut *fixture).await.unwrap();
    assert!(
        !saved.is_empty(),
        "actual human tenant-admin grant must exist"
    );
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '2 seconds' WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND status='active' AND actions @> '[\"tenant_admin\"]'::jsonb")
        .bind(&original.tenant_id).bind(human.to_string()).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let mut holder = crate::db::begin(pool).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    sqlx::query("SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR UPDATE")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(&mut *holder).await.unwrap();
    let waiting_pool = pool.clone();
    let waiting_principal = administrator.clone();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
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
                    let GrantSubject::Human(human) = &waiting_principal else { panic!("human fixture") };
                    let began_live: bool = sqlx::query_scalar("SELECT bool_and(transaction_timestamp()<expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND status='active' AND actions @> '[\"tenant_admin\"]'::jsonb")
                        .bind(tenant.to_string()).bind(human.to_string()).fetch_one(context.connection(tenant,GuardMode::Shared)?).await?;
                    assert!(began_live,"owned transaction must begin before actual grant expiry");
                    pid_tx.send(pid).unwrap();
                    let reason =
                        AdministrativeReason::new("Post-wait actual administrative expiry")
                            .unwrap();
                    admit_in_tx(
                        context,
                        &Request {
                            tenant,
                            principal: &waiting_principal,
                            event,
                            reason: &reason,
                        },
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
        let blocked:bool=sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%mailbox_command_accounting%')")
            .bind(holder_pid).bind(waiter_pid).fetch_one(pool).await.unwrap();
        if blocked {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "administrative admission must wait on actual accounting"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    loop {
        let expired:bool=sqlx::query_scalar("SELECT bool_and(clock_timestamp()>=expires_at) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='human' AND subject_id=$2 AND status='active' AND actions @> '[\"tenant_admin\"]'::jsonb")
            .bind(&original.tenant_id).bind(human.to_string()).fetch_one(pool).await.unwrap();
        if expired {
            break;
        }
        assert!(Instant::now() < deadline, "owned grant must expire");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let Outcome::Denied { record_id, .. } = waiting.await.unwrap().unwrap() else {
        panic!("expired administrative grant cannot cross original row wait")
    };
    let after_expiry:bool=sqlx::query_scalar("SELECT a.decision='denied' AND NOT EXISTS(SELECT 1 FROM authority_grants g WHERE g.tenant_id=a.tenant_id AND g.subject_kind='human' AND g.subject_id=$3 AND g.actions @> '[\"tenant_admin\"]'::jsonb AND g.expires_at>a.decided_at) FROM authorization_records a WHERE a.tenant_id=$1 AND a.record_id=$2")
        .bind(&original.tenant_id).bind(record_id).bind(human.to_string()).fetch_one(pool).await.unwrap();
    assert!(after_expiry);
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    for (grant_id, expires_at) in saved {
        sqlx::query("UPDATE authority_grants SET expires_at=$3 WHERE tenant_id=$1 AND grant_id=$2")
            .bind(&original.tenant_id)
            .bind(grant_id)
            .bind(expires_at)
            .execute(&mut *fixture)
            .await
            .unwrap();
    }
    fixture.commit().await.unwrap();
    let unchanged:bool=sqlx::query_scalar("SELECT a.state='outcome_unknown' AND a.charged_dimensions IS NULL AND m.acknowledged_at IS NULL AND NOT EXISTS(SELECT 1 FROM mailbox_answers x WHERE x.tenant_id=c.tenant_id AND x.input_message_id=c.input_message_id AND x.recipient_role=c.recipient_role) AND NOT EXISTS(SELECT 1 FROM mailbox_corrections x WHERE x.tenant_id=c.tenant_id AND x.report_event_id=$3) FROM mailbox_command_accounting a JOIN mailbox_commands c ON (c.tenant_id,c.command_id)=(a.tenant_id,a.command_id) JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).bind(event.to_string()).fetch_one(pool).await.unwrap();
    assert!(unchanged);
    println!("mailbox administrative admission witness: actual enrolled human/root allowance and role denial; original tx scope/mode and rollback; missing target actual refusal effect; accounting wait {holder_pid}->{waiter_pid} crosses actual grant expiry and denies at fresh DB time; original unknown/hold/ACK/answer/correction unchanged");
}
