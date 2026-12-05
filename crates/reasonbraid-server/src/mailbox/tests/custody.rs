//! Real tenant transfer of private history, never node/lease/host qualification.

use super::{ledger, pending, reservation, settlement};
use crate::authority::{
    transaction::{acquire_in_tx, transact_with_error, Limits},
    GuardMode,
};
use crate::{site_authority, tenant_export};
use reasonbraid_core::{
    DelegationConstraints, EventId, GrantSubject, HostId, MailboxCommandId, MailboxMessageRef,
    MailboxReport, TargetSelector, TenantId,
};
use serde_json::Value;
use settlement::report::{self, correction};
use sqlx::PgPool;

async fn original(pool: &PgPool, tenant: TenantId, state: &str) -> reservation::Stored {
    sqlx::query_as("SELECT c.*,l.root_message_id FROM mailbox_commands c JOIN mailbox_message_lineage l ON (l.tenant_id,l.message_id,l.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) JOIN mailbox_command_accounting a ON (a.tenant_id,a.command_id)=(c.tenant_id,c.command_id) WHERE c.tenant_id=$1 AND a.state=$2 ORDER BY c.command_id LIMIT 1")
        .bind(tenant.to_string()).bind(state).fetch_one(pool).await.unwrap()
}

async fn summary(pool: &PgPool, tenant: TenantId) -> Value {
    serde_json::to_value(
        ledger::usage::read_in_tx(pool, &tenant.to_string())
            .await
            .unwrap(),
    )
    .unwrap()
}

async fn no_imported_owner(pool: &PgPool, tenant: TenantId) {
    let stored = original(pool, tenant, "offered").await;
    let input = MailboxMessageRef::new(stored.input_message_id.clone()).unwrap();
    let mut request = reservation::Request {
        tenant,
        recipient: stored.recipient_role.parse().unwrap(),
        input: &input,
        command: stored.command_id.parse().unwrap(),
        node: stored.node_id.parse().unwrap(),
        lease_epoch: stored.lease_epoch,
        not_after: stored.expires_at,
    };
    let mut tx = crate::db::begin(pool).await.unwrap();
    assert!(
        matches!(pending::reserve_in_tx(&mut tx, &request).await.unwrap(),
        pending::PendingOutcome::Other(reservation::Outcome::Existing(found)) if found == stored),
        "carried selectors return history, never a new private Pending"
    );
    request.command = MailboxCommandId::new();
    assert!(
        matches!(
            pending::reserve_in_tx(&mut tx, &request).await.unwrap(),
            pending::PendingOutcome::Other(reservation::Outcome::Refused(
                reservation::Refusal::AlreadyAdmitted
            ))
        ),
        "changing the physical id cannot readmit an imported logical handling"
    );
    tx.rollback().await.unwrap();
}

async fn missing_answer(pool: &PgPool, tenant: TenantId) {
    let stored = original(pool, tenant, "answered").await;
    let row: Value = sqlx::query_scalar(
        "SELECT to_jsonb(r) FROM mailbox_report_receipts r WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(tenant.to_string())
    .bind(&stored.command_id)
    .fetch_one(pool)
    .await
    .unwrap();
    let report =
        MailboxReport::from_json_slice(row["report_json"].as_str().unwrap().as_bytes()).unwrap();
    let context = report::Context {
        scope: settlement::Scope {
            tenant,
            node: stored.node_id.parse().unwrap(),
        },
        event: row["event_id"].as_str().unwrap().parse().unwrap(),
        lease_epoch: row["accepted_lease_epoch"].as_i64().unwrap() + 1,
        channel_version: row["channel_version"].as_i64().unwrap(),
        authz_ref: row["authz_ref"].as_str().unwrap().parse().unwrap(),
    };
    let mut tx = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut tx, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    assert!(
        matches!(
            report::accept_in_tx(
                &mut tx,
                &context,
                &report,
                settlement::Disposition::ReportOnly
            )
            .await
            .unwrap(),
            report::Outcome::Existing(_)
        ),
        "complete imported history retains its first report even at a newer transport epoch"
    );
    sqlx::query("DELETE FROM mailbox_answers WHERE tenant_id=$1 AND report_event_id=$2")
        .bind(tenant.to_string())
        .bind(context.event.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    assert_eq!(
        report::accept_in_tx(
            &mut tx,
            &context,
            &report,
            settlement::Disposition::ReportOnly
        )
        .await
        .unwrap(),
        report::Outcome::Refused(report::Refusal::Incomplete),
        "an imported answered receipt cannot repair its missing answer child"
    );
    let conservative = ledger::totals(
        &mut tx,
        &stored.tenant_id,
        &stored.recipient_role,
        &stored.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(conservative.root_open, 1);
    assert!(
        conservative.root.calls >= stored.held.calls
            && conservative.root.input_tokens >= stored.held.input_tokens
            && conservative.root.output_tokens >= stored.held.output_tokens
            && conservative.root.wall_clock_seconds >= stored.held.wall_clock_seconds,
        "incomplete known history retains at least every original held dimension"
    );
    let missing: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM mailbox_answers WHERE tenant_id=$1 AND report_event_id=$2",
    )
    .bind(tenant.to_string())
    .bind(context.event.to_string())
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(missing, 0, "replay did not repair an absent child");
    tx.rollback().await.unwrap();
}

async fn missing_correction_effect(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
) {
    let row: Value =
        sqlx::query_scalar("SELECT to_jsonb(c) FROM mailbox_corrections c WHERE tenant_id=$1")
            .bind(tenant.to_string())
            .fetch_one(pool)
            .await
            .unwrap();
    let baseline = summary(pool, tenant).await;
    let caller = administrator.clone();
    let delegation = DelegationConstraints {
        on_behalf_of: role.clone(),
        scope: TargetSelector::TenantWide,
        purpose: Some("Replay imported saved-answer history".into()),
    };
    let result: Result<(), correction::Error> = transact_with_error(pool, &[(tenant, GuardMode::Exclusive)], Limits::default(), move |context| Box::pin(async move {
        let request = correction::Request {
            tenant, principal: &caller, delegation: Some(&delegation),
            event: row["report_event_id"].as_str().unwrap().parse().unwrap(),
            correction: row["correction_id"].as_str().unwrap().parse().unwrap(),
            reason: &reasonbraid_core::AdministrativeReason::new(row["submitted_reason"].as_str().unwrap()).unwrap(),
        };
        assert!(matches!(correction::publish_in_tx(context, &request).await?, correction::Outcome::Existing(_)),
            "complete carried correction requires actual current caller conjunction and unchanged Applied history");
        sqlx::query("DELETE FROM administrative_effects WHERE tenant_id=$1 AND record_id=$2")
            .bind(tenant.to_string()).bind(row["authz_ref"].as_str().unwrap()).execute(context.connection(tenant, GuardMode::Exclusive)?).await?;
        assert!(matches!(correction::publish_in_tx(context, &request).await?, correction::Outcome::Refused {reason: correction::Refusal::Incomplete, ..}),
            "carried correction metadata cannot replace its missing Applied effect");
        let inside = ledger::usage::read_in_tx(context.connection(tenant, GuardMode::Exclusive)?, &tenant.to_string()).await.unwrap();
        assert_eq!(serde_json::to_value(inside).unwrap(), baseline, "missing correction effect never releases the original unknown hold");
        Err(correction::Error::RollbackRequired)
    })).await;
    assert!(matches!(result, Err(correction::Error::RollbackRequired)));
}

pub(crate) async fn transfer_history(
    pool: &PgPool,
    tenant: TenantId,
    role: &GrantSubject,
    administrator: &GrantSubject,
) {
    let stored = original(pool, tenant, "offered").await;
    let mut tx = crate::db::begin(pool).await.unwrap();
    acquire_in_tx(&mut tx, tenant, GuardMode::Exclusive)
        .await
        .unwrap();
    let host = HostId::new().to_string();
    // Explicit source-local storage DATA only. No enrollment, credential,
    // role_execution, live lease, original claim producer or host proof.
    sqlx::query("INSERT INTO hosts(host_id,tenant_id) VALUES($1,$2)")
        .bind(&host)
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO nodes(node_id,host_id,tenant_id) VALUES($1,$2,$3)")
        .bind(&stored.node_id)
        .bind(&host)
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_local_bindings(command_id,tenant_id,node_id,lease_epoch,bound_at) SELECT command_id,tenant_id,node_id,lease_epoch,issued_at FROM mailbox_commands WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant.to_string()).bind(&stored.command_id).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO mailbox_claim_receipts(request_id,tenant_id,recipient_role,node_id,issuing_lease_epoch,channel_version,request_fingerprint,authz_ref,result,command_id,decided_at) SELECT $3,tenant_id,recipient_role,node_id,lease_epoch,9,sha256(convert_to(command_id,'UTF8')),authz_ref,'offered',command_id,issued_at FROM mailbox_commands WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant.to_string()).bind(&stored.command_id).bind(EventId::new().to_string()).execute(&mut *tx).await.unwrap();
    // Portable ordering DATA only, with an original actual H trace. This is
    // not the current-caller writer or permission/host-custody qualification.
    sqlx::query("INSERT INTO mailbox_scan_positions(tenant_id,recipient_role,cursor_created_at,cursor_message_id,authz_ref) SELECT c.tenant_id,c.recipient_role,m.created_at,m.message_id,c.authz_ref FROM mailbox_commands c JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) WHERE c.tenant_id=$1 AND c.command_id=$2")
        .bind(tenant.to_string()).bind(&stored.command_id).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let before = summary(pool, tenant).await;
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-custody", "identities").unwrap();
    let a_identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("a.pk8")).unwrap();
    let reason = |text: &str| site_authority::Reason::new(text).unwrap();
    let (_, bytes) = site_authority::export_tenant(
        pool,
        &tenant.to_string(),
        &a_identity,
        &reason("Carry original mailbox history to another site"),
    )
    .await
    .unwrap();
    let bundle: Value = serde_json::from_slice(&bytes).unwrap();
    let rows = bundle["rows"].as_object().unwrap();
    assert_eq!(
        rows.get("mailbox_broadcast_receipts"),
        Some(&Value::Array(Vec::new())),
        "this private command fixture carries the broadcast table without broadcast history"
    );
    let custody: Vec<_> = rows
        .iter()
        .filter(|(name, _)| {
            name.starts_with("mailbox_") && name.as_str() != "mailbox_broadcast_receipts"
        })
        .collect();
    assert_eq!(custody.len(), 12);
    for (name, rows) in custody {
        assert!(
            !rows.as_array().unwrap().is_empty(),
            "focused carried fixture must exercise {name}"
        );
    }
    assert!(bundle["rows"].get("mailbox_local_bindings").is_none());

    // Same ownership pattern as tenant_import's published two-site control:
    // a fresh generated DB on the runner's already verified disposable server.
    let site_b = format!("rb_mailbox_site_b_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE DATABASE {site_b}"))
        .execute(pool)
        .await
        .unwrap();
    let b = PgPool::connect_with((*pool.connect_options()).clone().database(&site_b))
        .await
        .unwrap();
    sqlx::migrate!("../../migrations").run(&b).await.unwrap();
    site_authority::trust_exporter(
        &b,
        &a_identity.public_key(),
        &reason("Explicitly trust the source export identity"),
    )
    .await
    .unwrap();
    let receipt = site_authority::import_tenant(
        &b,
        &bytes,
        &reason("Import the original mailbox custody history"),
    )
    .await
    .expect("complete mailbox custody imports through the operator act");
    assert_eq!(receipt.result["digest"], bundle["digest"]);
    let b_identity = tenant_export::ExportIdentity::load_or_create(&fixture.join("b.pk8")).unwrap();
    let (_, again) = site_authority::export_tenant(
        &b,
        &tenant.to_string(),
        &b_identity,
        &reason("Re-export imported mailbox history"),
    )
    .await
    .unwrap();
    let again: Value = serde_json::from_slice(&again).unwrap();
    assert_eq!(again["rows"], bundle["rows"], "all original ids, bytes, fingerprints, epochs, times, policies, charges and effects survive exactly");
    assert_eq!(again["manifest"]["tables"], bundle["manifest"]["tables"]);
    assert_ne!(
        again["manifest"]["exporter_key"],
        bundle["manifest"]["exporter_key"]
    );
    let local: (i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_local_bindings WHERE tenant_id=$1),(SELECT count(*) FROM nodes WHERE tenant_id=$1),(SELECT count(*) FROM hosts WHERE tenant_id=$1)")
        .bind(tenant.to_string()).fetch_one(&b).await.unwrap();
    assert_eq!(
        local,
        (0, 0, 0),
        "source-local binding and host/node rows never arrive"
    );
    assert_eq!(summary(&b, tenant).await, before);
    assert_eq!(
        original(&b, tenant, "offered").await,
        stored,
        "the imported command keeps the original stored window and metadata"
    );
    no_imported_owner(&b, tenant).await;
    missing_answer(&b, tenant).await;
    missing_correction_effect(&b, tenant, role, administrator).await;
    assert_eq!(
        summary(&b, tenant).await,
        before,
        "whole rollback preserves imported history and unknown holds"
    );
    assert_eq!(
        tenant_export::collect(&b, &tenant.to_string())
            .await
            .unwrap(),
        tenant_export::collect(pool, &tenant.to_string())
            .await
            .unwrap(),
        "focused refusals and lookups made no history repairs"
    );
    b.close().await;
    sqlx::query(&format!("DROP DATABASE {site_b}"))
        .execute(pool)
        .await
        .unwrap();
    println!("mailbox custody witness: twelve nonempty private custody tables and empty broadcast receipt table exact; scan ordering DATA carried; local binding/node/host excluded; no imported Pending; missing answer/effect refused without repair or unknown credit; owned destination closed and removed");
}
