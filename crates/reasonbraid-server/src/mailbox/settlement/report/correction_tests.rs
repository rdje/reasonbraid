//! Rollback-only structural DATA, not actual administrative admission or send.

use super::*;
use crate::mailbox::{ledger, reservation::Stored as Original};
use reasonbraid_core::{AdministrativeReason, MailboxOutcome};
use serde_json::{json, Value};

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    original: &Original,
    event: &str,
    correction: &str,
    audit: &str,
    at: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    sqlx::query("INSERT INTO mailbox_corrections (correction_id,tenant_id,report_event_id,input_message_id,recipient_role,authz_ref,submitted_reason,recorded_at) VALUES($1,$2,$3,$4,$5,$6,$7,CASE WHEN $8='now' THEN clock_timestamp() ELSE ($8::text)::timestamptz END)")
        .bind(correction).bind(&original.tenant_id).bind(event).bind(&original.input_message_id).bind(&original.recipient_role).bind(audit)
        .bind(AdministrativeReason::new("Publish the retained original answer").unwrap().as_str()).bind(at).execute(&mut **tx).await
}

async fn refused(
    tx: &mut Transaction<'_, Postgres>,
    original: &Original,
    event: &str,
    audit: &str,
    at: &str,
    expected: &str,
) {
    sqlx::query("SAVEPOINT correction_refusal")
        .execute(&mut **tx)
        .await
        .unwrap();
    let error = insert(tx, original, event, &EventId::new().to_string(), audit, at)
        .await
        .expect_err("invalid correction must refuse");
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some(expected),
        "{error}"
    );
    sqlx::query("ROLLBACK TO SAVEPOINT correction_refusal")
        .execute(&mut **tx)
        .await
        .unwrap();
}

pub(super) async fn original_history(
    tx: &mut Transaction<'_, Postgres>,
    original: &Original,
    context: &Context,
    report: &MailboxReport,
) {
    let before: (Value, String, Vec<u8>) = sqlx::query_as("SELECT to_jsonb(a),r.report_json,r.report_fingerprint FROM mailbox_command_accounting a JOIN mailbox_report_receipts r ON (r.tenant_id,r.command_id)=(a.tenant_id,a.command_id) WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(&mut **tx).await.unwrap();
    let MailboxOutcome::Answer { body } = &report.outcome else {
        panic!("saved bounded original answer")
    };
    let sender: String = sqlx::query_scalar(
        "SELECT sender_id FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&original.input_message_id)
    .fetch_one(&mut **tx)
    .await
    .unwrap();
    let reply = format!("msg_{}", uuid::Uuid::now_v7().simple());
    // Explicit historical fixture: no public send/quota or actual issuer claim.
    sqlx::query("UPDATE role_messages SET acknowledged_at=clock_timestamp() WHERE tenant_id=$1 AND message_id=$2")
        .bind(&original.tenant_id).bind(&original.input_message_id).execute(&mut **tx).await.unwrap();
    sqlx::query("INSERT INTO role_messages (message_id,tenant_id,sender_id,recipient_role,kind,body,reply_to,idempotency_key,created_at,expires_at) VALUES($1,$2,$3,$4,'reply',$5,$6,$1,clock_timestamp(),clock_timestamp()+interval '1 hour')")
        .bind(&reply).bind(&original.tenant_id).bind(&original.recipient_role).bind(&sender).bind(body.as_str()).bind(&original.input_message_id).execute(&mut **tx).await.unwrap();
    sqlx::query("INSERT INTO mailbox_answers (tenant_id,input_message_id,recipient_role,report_event_id,reply_message_id,reply_recipient_role,authz_ref,published_at) VALUES($1,$2,$3,$4,$5,$6,$7,clock_timestamp())")
        .bind(&original.tenant_id).bind(&original.input_message_id).bind(&original.recipient_role).bind(context.event.to_string()).bind(reply).bind(sender).bind(&original.authz_ref).execute(&mut **tx).await.unwrap();
    let audit = AuthorizationRecordId::new().to_string();
    // This is an allowed-admin audit DATA fixture, NOT evidence that the copied
    // actor was authorized. Child5.2 owns actual principal/root/grant admission.
    sqlx::query("INSERT INTO authorization_records (record_id,tenant_id,actor,action,target_kind,target_tenant,decision,policy_digest,policy_version,decided_at) SELECT $1,tenant_id,actor,'tenant_admin','tenant',tenant_id,'allowed',policy_digest,policy_version,clock_timestamp() FROM authorization_records WHERE tenant_id=$2 AND record_id=$3")
        .bind(&audit).bind(&original.tenant_id).bind(&original.authz_ref).execute(&mut **tx).await.unwrap();
    // Prepared effect representation only, on this same rollback-only DATA
    // fixture. This does not qualify the copied actor's administrative grant.
    let operation = reasonbraid_core::AdministrativeOperation::MailboxSavedAnswerAdjudicate {
        report_event_id: context.event,
    };
    let outcome = reasonbraid_core::AdministrativeOutcome::NoOp {
        detail: AdministrativeReason::new("Fixture only; no runtime adjudication").unwrap(),
    };
    sqlx::query("INSERT INTO administrative_effects (record_id,tenant_id,operation,submitted_reason,outcome,effected_at) VALUES($1,$2,$3,$4,$5,clock_timestamp())")
        .bind(&audit).bind(&original.tenant_id).bind(serde_json::to_value(&operation).unwrap())
        .bind(AdministrativeReason::new("Retain original saved-answer target").unwrap().as_str())
        .bind(serde_json::to_value(&outcome).unwrap()).execute(&mut **tx).await.unwrap();
    let effect: (Value, Value) = sqlx::query_as(
        "SELECT operation,outcome FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&audit)
    .fetch_one(&mut **tx)
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_value::<reasonbraid_core::AdministrativeOperation>(effect.0).unwrap(),
        operation
    );
    assert_eq!(
        serde_json::from_value::<reasonbraid_core::AdministrativeOutcome>(effect.1).unwrap(),
        outcome
    );
    assert!(!outcome.changed_protected_state());
    // Separate prepared recipient-policy effect DATA on the same audit fixture.
    // Restore the original effect before the correction controls continue.
    sqlx::query("SAVEPOINT policy_effect_kind")
        .execute(&mut **tx)
        .await
        .unwrap();
    sqlx::query("DELETE FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2")
        .bind(&original.tenant_id)
        .bind(&audit)
        .execute(&mut **tx)
        .await
        .unwrap();
    let policy = reasonbraid_core::AdministrativeOperation::MailboxPolicyProvision {
        recipient_role: original.recipient_role.parse().unwrap(),
    };
    sqlx::query("INSERT INTO administrative_effects (record_id,tenant_id,operation,submitted_reason,outcome,effected_at) VALUES($1,$2,$3,$4,$5,clock_timestamp())")
        .bind(&audit).bind(&original.tenant_id).bind(serde_json::to_value(&policy).unwrap())
        .bind(AdministrativeReason::new("Fixture only; no policy provisioned").unwrap().as_str())
        .bind(serde_json::to_value(&outcome).unwrap()).execute(&mut **tx).await.expect("typed recipient policy effect is allowed by the SQL kind vocabulary");
    let saved: Value = sqlx::query_scalar(
        "SELECT operation FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(&original.tenant_id)
    .bind(&audit)
    .fetch_one(&mut **tx)
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_value::<reasonbraid_core::AdministrativeOperation>(saved).unwrap(),
        policy
    );
    sqlx::query("ROLLBACK TO SAVEPOINT policy_effect_kind")
        .execute(&mut **tx)
        .await
        .unwrap();
    sqlx::query("RELEASE SAVEPOINT policy_effect_kind")
        .execute(&mut **tx)
        .await
        .unwrap();

    let event = context.event.to_string();
    // Wrong action is not an administrative admission, even if allowed.
    refused(tx, original, &event, &original.authz_ref, "now", "23514").await;
    refused(
        tx,
        original,
        &event,
        &audit,
        "2000-01-01T00:00:00Z",
        "23514",
    )
    .await;
    refused(tx, original, &event, &audit, "infinity", "23514").await;
    // Exercise a populated export when an earlier control committed a correction.
    let other_tenant: String = sqlx::query_scalar(
        "SELECT p.tenant_id FROM human_principals p WHERE p.tenant_id<>$1
         ORDER BY EXISTS(SELECT 1 FROM mailbox_corrections c WHERE c.tenant_id=p.tenant_id) DESC,
                  p.tenant_id LIMIT 1",
    )
    .bind(&original.tenant_id)
    .fetch_one(&mut **tx)
    .await
    .unwrap();
    let mut expected_foreign: Vec<Value> =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM mailbox_corrections c WHERE c.tenant_id=$1")
            .bind(&other_tenant)
            .fetch_all(&mut **tx)
            .await
            .unwrap();
    expected_foreign.sort_by_cached_key(Value::to_string);
    let mut foreign = original.clone();
    foreign.tenant_id = other_tenant.clone();
    refused(tx, &foreign, &event, &audit, "now", "23503").await;
    refused(
        tx,
        original,
        &EventId::new().to_string(),
        &audit,
        "now",
        "23503",
    )
    .await;
    // An existing different receipt still cannot be attached to this answer.
    let other_event = EventId::new().to_string();
    let other_report = MailboxReport {
        command_id: report.command_id,
        attempt_id: report.attempt_id,
        outcome: MailboxOutcome::OutcomeUnknown {
            reason: reasonbraid_core::MailboxUnknownReason::RecoveryAmbiguous,
        },
        usage: report.usage.clone(),
    };
    // No second receipt per command: use the existing prior unknown command's
    // original data for the competing event, scoped inside this same rollback.
    let other: (String,String,String,String,String) = sqlx::query_as("SELECT c.command_id,c.input_message_id,c.recipient_role,c.node_id,a.attempt_id FROM mailbox_commands c JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id) WHERE c.tenant_id=$1 AND c.command_id<>$2 AND a.state='outcome_unknown' LIMIT 1")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(&mut **tx).await.unwrap();
    let other_report = MailboxReport {
        command_id: other.0.parse().unwrap(),
        attempt_id: other.4.parse().unwrap(),
        ..other_report
    };
    let encoded = serde_json::to_string(&other_report).unwrap();
    sqlx::query("INSERT INTO mailbox_report_receipts (event_id,tenant_id,command_id,input_message_id,recipient_role,node_id,accepted_lease_epoch,channel_version,attempt_id,report_json,report_fingerprint,completion_status,authz_ref,accepted_at) VALUES($1,$2,$3,$4,$5,$6,1,9,$7,$8,$9,'outcome_unknown',$10,clock_timestamp())")
        .bind(&other_event).bind(&original.tenant_id).bind(other.0).bind(other.1).bind(other.2).bind(other.3).bind(other.4).bind(&encoded).bind(Sha256::digest(encoded.as_bytes()).to_vec()).bind(&audit).execute(&mut **tx).await.unwrap();
    refused(tx, original, &other_event, &audit, "now", "23514").await;
    let correction = EventId::new().to_string();
    insert(tx, original, &event, &correction, &audit, "now")
        .await
        .unwrap();
    refused(tx, original, &event, &audit, "now", "23505").await;
    sqlx::query("SAVEPOINT correction_update")
        .execute(&mut **tx)
        .await
        .unwrap();
    let error = sqlx::query(
        "UPDATE mailbox_corrections SET submitted_reason='replace history' WHERE correction_id=$1",
    )
    .bind(&correction)
    .execute(&mut **tx)
    .await
    .unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    sqlx::query("ROLLBACK TO SAVEPOINT correction_update")
        .execute(&mut **tx)
        .await
        .unwrap();
    let after: (Value,String,Vec<u8>) = sqlx::query_as("SELECT to_jsonb(a),r.report_json,r.report_fingerprint FROM mailbox_command_accounting a JOIN mailbox_report_receipts r ON (r.tenant_id,r.command_id)=(a.tenant_id,a.command_id) WHERE a.tenant_id=$1 AND a.command_id=$2")
        .bind(&original.tenant_id).bind(&original.command_id).fetch_one(&mut **tx).await.unwrap();
    assert_eq!(
        after, before,
        "correction cannot rewrite unknown accounting or receipt"
    );
    let totals = ledger::totals(
        tx,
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
    let order = crate::tenant_import::order(tx).await.unwrap();
    let at = |name| order.iter().position(|v| v == name).unwrap();
    for parent in [
        "mailbox_answers",
        "mailbox_report_receipts",
        "authorization_records",
    ] {
        assert!(at(parent) < at("mailbox_corrections"));
    }
    let carried = crate::tenant_export::read_carried(tx, &original.tenant_id)
        .await
        .unwrap();
    assert_eq!(carried["mailbox_corrections"].len(), 1);
    assert_eq!(
        carried["mailbox_corrections"][0]["correction_id"],
        correction
    );
    let foreign_carried = crate::tenant_export::read_carried(tx, &other_tenant)
        .await
        .unwrap();
    assert_eq!(foreign_carried["mailbox_corrections"], expected_foreign);
    sqlx::query("DELETE FROM mailbox_corrections WHERE tenant_id=$1 AND correction_id=$2")
        .bind(&original.tenant_id)
        .bind(&correction)
        .execute(&mut **tx)
        .await
        .unwrap();
    let parents: (bool,bool) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2),EXISTS(SELECT 1 FROM mailbox_answers WHERE tenant_id=$1 AND report_event_id=$2)")
        .bind(&original.tenant_id).bind(&event).fetch_one(&mut **tx).await.unwrap();
    assert_eq!(
        parents,
        (true, true),
        "child cleanup preserves original history"
    );
    println!(
        "mailbox correction storage witness: original unknown answer/audit/once/time binding; immutable correction; receipt/accounting/full hold unchanged; tenant export matched the new correction and {} pre-existing corrections in the other tenant; acyclic parent order; child cleanup preserves parents; rollback-only DATA not live admission/publication",
        expected_foreign.len()
    );
}
