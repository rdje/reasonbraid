//! Execution-key DATA compatibility, not a credential/lease/host assertion.

use super::*;
use crate::mailbox::{receipt, settlement};
use reasonbraid_core::{
    HostId, MailboxFailureReason, MailboxOutcome, MailboxReport, ProviderAttemptId,
};
use time::OffsetDateTime;

pub(super) async fn preserve_local_role_key(pool: &PgPool, original: &Request<'_>) {
    let tenant = original.tenant.to_string();
    let recipient = original.recipient.to_string();
    let before = count(pool, &tenant).await;
    let nodes_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM nodes WHERE node_id=$1 AND tenant_id=$2")
            .bind(&recipient)
            .bind(&tenant)
            .fetch_one(pool)
            .await
            .unwrap();
    let mut tx = crate::db::begin(pool).await.unwrap();
    authority::transaction::acquire_in_tx(
        &mut tx,
        original.tenant,
        authority::GuardMode::Exclusive,
    )
    .await
    .unwrap();
    if nodes_before == 0 {
        let host = HostId::new().to_string();
        sqlx::query("INSERT INTO hosts(host_id,tenant_id,name) VALUES($1,$2,$3)")
            .bind(&host)
            .bind(&tenant)
            .bind(format!("mailbox-key-{host}"))
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO nodes(node_id,host_id,tenant_id) VALUES($1,$2,$3)")
            .bind(&recipient)
            .bind(&host)
            .bind(&tenant)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    let actual:String=sqlx::query_scalar("SELECT re.node_id FROM role_execution re JOIN nodes n ON n.node_id=re.node_id AND n.tenant_id=re.tenant_id WHERE re.role_id=$1 AND re.tenant_id=$2 AND NOT EXISTS(SELECT 1 FROM card_imports ci WHERE ci.role_id=re.role_id)")
        .bind(&recipient).bind(&tenant).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(actual, recipient);
    assert!(
        actual.parse::<NodeId>().is_err(),
        "unrelated public NodeId family must remain strict"
    );
    println!("execution key mapping witness: local Role maps to its registered rol_ node key; core nod_ family correctly refuses it");
    let request = Request {
        command: MailboxCommandId::new(),
        node: actual
            .parse()
            .expect("private reservation must represent the actual local-role execution key"),
        ..original.clone()
    };
    let creating_xid: i64 = sqlx::query_scalar("SELECT txid_current()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &request).await.unwrap() else {
        panic!("fresh original local-role reservation")
    };
    let stored = private.stored().clone();
    assert_eq!(stored.node_id, actual);
    // This is a rollback-only schema fixture, not the future guarded original
    // claim writer and never evidence of a live lease or producer ownership.
    let OriginalExposureOutcome::Exposed(mut exposure) = private.expose_original().await.unwrap()
    else {
        panic!("actual original local-role exposure")
    };
    assert_eq!(exposure.stored(), &stored);
    let exposure_at = exposure.exposed_at();
    assert!(exposure_at >= stored.issued_at);
    assert!(exposure_at < stored.expires_at);
    assert_eq!(exposure_at.unix_nanoseconds() % 1_000, 0);
    let retained_xid: i64 = sqlx::query_scalar("SELECT txid_current()")
        .fetch_one(&mut **exposure.transaction())
        .await
        .unwrap();
    assert_eq!(
        retained_xid, creating_xid,
        "retained original must lend its creating transaction"
    );
    assert_eq!(
        count(pool, &tenant).await,
        before,
        "another connection cannot see the provisional command"
    );
    let actual_exposure: (String,Option<OffsetDateTime>) = sqlx::query_as(
        "SELECT state,exposed_at FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    ).bind(&tenant).bind(&stored.command_id).fetch_one(&mut **exposure.transaction()).await.unwrap();
    assert_eq!(
        (
            actual_exposure.0.as_str(),
            actual_exposure.1.map(OffsetDateTime::unix_timestamp_nanos)
        ),
        ("offered", Some(exposure_at.unix_nanoseconds())),
        "retained event requires an actual exposure write, not fabricated metadata"
    );
    sqlx::query("INSERT INTO mailbox_local_bindings(command_id,tenant_id,node_id,lease_epoch,bound_at) VALUES($1,$2,$3,$4,$5)")
        .bind(&stored.command_id).bind(&tenant).bind(&actual).bind(stored.lease_epoch)
        .bind(crate::db::encode_utc_timestamp(stored.issued_at).unwrap())
        .execute(&mut **exposure.transaction()).await.unwrap();
    let offered = exposure.into_metadata();
    assert_eq!(offered.original, stored);
    assert_eq!(offered.exposed_at, exposure_at);
    println!("retained original exposure witness: txid={creating_xid}, same creating transaction, exact SQL stamp/key/scope and uncommitted visibility; one-way metadata, no BODY/caller/host permission");
    let bound: String = sqlx::query_scalar(
        "SELECT node_id FROM mailbox_local_bindings WHERE command_id=$1 AND tenant_id=$2",
    )
    .bind(&stored.command_id)
    .bind(&tenant)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(bound, actual);
    let receipt_scope = receipt::Scope {
        tenant: original.tenant,
        node: actual
            .parse()
            .expect("receipt must preserve the same actual key"),
        command: stored.command_id.parse().unwrap(),
    };
    assert!(matches!(
        receipt::record_in_tx(&mut tx, &receipt_scope)
            .await
            .unwrap(),
        receipt::Outcome::Recorded(_)
    ));
    assert_eq!(offered.original.node_id, actual);
    let report = MailboxReport {
        command_id: stored.command_id.parse().unwrap(),
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: None,
    };
    let scope = settlement::Scope {
        tenant: original.tenant,
        node: actual
            .parse()
            .expect("settlement must preserve the same actual key"),
    };
    assert!(matches!(
        settlement::close_in_tx(
            &mut tx,
            &scope,
            &report,
            settlement::Disposition::ReportOnly
        )
        .await
        .unwrap(),
        settlement::Outcome::Applied(_)
    ));
    tx.rollback().await.unwrap();
    assert_eq!(count(pool, &tenant).await, before);
    let nodes_after: i64 =
        sqlx::query_scalar("SELECT count(*) FROM nodes WHERE node_id=$1 AND tenant_id=$2")
            .bind(&recipient)
            .bind(&tenant)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(nodes_after, nodes_before);
    println!("execution key data witness: actual registered local-role key retained through original reservation/readback, structural local binding, transport receipt and settlement; whole fixture rolled back, no alias node/authentication/custody claim");
}
