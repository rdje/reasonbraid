//! Original accounting and receipt on one owned tx, never authenticated host proof.

use super::*;
use crate::mailbox::{ledger, reservation::Stored as Original};
use reasonbraid_core::{
    MailboxFailureReason, MailboxOutcome, MailboxUnknownReason, MailboxUsage, ProviderAttemptId,
};
use serde_json::json;
use sqlx::PgPool;
use std::time::{Duration, Instant};

fn context(original: &Original) -> Context {
    Context {
        scope: Scope {
            tenant: original.tenant_id.parse().unwrap(),
            node: original.node_id.parse().unwrap(),
        },
        event: EventId::new(),
        lease_epoch: 1,
        channel_version: 9,
        authz_ref: original.authz_ref.parse().unwrap(),
    }
}

fn report(original: &Original) -> MailboxReport {
    MailboxReport {
        command_id: original.command_id.parse().unwrap(),
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: None,
            output_tokens: Some(11),
            wall_clock_seconds: Some(2),
        }),
    }
}

async fn accept(
    tx: &mut Transaction<'_, Postgres>,
    context: &Context,
    report: &MailboxReport,
) -> Outcome {
    accept_in_tx(tx, context, report, Disposition::ReportOnly)
        .await
        .unwrap()
}

fn recorded(outcome: Outcome) -> Receipt {
    let Outcome::Recorded(receipt) = outcome else {
        panic!("original report must record: {outcome:?}")
    };
    receipt
}

pub(in crate::mailbox) async fn atomic_original_receipts(
    pool: &PgPool,
    original: &Original,
    old_unknown: &Original,
    administrator: &reasonbraid_core::GrantSubject,
) {
    let first_context = context(original);
    let known = report(original);
    // Existing contract: saved bounded answer may remain UNKNOWN, never publish
    // or gain known credit without actual completion/adjudication premises.
    let saved_answer = MailboxReport {
        outcome: MailboxOutcome::Answer {
            body: reasonbraid_core::MailboxBody::new("saved original answer é🦀").unwrap(),
        },
        ..known.clone()
    };
    quota_no_reply(pool, original, &first_context, &saved_answer).await;
    super::answered::tests::atomic_history(pool, original, &first_context, &saved_answer).await;
    let mut tx = crate::db::begin(pool).await.unwrap();
    let saved = recorded(
        accept_in_tx(
            &mut tx,
            &first_context,
            &saved_answer,
            Disposition::CompletionUncertain,
        )
        .await
        .unwrap(),
    );
    assert_eq!(saved.completion_status, "outcome_unknown");
    let totals = ledger::totals(
        &mut tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(
        totals.root,
        serde_json::from_value(
            json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
        )
        .unwrap()
    );
    assert_eq!(totals.root_open, 1);
    super::correction_tests::original_history(&mut tx, original, &first_context, &saved_answer)
        .await;
    tx.rollback().await.unwrap();
    let mut tx = crate::db::begin(pool).await.unwrap();
    let accepted = recorded(accept(&mut tx, &first_context, &known).await);
    assert_eq!(accepted.completion_status, "closed_no_reply");
    assert!(accepted.accepted_at >= original.expires_at);
    assert_eq!(accepted.accepted_at.unix_nanoseconds() % 1_000, 0);
    let totals = ledger::totals(
        &mut tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(
        totals.root,
        serde_json::from_value(
            json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2})
        )
        .unwrap()
    );
    assert_eq!(
        totals.root_open, 0,
        "complete known receipt earns credit only with its original child"
    );
    assert_eq!(totals.recipient_open, 2);
    let (body, fingerprint, accepted_at, closed_at): (
        String,
        Vec<u8>,
        time::OffsetDateTime,
        time::OffsetDateTime,
    ) = sqlx::query_as(
        "SELECT r.report_json, r.report_fingerprint, r.accepted_at, a.closed_at
         FROM mailbox_report_receipts r JOIN mailbox_command_accounting a
           ON (a.tenant_id, a.command_id) = (r.tenant_id, r.command_id)
         WHERE r.tenant_id = $1 AND r.command_id = $2",
    )
    .bind(&original.tenant_id)
    .bind(&original.command_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let canonical = serde_json::to_string(&known).unwrap();
    assert_eq!(body, canonical);
    assert_eq!(fingerprint, Sha256::digest(canonical.as_bytes()).to_vec());
    assert!(accepted_at >= closed_at);
    assert_eq!(
        accepted.accepted_at.unix_nanoseconds(),
        accepted_at.unix_timestamp_nanos()
    );
    assert_eq!(
        accept(&mut tx, &first_context, &known).await,
        Outcome::Existing(Receipt {
            event_id: accepted.event_id.clone(),
            command_id: accepted.command_id.clone(),
            completion_status: accepted.completion_status.clone(),
            accepted_lease_epoch: 1,
            channel_version: 9,
            accepted_at: accepted.accepted_at
        })
    );
    let mut newer = context(original);
    newer.event = first_context.event;
    newer.lease_epoch = 2;
    assert_eq!(
        accept(&mut tx, &newer, &known).await,
        Outcome::Existing(accepted)
    );
    let mut changed = known.clone();
    changed.usage.as_mut().unwrap().calls = Some(1);
    assert_eq!(
        accept(&mut tx, &first_context, &changed).await,
        Outcome::Refused(Refusal::Conflict),
        "same-event changed usage must not replay by state alone"
    );
    changed = known.clone();
    changed.attempt_id = ProviderAttemptId::new();
    assert_eq!(
        accept(&mut tx, &first_context, &changed).await,
        Outcome::Refused(Refusal::Conflict)
    );
    let mut other_event = context(original);
    assert_eq!(
        accept(&mut tx, &other_event, &known).await,
        Outcome::Refused(Refusal::Conflict)
    );
    other_event.event = first_context.event;
    other_event.channel_version = 10;
    assert_eq!(
        accept(&mut tx, &other_event, &known).await,
        Outcome::Refused(Refusal::Conflict)
    );
    let outside: (String, i64) = sqlx::query_as("SELECT a.state,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.tenant_id=a.tenant_id AND r.command_id=a.command_id) FROM mailbox_command_accounting a WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(pool).await.unwrap();
    assert_eq!(outside, ("offered".to_owned(), 0));
    tx.rollback().await.unwrap();
    let outside: (String, i64) = sqlx::query_as("SELECT a.state,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.tenant_id=a.tenant_id AND r.command_id=a.command_id) FROM mailbox_command_accounting a WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(pool).await.unwrap();
    assert_eq!(outside, ("offered".to_owned(), 0));

    let old_attempt: String = sqlx::query_scalar(
        "SELECT attempt_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(&old_unknown.tenant_id)
    .bind(&old_unknown.command_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let old_report = MailboxReport {
        command_id: old_unknown.command_id.parse().unwrap(),
        attempt_id: old_attempt.parse().unwrap(),
        outcome: MailboxOutcome::OutcomeUnknown {
            reason: MailboxUnknownReason::CompletionUnavailable,
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    };
    let old_context = context(old_unknown);
    super::answered::tests::collision(
        pool,
        original,
        &first_context,
        &saved_answer,
        old_unknown,
        &old_report,
    )
    .await;
    let mut tx = crate::db::begin(pool).await.unwrap();
    assert_eq!(
        accept(&mut tx, &old_context, &old_report).await,
        Outcome::Refused(Refusal::Incomplete),
        "closed accounting without original receipt cannot be repaired by a report"
    );
    tx.rollback().await.unwrap();

    // Explicit historical DATA fixture inside this rollback-only transaction.
    // It supplies a colliding event, never runtime repair or original custody.
    let mut tx = crate::db::begin(pool).await.unwrap();
    let old_json = serde_json::to_string(&old_report).unwrap();
    sqlx::query("INSERT INTO mailbox_report_receipts (event_id,tenant_id,command_id,input_message_id,recipient_role,node_id,accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,completion_status,authz_ref,accepted_at) VALUES($1,$2,$3,$4,$5,$6,1,9,$7,$8,$9,'outcome_unknown',$10,clock_timestamp())")
        .bind(first_context.event.to_string()).bind(&old_unknown.tenant_id).bind(&old_unknown.command_id).bind(&old_unknown.input_message_id).bind(&old_unknown.recipient_role).bind(&old_unknown.node_id)
        .bind(old_attempt).bind(&old_json).bind(Sha256::digest(old_json.as_bytes()).to_vec()).bind(&old_unknown.authz_ref).execute(&mut *tx).await.unwrap();
    assert_eq!(
        accept(&mut tx, &first_context, &known).await,
        Outcome::Collision
    );
    tx.rollback().await.unwrap();
    let state: String = sqlx::query_scalar(
        "SELECT state FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&original.command_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(state, "offered", "collision rolls back provisional closure");

    let unknown = MailboxReport {
        outcome: MailboxOutcome::Answer {
            body: reasonbraid_core::MailboxBody::new(
                "retained original answer for explicit adjudication",
            )
            .unwrap(),
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
        ..known
    };
    let mut winner = crate::db::begin(pool).await.unwrap();
    let winner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *winner)
        .await
        .unwrap();
    let first = recorded(
        accept_in_tx(
            &mut winner,
            &first_context,
            &unknown,
            Disposition::CompletionUncertain,
        )
        .await
        .unwrap(),
    );
    let contender_pool = pool.clone();
    let mut contender_context = context(original);
    contender_context.event = first_context.event;
    contender_context.lease_epoch = 2;
    let contender_report = unknown.clone();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let contender = tokio::spawn(async move {
        let mut tx = crate::db::begin(&contender_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let outcome = accept(&mut tx, &contender_context, &contender_report).await;
        tx.commit().await.unwrap();
        outcome
    });
    let contender_pid = pid_rx.await.unwrap();
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        let waiting:bool = sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%mailbox_allocations%')")
            .bind(winner_pid).bind(contender_pid).fetch_one(pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(
            Instant::now() < limit,
            "report contender must wait on actual allocation"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    winner.commit().await.unwrap();
    assert_eq!(contender.await.unwrap(), Outcome::Existing(first));
    let mut tx = crate::db::begin(pool).await.unwrap();
    let totals = ledger::totals(
        &mut tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(
        totals.root,
        serde_json::from_value(
            json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1})
        )
        .unwrap()
    );
    assert_eq!(
        totals.recipient,
        serde_json::from_value(
            json!({"calls":3,"input_tokens":3,"output_tokens":3,"wall_clock_seconds":3})
        )
        .unwrap()
    );
    assert_eq!((totals.recipient_open, totals.root_open), (3, 1));
    let unchanged: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&original.input_message_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(unchanged);
    let children: i64 =
        sqlx::query_scalar("SELECT count(*) FROM mailbox_report_receipts WHERE tenant_id=$1")
            .bind(&original.tenant_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(
        children, 1,
        "provisional known/collision fixtures rolled back; original receipt once"
    );
    tx.commit().await.unwrap();
    super::adjudication::tests::actual_admission(
        pool,
        original,
        first_context.event,
        administrator,
        &unknown,
    )
    .await;
    println!("mailbox report receipt witness: atomic known credit/rollback and canonical hash; exact first replay under newer transport epoch; changed event/usage/attempt/version refuses; actual event collision rollback; committed unknown full holds/no ACK; actual allocation wait {winner_pid}->{contender_pid} returns fixed winner receipt");
}

async fn quota_no_reply(
    pool: &PgPool,
    original: &Original,
    context: &Context,
    answer: &MailboxReport,
) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let receipt = recorded(
        accept_in_tx(
            &mut tx,
            context,
            answer,
            Disposition::CannotPublish(
                reasonbraid_core::MailboxNoReplyReason::ReplyQuotaUnavailable,
            ),
        )
        .await
        .unwrap(),
    );
    assert_eq!(receipt.completion_status, "closed_no_reply");
    let stored: (String, serde_json::Value, serde_json::Value, bool, i64, i64, String) = sqlx::query_as(
        "SELECT a.no_reply_reason,a.observed_usage,a.charged_dimensions,
         m.acknowledged_at IS NOT NULL,
         (SELECT count(*) FROM role_messages reply WHERE reply.tenant_id=a.tenant_id AND reply.reply_to=m.message_id),
         (SELECT count(*) FROM mailbox_answers answer WHERE answer.tenant_id=a.tenant_id AND answer.input_message_id=m.message_id),
         r.report_json
         FROM mailbox_command_accounting a JOIN role_messages m
         ON (m.tenant_id,m.message_id)=(a.tenant_id,$3)
         JOIN mailbox_report_receipts r ON (r.tenant_id,r.command_id)=(a.tenant_id,a.command_id)
         WHERE a.tenant_id=$1 AND a.command_id=$2",
    ).bind(&original.tenant_id).bind(&original.command_id).bind(&original.input_message_id)
        .fetch_one(&mut *tx).await.unwrap();
    assert_eq!(stored.0, "reply_quota_unavailable");
    assert_eq!(
        stored.1,
        json!({"calls":0,"output_tokens":11,"wall_clock_seconds":2})
    );
    assert_eq!(
        stored.2,
        json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2})
    );
    assert_eq!(
        (stored.3, stored.4, stored.5),
        (false, 0, 0),
        "quota no-reply has no answered ACK, reply or logical answer binding"
    );
    assert_eq!(
        stored.6,
        serde_json::to_string(answer).unwrap(),
        "original exact answer/usage report is retained"
    );
    assert_eq!(
        accept(&mut tx, context, answer).await,
        Outcome::Existing(receipt)
    );
    let totals = ledger::totals(
        &mut tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(
        totals.root,
        serde_json::from_value(
            json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2})
        )
        .unwrap()
    );
    assert_eq!(
        totals.root_open, 0,
        "known receipt settles once; no paid retry slot"
    );
    tx.rollback().await.unwrap();
    let outside:(String,i64)=sqlx::query_as("SELECT a.state,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.tenant_id=a.tenant_id AND r.command_id=a.command_id) FROM mailbox_command_accounting a WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(pool).await.unwrap();
    assert_eq!(
        outside,
        ("offered".to_owned(), 0),
        "caller rollback removes both quota terminal accounting and receipt"
    );
    println!("quota no-reply witness: exact known answer receipt/replay, zero/missing/overrun accounting, no reply/ACK/answer key, caller rollback");
}
