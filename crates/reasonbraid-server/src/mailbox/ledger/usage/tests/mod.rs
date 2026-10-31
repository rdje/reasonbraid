//! Actual admitted HTTP inspection over controlled mailbox/thread histories.

use super::*;
use crate::authority::{transaction::acquire_in_tx, GuardMode};
use crate::mailbox::settlement::report::publication::tests::{configure, offer, source};
use crate::mailbox::{
    ledger,
    settlement::{
        self,
        report::{self, Context, Outcome},
    },
};
use reasonbraid_core::{
    actor_handle_for_subject, EventId, GrantSubject, MailboxFailureReason, MailboxOutcome,
    MailboxReport, ProviderAttemptId, TenantId,
};
use serde_json::{json, Value};
use sqlx::PgPool;

async fn get(
    transport: (&reqwest::Client, &str),
    tenant: TenantId,
    principal: &GrantSubject,
) -> (u16, Value) {
    let response = transport
        .0
        .get(format!("{}/v1/admin/usage?tenant_id={tenant}", transport.1))
        .header(crate::PRINCIPAL_HEADER, principal.id_string())
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    assert!(
        response
            .headers()
            .contains_key("x-reasonbraid-authorization"),
        "actual inspection has its separate admission receipt"
    );
    (status, response.json().await.unwrap())
}

pub(crate) async fn inspect_usage(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
    peer: &str,
    transport: (&reqwest::Client, &str),
) {
    let mut fixture = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut fixture, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    // Refresh ONLY controlled Role Handle windows after prior actual expiry
    // control; this is not live issuance or an original host completion proof.
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '1 hour' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 AND actions @> '[\"message_handle\"]'::jsonb")
        .bind(tenant.to_string()).bind(role.id_string()).execute(&mut *fixture).await.unwrap();
    fixture.commit().await.unwrap();
    let audit:String=sqlx::query_scalar("SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND actor=$2 AND action='message_send' AND decision='allowed' LIMIT 1")
        .bind(tenant.to_string()).bind(actor_handle_for_subject(role).to_string()).fetch_one(pool).await.unwrap();
    configure(pool, tenant, &role.id_string(), 16, &audit, false).await;
    let input = source(
        transport,
        peer,
        &role.id_string(),
        "usage-known-overrun-original",
    )
    .await;
    let original = offer(pool, tenant, role, &input).await;
    let report = MailboxReport {
        command_id: original.command_id.parse().unwrap(),
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(11),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    };
    let mut tx = crate::db::begin(pool).await.unwrap();
    assert!(matches!(
        report::accept_in_tx(
            &mut tx,
            &Context {
                scope: settlement::Scope {
                    tenant,
                    node: original.node_id.parse().unwrap()
                },
                event: EventId::new(),
                lease_epoch: 1,
                channel_version: 9,
                authz_ref: original.authz_ref.parse().unwrap(),
            },
            &report,
            settlement::Disposition::ReportOnly
        )
        .await
        .unwrap(),
        Outcome::Recorded(_)
    ));
    tx.commit().await.unwrap();
    let (status, usage) = get(transport, tenant, administrator).await;
    assert_eq!(status, 200, "{usage}");
    assert_eq!(usage["aggregate"]["held"],json!({"calls":4,"input_tokens":3,"output_tokens":3,"wall_clock_seconds":3}),"combined aggregate includes actual active thread hold and all conservative mailbox holds: {usage}");
    assert_eq!(
        usage["aggregate"]["settled"],
        json!({"calls":0,"input_tokens":14,"output_tokens":3,"wall_clock_seconds":3})
    );
    assert_eq!(
        usage["aggregate"]["overrun"],
        json!({"calls":0,"input_tokens":10,"output_tokens":0,"wall_clock_seconds":0})
    );
    let mailbox = &usage["mailbox"];
    assert_eq!(
        mailbox["command_counts"],
        json!({"total":7,"holding":3,"settled":4,"released":0,"accounting_missing":0,"accounting_invalid":0})
    );
    assert_eq!(
        mailbox["effective"],
        json!({"calls":3,"input_tokens":17,"output_tokens":6,"wall_clock_seconds":6})
    );
    assert_eq!(
        mailbox["observations"]["reported_sum"],
        json!({"calls":0,"input_tokens":11,"output_tokens":4,"wall_clock_seconds":4})
    );
    assert_eq!(
        mailbox["observations"]["reported_commands"],
        json!({"calls":6,"input_tokens":2,"output_tokens":6,"wall_clock_seconds":6})
    );
    assert_eq!(
        mailbox["observations"]["unreported_commands"],
        json!({"calls":1,"input_tokens":5,"output_tokens":1,"wall_clock_seconds":1})
    );
    assert_eq!(
        serde_json::to_value(
            ledger::tenant_total_in_tx(pool, &tenant.to_string())
                .await
                .unwrap()
        )
        .unwrap(),
        mailbox["effective"],
        "inspection and actual breaker use the same per-command amount rule"
    );
    let thread_calls: u64 = usage["threads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|thread| thread["held"]["calls"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(
        thread_calls, 1,
        "mailbox amounts never appear as dummy thread entries"
    );
    let (status, denied) = get(transport, tenant, role).await;
    assert_eq!(status, 403, "{denied}");
    assert!(denied.get("mailbox").is_none() && denied.get("aggregate").is_none());
    let enrolled: Value = transport
        .0
        .post(format!("{}/v1/enrollments", transport.1))
        .json(&json!({"kind":"human","name":"usage-foreign-scope"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let foreign = GrantSubject::Human(enrolled["principal_id"].as_str().unwrap().parse().unwrap());
    let foreign_tenant = enrolled["tenant_id"].as_str().unwrap().parse().unwrap();
    let (status, denied) = get(transport, tenant, &foreign).await;
    assert_eq!(status, 403, "{denied}");
    assert!(denied.get("mailbox").is_none() && denied.get("aggregate").is_none());
    let (status, empty) = get(transport, foreign_tenant, &foreign).await;
    assert_eq!(status, 200);
    assert_eq!(empty["mailbox"]["command_counts"]["total"], 0);
    assert!(
        empty["aggregate"]["held"]["calls"].is_null(),
        "empty mailbox keeps original thread-only unknown/unmetered representation"
    );

    // Old persisted JSON has no typed SQL dimensions constraint. Its authorized
    // inspection must return a scoped error rather than panic or guess totals.
    let target: (String, String) = sqlx::query_as(
        "SELECT ceiling_id,thread_id FROM budget_ceilings WHERE tenant_id=$1 LIMIT 1",
    )
    .bind(tenant.to_string())
    .fetch_one(pool)
    .await
    .unwrap();
    let invalid = format!("res_{}", uuid::Uuid::now_v7().simple());
    sqlx::query("INSERT INTO budget_reservations (reservation_id,ceiling_id,tenant_id,thread_id,dimensions,status,expires_at,created_at) VALUES($1,$2,$3,$4,$5,'active',clock_timestamp()+interval '1 hour',clock_timestamp())")
        .bind(&invalid).bind(&target.0).bind(tenant.to_string()).bind(&target.1).bind(json!({"calls":"not a count"})).execute(pool).await.unwrap();
    let (status, error) = get(transport, tenant, administrator).await;
    assert_eq!(
        status, 500,
        "malformed own-tenant data is an error, not a panic or total: {error}"
    );
    assert!(error.get("aggregate").is_none() && error.get("mailbox").is_none());
    let (status, empty) = get(transport, foreign_tenant, &foreign).await;
    assert_eq!(
        status, 200,
        "foreign malformed ledger never poisons authorized own scope: {empty}"
    );
    sqlx::query("DELETE FROM budget_reservations WHERE reservation_id=$1 AND tenant_id=$2")
        .bind(invalid)
        .bind(tenant.to_string())
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        get(transport, tenant, administrator).await.1["mailbox"],
        usage["mailbox"],
        "inspection mutates no original command/accounting/report data"
    );
    println!("mailbox usage witness: actual tenant-admin HTTP scope, aggregate held/known charge/overrun match shared amounts, known zero/missing/overrun and sticky unknown, independent reported/unreported counters, no dummy thread, denied own Role/foreign and empty own scope, malformed stored data errors without panic or leaked totals");
}
