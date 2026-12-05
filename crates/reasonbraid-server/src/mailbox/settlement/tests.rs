//! Extends the exact owned original-private control; never host/issuer proof.

use super::*;
use crate::mailbox::{ledger, reservation::Stored};
use reasonbraid_core::{
    MailboxBody, MailboxFailureReason, MailboxNonpublishableReason, MailboxUnknownReason,
    MailboxUsage, NodeId, ProviderAttemptId,
};
use serde_json::json;
use sqlx::PgPool;
use std::time::{Duration, Instant};

fn report(original: &Stored) -> MailboxReport {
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

fn scope(original: &Stored) -> Scope {
    Scope {
        tenant: original.tenant_id.parse().unwrap(),
        node: original.node_id.parse().unwrap(),
    }
}

fn applied(outcome: Outcome) -> Closed {
    let Outcome::Applied(closed) = outcome else {
        panic!("original open accounting must close: {outcome:?}")
    };
    closed
}

async fn close(
    tx: &mut Transaction<'_, Postgres>,
    original: &Stored,
    report: &MailboxReport,
    disposition: Disposition,
) -> Outcome {
    close_in_tx(tx, &scope(original), report, disposition)
        .await
        .unwrap()
}

pub(in crate::mailbox) async fn offered_rollback(pool: &PgPool, original: &Stored) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let closed = applied(
        close(
            &mut tx,
            original,
            &report(original),
            Disposition::ReportOnly,
        )
        .await,
    );
    assert_eq!(closed.state, "closed_no_reply");
    assert!(closed.closed_at >= original.expires_at);
    assert_eq!(closed.closed_at.unix_nanoseconds() % 1_000, 0);
    let stored_closed_at: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT closed_at FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&original.command_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        closed.closed_at.unix_nanoseconds(),
        stored_closed_at.unix_timestamp_nanos()
    );
    assert_eq!(
        closed.charged_dimensions,
        Some(json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2}))
    );
    // A terminal accounting row alone cannot earn credit or release a slot.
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
            json!({"calls":1,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2})
        )
        .unwrap()
    );
    assert_eq!((totals.recipient_open, totals.root_open), (2, 1));
    let outside: String = sqlx::query_scalar(
        "SELECT state FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&original.command_id)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(outside, "offered");
    tx.rollback().await.unwrap();
}

pub(in crate::mailbox) async fn received_and_unknown(
    pool: &PgPool,
    original: &Stored,
    reserved: &Stored,
) {
    let known = report(original);
    let mut tx = crate::db::begin(pool).await.unwrap();
    let mut wrong = scope(original);
    wrong.node = NodeId::new().into();
    assert_eq!(
        close_in_tx(&mut tx, &wrong, &known, Disposition::ReportOnly)
            .await
            .unwrap(),
        Outcome::Refused(Refusal::NotFound)
    );
    assert_eq!(
        close(
            &mut tx,
            reserved,
            &report(reserved),
            Disposition::ReportOnly
        )
        .await,
        Outcome::Refused(Refusal::NotExposed)
    );
    tx.rollback().await.unwrap();

    let mut tx = crate::db::begin(pool).await.unwrap();
    sqlx::query("DELETE FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2")
        .bind(&original.tenant_id)
        .bind(&original.command_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        close(&mut tx, original, &known, Disposition::ReportOnly).await,
        Outcome::Refused(Refusal::Incomplete)
    );
    tx.rollback().await.unwrap();

    for (outcome, reason) in [
        (known.outcome.clone(), "known_failure"),
        (
            MailboxOutcome::Nonpublishable {
                reason: MailboxNonpublishableReason::TooLarge,
            },
            "nonpublishable",
        ),
    ] {
        let report = MailboxReport {
            outcome,
            ..known.clone()
        };
        let mut tx = crate::db::begin(pool).await.unwrap();
        let closed = applied(close(&mut tx, original, &report, Disposition::ReportOnly).await);
        assert_eq!(closed.state, "closed_no_reply");
        assert_eq!(closed.no_reply_reason.as_deref(), Some(reason));
        assert_eq!(
            closed.observed_usage,
            Some(json!({"calls":0,"output_tokens":11,"wall_clock_seconds":2}))
        );
        assert_eq!(
            closed.charged_dimensions,
            Some(json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2}))
        );
        assert_eq!(
            close(&mut tx, original, &report, Disposition::ReportOnly).await,
            Outcome::Refused(Refusal::Closed)
        );
        tx.rollback().await.unwrap();
    }
    let mut absent_usage = known.clone();
    absent_usage.usage = None;
    let mut tx = crate::db::begin(pool).await.unwrap();
    let closed = applied(close(&mut tx, original, &absent_usage, Disposition::ReportOnly).await);
    assert_eq!(closed.observed_usage, None);
    assert_eq!(
        closed.charged_dimensions,
        Some(json!({"calls":1,"input_tokens":1,"output_tokens":1,"wall_clock_seconds":1}))
    );
    tx.rollback().await.unwrap();

    let answer = MailboxReport {
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new("exact original answer").unwrap(),
        },
        ..known.clone()
    };
    let mut tx = crate::db::begin(pool).await.unwrap();
    assert_eq!(
        close(&mut tx, original, &answer, Disposition::ReportOnly).await,
        Outcome::Refused(Refusal::PublicationRequired)
    );
    assert_eq!(
        close(
            &mut tx,
            original,
            &answer,
            Disposition::CannotPublish(MailboxNoReplyReason::KnownFailure)
        )
        .await,
        Outcome::Refused(Refusal::InvalidDisposition)
    );
    assert_eq!(
        close(
            &mut tx,
            original,
            &known,
            Disposition::CannotPublish(MailboxNoReplyReason::InputExpired)
        )
        .await,
        Outcome::Refused(Refusal::InvalidDisposition)
    );
    tx.rollback().await.unwrap();
    for (reason, expected) in [
        (MailboxNoReplyReason::InputExpired, "input_expired"),
        (MailboxNoReplyReason::AuthorityRevoked, "authority_revoked"),
        (MailboxNoReplyReason::PolicyChanged, "policy_changed"),
        (MailboxNoReplyReason::RoleRetired, "role_retired"),
        (MailboxNoReplyReason::ReplyRefused, "reply_refused"),
        (
            MailboxNoReplyReason::ReplyQuotaUnavailable,
            "reply_quota_unavailable",
        ),
        (
            MailboxNoReplyReason::InputAcknowledged,
            "input_acknowledged",
        ),
    ] {
        let mut tx = crate::db::begin(pool).await.unwrap();
        let closed = applied(
            close(
                &mut tx,
                original,
                &answer,
                Disposition::CannotPublish(reason),
            )
            .await,
        );
        assert_eq!(closed.no_reply_reason.as_deref(), Some(expected));
        assert_eq!(
            closed.charged_dimensions,
            Some(json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2}))
        );
        tx.rollback().await.unwrap();
    }

    let unknown = MailboxReport {
        outcome: MailboxOutcome::OutcomeUnknown {
            reason: MailboxUnknownReason::CompletionUnavailable,
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
        ..known.clone()
    };
    let mut winner = crate::db::begin(pool).await.unwrap();
    let winner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *winner)
        .await
        .unwrap();
    let closed = applied(close(&mut winner, original, &unknown, Disposition::ReportOnly).await);
    assert_eq!(closed.state, "outcome_unknown");
    assert_eq!(closed.charged_dimensions, None);
    assert_eq!(
        closed.observed_usage,
        Some(json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0}))
    );
    let contender_pool = pool.clone();
    let contender_original = original.clone();
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let contender = tokio::spawn(async move {
        let mut tx = crate::db::begin(&contender_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let outcome = close(
            &mut tx,
            &contender_original,
            &known,
            Disposition::ReportOnly,
        )
        .await;
        tx.commit().await.unwrap();
        outcome
    });
    let contender_pid = pid_rx.await.unwrap();
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        let waiting: bool = sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%mailbox_allocations%')")
            .bind(winner_pid).bind(contender_pid).fetch_one(pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(
            Instant::now() < limit,
            "terminal contender must wait on actual original allocation"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    winner.commit().await.unwrap();
    assert_eq!(contender.await.unwrap(), Outcome::Refused(Refusal::Closed));
    let mut tx = crate::db::begin(pool).await.unwrap();
    assert_eq!(
        close(&mut tx, original, &unknown, Disposition::ReportOnly).await,
        Outcome::Refused(Refusal::Closed)
    );
    let stored: Closed = sqlx::query_as("SELECT command_id,state,closed_at,attempt_id,no_reply_reason,observed_usage,charged_dimensions FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(stored, closed);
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
            json!({"calls":2,"input_tokens":2,"output_tokens":2,"wall_clock_seconds":2})
        )
        .unwrap()
    );
    assert_eq!((totals.recipient_open, totals.root_open), (2, 1));
    let ack: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&original.input_message_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(ack);
    tx.commit().await.unwrap();
    println!("mailbox settlement witness: late offered/received known closure rollback; literal zero/unknown/overrun charges; sticky committed unknown retains full hold/slot; actual allocation wait {winner_pid}->{contender_pid}; no ACK or receipt-as-replay");
}
