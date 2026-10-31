//! Rollback-only real row storage, not actual caller/host/publication authority.

use super::*;
use crate::mailbox::{ledger, reservation::Stored as Original};
use reasonbraid_core::MailboxReport;
use serde_json::json;
use sqlx::PgPool;

async fn start(
    pool: &PgPool,
    original: &Original,
    context: &Context,
) -> Transaction<'static, Postgres> {
    let mut tx = crate::db::begin(pool).await.unwrap();
    // Retain actual SQL locks before fixture reply/ACK writes. Dropping the
    // borrowed wrapper never releases its caller transaction's database locks.
    let locked = lock_original_in_tx(
        &mut tx,
        &context.scope,
        original.command_id.parse().unwrap(),
    )
    .await
    .unwrap()
    .unwrap();
    drop(locked);
    tx
}

async fn reply(
    tx: &mut Transaction<'_, Postgres>,
    original: &Original,
    report: &MailboxReport,
    ack: bool,
) -> String {
    let MailboxOutcome::Answer { body } = &report.outcome else {
        panic!("answer fixture")
    };
    let id = format!("msg_{}", uuid::Uuid::now_v7().simple());
    // Explicit scoped reply DATA, never a MessageSend/issuer or host proof.
    sqlx::query("INSERT INTO role_messages (message_id,tenant_id,sender_id,recipient_role,kind,body,reply_to,idempotency_key,created_at,expires_at) SELECT $1,tenant_id,recipient_role,sender_id,'reply',$4,message_id,$1,clock_timestamp(),clock_timestamp()+interval '1 hour' FROM role_messages WHERE tenant_id=$2 AND message_id=$3")
        .bind(&id).bind(&original.tenant_id).bind(&original.input_message_id).bind(body.as_str()).execute(&mut **tx).await.unwrap();
    if ack {
        sqlx::query("UPDATE role_messages SET acknowledged_at=clock_timestamp() WHERE tenant_id=$1 AND message_id=$2")
            .bind(&original.tenant_id).bind(&original.input_message_id).execute(&mut **tx).await.unwrap();
    }
    id
}

async fn outside(pool: &PgPool, original: &Original) -> (String, i64, i64, bool) {
    sqlx::query_as("SELECT a.state,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.tenant_id=a.tenant_id AND r.command_id=a.command_id),(SELECT count(*) FROM mailbox_answers ans WHERE ans.tenant_id=a.tenant_id AND ans.input_message_id=$3),(SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE tenant_id=a.tenant_id AND message_id=$3) FROM mailbox_command_accounting a WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).bind(&original.input_message_id).fetch_one(pool).await.unwrap()
}

pub(in crate::mailbox::settlement::report) async fn atomic_history(
    pool: &PgPool,
    original: &Original,
    context: &Context,
    report: &MailboxReport,
) {
    for missing_ack in [true, false] {
        let mut tx = start(pool, original, context).await;
        let reply = reply(&mut tx, original, report, !missing_ack).await;
        if !missing_ack {
            sqlx::query("UPDATE role_messages SET body='different original answer' WHERE tenant_id=$1 AND message_id=$2")
                .bind(&original.tenant_id).bind(&reply).execute(&mut *tx).await.unwrap();
        }
        assert_eq!(
            accept_in_tx(&mut tx, context, report, &reply)
                .await
                .unwrap(),
            Outcome::Refused(Refusal::InvalidPublication)
        );
        tx.rollback().await.unwrap();
    }
    let mut tx = start(pool, original, context).await;
    let reply = reply(&mut tx, original, report, true).await;
    let Outcome::Recorded(receipt) = accept_in_tx(&mut tx, context, report, &reply)
        .await
        .unwrap()
    else {
        panic!("actual stored reply/ACK supports provisional answered history")
    };
    assert_eq!(receipt.completion_status, "answered");
    let complete:bool=sqlx::query_scalar("SELECT a.state='answered' AND a.closed_at=r.accepted_at AND ans.published_at=r.accepted_at AND r.reply_message_id=$3 AND ans.reply_message_id=$3 AND a.charged_dimensions=$4 FROM mailbox_command_accounting a JOIN mailbox_report_receipts r ON (r.tenant_id,r.command_id)=(a.tenant_id,a.command_id) JOIN mailbox_answers ans ON (ans.tenant_id,ans.report_event_id)=(r.tenant_id,r.event_id) WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).bind(&reply).bind(json!({"calls":0,"input_tokens":1,"output_tokens":11,"wall_clock_seconds":2})).fetch_one(&mut *tx).await.unwrap();
    assert!(
        complete,
        "closure/receipt/answer share actual post-lock SQL instant and conservative known charge"
    );
    assert_eq!(
        outside(pool, original).await,
        ("offered".into(), 0, 0, false),
        "borrowed helper must commit no provisional rows"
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
    assert_eq!(totals.root_open, 0);
    let newer = Context {
        scope: super::super::super::Scope {
            tenant: context.scope.tenant,
            node: context.scope.node,
        },
        event: context.event,
        lease_epoch: context.lease_epoch + 1,
        channel_version: context.channel_version,
        authz_ref: context.authz_ref,
    };
    assert_eq!(
        super::super::accept_in_tx(
            &mut tx,
            &newer,
            report,
            super::super::super::Disposition::ReportOnly
        )
        .await
        .unwrap(),
        Outcome::Existing(Receipt {
            event_id: receipt.event_id.clone(),
            command_id: receipt.command_id.clone(),
            completion_status: receipt.completion_status.clone(),
            accepted_lease_epoch: receipt.accepted_lease_epoch,
            channel_version: receipt.channel_version,
            accepted_at: receipt.accepted_at
        })
    );
    let mut changed = report.clone();
    changed.usage.as_mut().unwrap().calls = Some(1);
    assert_eq!(
        super::super::accept_in_tx(
            &mut tx,
            context,
            &changed,
            super::super::super::Disposition::ReportOnly
        )
        .await
        .unwrap(),
        Outcome::Refused(Refusal::Conflict)
    );
    sqlx::query("DELETE FROM mailbox_answers WHERE tenant_id=$1 AND report_event_id=$2")
        .bind(&original.tenant_id)
        .bind(context.event.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        super::super::accept_in_tx(
            &mut tx,
            context,
            report,
            super::super::super::Disposition::ReportOnly
        )
        .await
        .unwrap(),
        Outcome::Refused(Refusal::Incomplete),
        "answered receipt without required answer child must never replay by metadata alone"
    );
    let conservative = ledger::totals(
        &mut tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(
        conservative.root_open, 1,
        "missing required child preserves conservative active hold"
    );
    tx.rollback().await.unwrap();
    assert_eq!(
        outside(pool, original).await,
        ("offered".into(), 0, 0, false)
    );
    println!("answered storage witness: actual scoped reply/ACK, exact answer/charge/one SQL instant, invisible provisional rows and rollback, exact first replay/newer epoch, changed content conflict, missing required child refuses");
}

pub(in crate::mailbox::settlement::report) async fn collision(
    pool: &PgPool,
    original: &Original,
    context: &Context,
    report: &MailboxReport,
    old: &Original,
    old_report: &MailboxReport,
) {
    let mut tx = start(pool, original, context).await;
    let encoded = serde_json::to_string(old_report).unwrap();
    sqlx::query("INSERT INTO mailbox_report_receipts (event_id,tenant_id,command_id,input_message_id,recipient_role,node_id,accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,completion_status,authz_ref,accepted_at) VALUES($1,$2,$3,$4,$5,$6,1,9,$7,$8,$9,'outcome_unknown',$10,clock_timestamp())")
        .bind(context.event.to_string()).bind(&old.tenant_id).bind(&old.command_id).bind(&old.input_message_id).bind(&old.recipient_role).bind(&old.node_id).bind(old_report.attempt_id.to_string()).bind(&encoded).bind(Sha256::digest(encoded.as_bytes()).to_vec()).bind(&old.authz_ref).execute(&mut *tx).await.unwrap();
    let reply = reply(&mut tx, original, report, true).await;
    assert_eq!(
        accept_in_tx(&mut tx, context, report, &reply)
            .await
            .unwrap(),
        Outcome::Collision
    );
    tx.rollback().await.unwrap();
    assert_eq!(
        outside(pool, original).await,
        ("offered".into(), 0, 0, false),
        "event collision rolls back reply/ACK/known closure, not just receipt insert"
    );
}
