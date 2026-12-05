//! Owned PG controls; policy/grant SQL below is fixture configuration, not a
//! legitimate administrative issuer, node, lease or execution-host qualification.
use super::*;
use crate::authority;
use reasonbraid_core::{
    actor_handle_for_subject, AuthorityGrant, GrantAction, GrantStatus, GrantSubject,
    MailboxCommandId, MailboxMessageRef, MailboxResources, NodeId, RiskClass, TargetSelector,
    UtcTimestamp,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

#[path = "tests/execution_key.rs"]
mod execution_key;

fn amount(n: u64) -> Value {
    json!({"calls":n,"input_tokens":n,"output_tokens":n,"wall_clock_seconds":n})
}

async fn enroll(client: &reqwest::Client, base: &str, body: Value) -> Value {
    let response = client
        .post(format!("{base}/v1/enrollments"))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}

async fn source(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    recipient: &str,
    key: &str,
) -> MailboxMessageRef {
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":recipient,"kind":"question","body":"private original é🦀","idempotency_key":key}))
        .send().await.unwrap();
    assert_eq!(response.status(), 201);
    let body: Value = response.json().await.unwrap();
    MailboxMessageRef::new(body["message_id"].as_str().unwrap()).unwrap()
}

async fn count(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn counted(tx: &mut Transaction<'_, Postgres>, original: &Stored, n: u64) {
    let totals = super::super::ledger::totals(
        tx,
        &original.tenant_id,
        &original.recipient_role,
        &original.root_message_id,
    )
    .await
    .unwrap();
    let expected: MailboxResources = serde_json::from_value(amount(n)).unwrap();
    assert_eq!(totals.recipient, expected);
    assert_eq!(totals.root, expected);
    assert_eq!((totals.recipient_open, totals.root_open), (n, n));
}

async fn after_expiry(pool: &PgPool, expires: UtcTimestamp) {
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        let at: OffsetDateTime = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(pool)
            .await
            .unwrap();
        if at.unix_timestamp_nanos() >= expires.unix_nanoseconds() {
            return;
        }
        assert!(Instant::now() < limit, "owned short command must expire");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn only_original_private_operation_can_release() {
    let Some(pool) = super::pg_test_support::pool().await else {
        return;
    };
    println!("mailbox private release control: owned PostgreSQL connected");
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let admin = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"private-owner-control"}),
    )
    .await;
    let tenant = admin["tenant_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"private-sender","tenant_id":tenant}),
    )
    .await;
    let recipient = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"private-recipient","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let recipient = recipient["principal_id"].as_str().unwrap();
    let first = source(&client, &base, sender, recipient, "private-first").await;
    let actor = actor_handle_for_subject(&GrantSubject::Role(sender.parse().unwrap())).to_string();
    let audit:String=sqlx::query_scalar("SELECT record_id FROM authorization_records WHERE tenant_id=$1 AND actor=$2 AND action='message_send' AND decision='allowed' ORDER BY decided_at LIMIT 1")
        .bind(tenant).bind(actor).fetch_one(&pool).await.unwrap();
    sqlx::query("INSERT INTO mailbox_policy_versions (tenant_id,recipient_role,policy_version,enabled,total_dimensions,per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at) VALUES($1,$2,1,TRUE,$3,$3,$3,1,1,clock_timestamp()-interval '1 hour',clock_timestamp()+interval '1 hour',$4,clock_timestamp())")
        .bind(tenant).bind(recipient).bind(amount(1)).bind(&audit).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mailbox_allocations VALUES($1,$2,1,clock_timestamp(),clock_timestamp())",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    let mut request = Request {
        tenant: tenant.parse().unwrap(),
        recipient: recipient.parse().unwrap(),
        input: &first,
        command: MailboxCommandId::new(),
        node: NodeId::new().into(),
        lease_epoch: 1,
        not_after: UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
    };
    let mut denied = crate::db::begin(&pool).await.unwrap();
    assert!(matches!(
        reserve_in_tx(&mut denied, &request).await.unwrap(),
        PendingOutcome::Other(Outcome::Refused(reservation::Refusal::Authorization { .. }))
    ));
    denied.commit().await.unwrap();
    assert_eq!(count(&pool, tenant).await, 0);
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || '[\"message_handle\"]'::jsonb WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("private-owner-{recipient}"),
        boundary_id: boundary,
        tenant_id: request.tenant,
        issuer: admin["principal_id"].as_str().unwrap().parse().unwrap(),
        subject: GrantSubject::Role(request.recipient),
        actions: vec![GrantAction::MessageHandle],
        selector: TargetSelector::TenantWide,
        risk_ceiling: RiskClass::Low,
        spend_limits: None,
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: UtcTimestamp::now(),
        expires_at: UtcTimestamp::now().checked_add_millis(1_800_000).unwrap(),
        status: GrantStatus::Active,
    };
    authority::create_grant(&pool, &grant).await.unwrap();

    execution_key::preserve_local_role_key(&pool, &request).await;

    let mut tx = crate::db::begin(&pool).await.unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &request).await.unwrap() else {
        panic!("fresh private reservation")
    };
    let data = private.stored().clone();
    assert_eq!(count(&pool, tenant).await, 0);
    let released = private.release_unexposed().await.unwrap();
    assert_eq!(released.command_id, data.command_id);
    assert_eq!(released.reservation_id, data.reservation_id);
    assert_eq!(released.closed_at.unix_nanoseconds() % 1_000, 0);
    counted(&mut tx, &data, 0).await;
    assert_eq!(count(&pool, tenant).await, 0);
    tx.rollback().await.unwrap();
    assert_eq!(count(&pool, tenant).await, 0);

    // Ownership is the actual still-private operation, not a clock shortcut.
    request.not_after = UtcTimestamp::now().checked_add_millis(2_000).unwrap();
    let mut tx = crate::db::begin(&pool).await.unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &request).await.unwrap() else {
        panic!("fresh expiring private reservation")
    };
    let data = private.stored().clone();
    after_expiry(&pool, data.expires_at).await;
    let released = private.release_unexposed().await.unwrap();
    assert!(released.closed_at >= data.expires_at);
    let closed_at: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT closed_at FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(tenant)
    .bind(&data.command_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(
        released.closed_at.unix_nanoseconds(),
        closed_at.unix_timestamp_nanos()
    );
    counted(&mut tx, &data, 0).await;
    let valid:bool=sqlx::query_scalar("SELECT accounting_valid AND state='released_unexposed' AND exposed_at IS NULL AND received_at IS NULL AND effective_dimensions=$3 FROM mailbox_accounting_effective WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant).bind(&data.command_id).bind(amount(0)).fetch_one(&mut *tx).await.unwrap();
    assert!(valid);
    tx.commit().await.unwrap();
    let ack: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(tenant)
    .bind(first.as_str())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(ack);
    let mut tx = crate::db::begin(&pool).await.unwrap();
    assert!(
        matches!(reserve_in_tx(&mut tx,&request).await.unwrap(),PendingOutcome::Other(Outcome::Existing(existing)) if existing==data)
    );
    let different = Request {
        command: MailboxCommandId::new(),
        ..request.clone()
    };
    assert!(matches!(
        reserve_in_tx(&mut tx, &different).await.unwrap(),
        PendingOutcome::Other(Outcome::Refused(reservation::Refusal::AlreadyAdmitted))
    ));
    tx.commit().await.unwrap();
    assert_eq!(count(&pool, tenant).await, 1);

    let second = source(&client, &base, sender, recipient, "private-second").await;
    let second_request = Request {
        input: &second,
        command: MailboxCommandId::new(),
        not_after: UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
        ..request.clone()
    };
    // Owned defensive-state fixtures inside this module, no public test seam.
    for exposed in [true, false] {
        let mut tx = crate::db::begin(&pool).await.unwrap();
        let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &second_request).await.unwrap()
        else {
            panic!("fresh defensive private reservation")
        };
        let original = private.stored().clone();
        if exposed {
            sqlx::query("UPDATE mailbox_command_accounting SET state='offered',exposed_at=clock_timestamp() WHERE tenant_id=$1 AND command_id=$2")
                .bind(tenant).bind(&original.command_id).execute(&mut **private.tx).await.unwrap();
        } else {
            sqlx::query(
                "DELETE FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
            )
            .bind(tenant)
            .bind(&original.command_id)
            .execute(&mut **private.tx)
            .await
            .unwrap();
        }
        assert!(matches!(
            private.release_unexposed().await.unwrap_err(),
            sqlx::Error::Protocol(_)
        ));
        counted(&mut tx, &original, 1).await;
        tx.rollback().await.unwrap();
        assert_eq!(count(&pool, tenant).await, 1);
    }

    // Both interfaces preserve the SAME original on a confirmed closed window.
    for retained in [false, true] {
        let closed_request = Request {
            not_after: UtcTimestamp::now().checked_add_millis(2_000).unwrap(),
            ..second_request.clone()
        };
        let mut tx = crate::db::begin(&pool).await.unwrap();
        let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &closed_request).await.unwrap()
        else {
            panic!("private closed-window exposure")
        };
        let original = private.stored().clone();
        after_expiry(&pool, original.expires_at).await;
        let private = if retained {
            let OriginalExposureOutcome::WindowClosed(private) =
                private.expose_original().await.unwrap()
            else {
                panic!("retained exposure must keep the expired original for cancellation")
            };
            private
        } else {
            let ExposureOutcome::WindowClosed(private) = private.expose().await.unwrap() else {
                panic!("metadata exposure must keep the expired original for cancellation")
            };
            private
        };
        assert_eq!(private.stored(), &original);
        private.release_unexposed().await.unwrap();
        counted(&mut tx, &original, 0).await;
        tx.rollback().await.unwrap();
        assert_eq!(count(&pool, tenant).await, 1);
    }

    let mut tx = crate::db::begin(&pool).await.unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &second_request).await.unwrap()
    else {
        panic!("private provisional exposure")
    };
    let original = private.stored().clone();
    let ExposureOutcome::Exposed(offered) = private.expose().await.unwrap() else {
        panic!("live original exposure")
    };
    assert_eq!(offered.original, original);
    assert!(offered.exposed_at >= original.issued_at);
    assert!(offered.exposed_at < original.expires_at);
    assert_eq!(offered.exposed_at.unix_nanoseconds() % 1_000, 0);
    counted(&mut tx, &original, 1).await;
    let actual:(String,OffsetDateTime,bool)=sqlx::query_as("SELECT state,exposed_at,received_at IS NULL AND closed_at IS NULL FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant).bind(&original.command_id).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(
        (actual.0.as_str(), actual.1.unix_timestamp_nanos(), actual.2),
        ("offered", offered.exposed_at.unix_nanoseconds(), true)
    );
    assert_eq!(count(&pool, tenant).await, 1);
    assert!(
        matches!(reserve_in_tx(&mut tx,&second_request).await.unwrap(),PendingOutcome::Other(Outcome::Existing(existing)) if existing==original)
    );
    tx.rollback().await.unwrap();
    assert_eq!(count(&pool, tenant).await, 1);

    // Deliberately discard the original operation and persist only its data.
    // Neither a parsed reserved marker nor a copied Stored value rebuilds it.
    let orphan_request = Request {
        not_after: UtcTimestamp::now().checked_add_millis(2_000).unwrap(),
        ..second_request
    };
    let mut tx = crate::db::begin(&pool).await.unwrap();
    let orphan = {
        let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &orphan_request).await.unwrap()
        else {
            panic!("fresh abandoned private reservation")
        };
        private.stored().clone()
    }; // deliberately lose the private operation, retaining metadata only
    tx.commit().await.unwrap();
    after_expiry(&pool, orphan.expires_at).await;
    let mut tx = crate::db::begin(&pool).await.unwrap();
    assert!(
        matches!(reserve_in_tx(&mut tx,&orphan_request).await.unwrap(),PendingOutcome::Other(Outcome::Existing(existing)) if existing==orphan)
    );
    counted(&mut tx, &orphan, 1).await;
    tx.commit().await.unwrap();
    let third = source(&client, &base, sender, recipient, "private-third").await;
    let next = Request {
        input: &third,
        command: MailboxCommandId::new(),
        not_after: UtcTimestamp::now().checked_add_millis(60_000).unwrap(),
        ..orphan_request
    };
    let mut tx = crate::db::begin(&pool).await.unwrap();
    assert!(matches!(
        reserve_in_tx(&mut tx, &next).await.unwrap(),
        PendingOutcome::Other(Outcome::Refused(reservation::Refusal::NoSlot(
            reservation::Scope::Recipient
        )))
    ));
    tx.commit().await.unwrap();
    assert_eq!(count(&pool, tenant).await, 2);
    // Explicit fixture headroom advance; no reset of prior roots or holds.
    sqlx::query("INSERT INTO mailbox_policy_versions (tenant_id,recipient_role,policy_version,enabled,total_dimensions,per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at) VALUES($1,$2,2,TRUE,$3,$4,$4,1,2,clock_timestamp()-interval '1 hour',clock_timestamp()+interval '1 hour',$5,clock_timestamp())")
        .bind(tenant).bind(recipient).bind(amount(2)).bind(amount(1)).bind(&audit).execute(&pool).await.unwrap();
    sqlx::query(
        "UPDATE mailbox_allocations SET policy_version=2 WHERE tenant_id=$1 AND recipient_role=$2",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    let offered_request = Request {
        not_after: UtcTimestamp::now().checked_add_millis(2_000).unwrap(),
        ..next
    };
    let mut tx = crate::db::begin(&pool).await.unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &offered_request).await.unwrap()
    else {
        panic!("fresh committed exposure")
    };
    let ExposureOutcome::Exposed(offered) = private.expose().await.unwrap() else {
        panic!("committed live exposure")
    };
    assert_eq!(offered.original.policy_version, 2);
    tx.commit().await.unwrap();
    after_expiry(&pool, offered.original.expires_at).await;
    let mut tx = crate::db::begin(&pool).await.unwrap();
    assert!(
        matches!(reserve_in_tx(&mut tx,&offered_request).await.unwrap(),PendingOutcome::Other(Outcome::Existing(existing)) if existing==offered.original)
    );
    let totals = super::super::ledger::totals(
        &mut tx,
        tenant,
        recipient,
        &offered.original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(totals.recipient, serde_json::from_value(amount(2)).unwrap());
    assert_eq!(totals.root, serde_json::from_value(amount(1)).unwrap());
    assert_eq!((totals.recipient_open, totals.root_open), (2, 1));
    let stamp:OffsetDateTime=sqlx::query_scalar("SELECT exposed_at FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 AND state='offered'")
        .bind(tenant).bind(&offered.original.command_id).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(
        stamp.unix_timestamp_nanos(),
        offered.exposed_at.unix_nanoseconds()
    );
    let ack: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(tenant)
    .bind(third.as_str())
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(ack);
    tx.commit().await.unwrap();
    super::super::settlement::tests::offered_rollback(&pool, &offered.original).await;
    // Transport bookkeeping only. Scope IDs are fixture data; authenticated
    // current node/lease/original-site proof remains the endpoint's later gate.
    use super::super::receipt as transport;
    let receipt_scope = transport::Scope {
        tenant: request.tenant,
        node: offered.original.node_id.parse().unwrap(),
        command: offered.original.command_id.parse().unwrap(),
    };
    let other = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"receipt-foreign-scope"}),
    )
    .await;
    for wrong in [
        transport::Scope {
            tenant: receipt_scope.tenant,
            node: NodeId::new().into(),
            command: receipt_scope.command,
        },
        transport::Scope {
            tenant: other["tenant_id"].as_str().unwrap().parse().unwrap(),
            node: receipt_scope.node,
            command: receipt_scope.command,
        },
    ] {
        let mut tx = crate::db::begin(&pool).await.unwrap();
        assert_eq!(
            transport::record_in_tx(&mut tx, &wrong).await.unwrap(),
            transport::Outcome::Refused(transport::Refusal::NotFound)
        );
        tx.commit().await.unwrap();
    }
    for (command, reason) in [
        (&data.command_id, transport::Refusal::Closed),
        (&orphan.command_id, transport::Refusal::NotExposed),
    ] {
        let scope = transport::Scope {
            tenant: receipt_scope.tenant,
            node: receipt_scope.node,
            command: command.parse().unwrap(),
        };
        let mut tx = crate::db::begin(&pool).await.unwrap();
        assert_eq!(
            transport::record_in_tx(&mut tx, &scope).await.unwrap(),
            transport::Outcome::Refused(reason)
        );
        tx.commit().await.unwrap();
    }
    // Explicit defensive fixture snapshots roll back, preserving real offered history.
    for missing in [true, false] {
        let mut tx = crate::db::begin(&pool).await.unwrap();
        if missing {
            sqlx::query(
                "DELETE FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
            )
            .bind(tenant)
            .bind(&offered.original.command_id)
            .execute(&mut *tx)
            .await
            .unwrap();
        } else {
            sqlx::query("UPDATE mailbox_command_accounting SET state='outcome_unknown',closed_at=clock_timestamp() WHERE tenant_id=$1 AND command_id=$2")
                .bind(tenant).bind(&offered.original.command_id).execute(&mut *tx).await.unwrap();
        }
        assert_eq!(
            transport::record_in_tx(&mut tx, &receipt_scope)
                .await
                .unwrap(),
            transport::Outcome::Refused(if missing {
                transport::Refusal::Incomplete
            } else {
                transport::Refusal::Closed
            })
        );
        tx.rollback().await.unwrap();
    }
    let mut tx = crate::db::begin(&pool).await.unwrap();
    let transport::Outcome::Recorded(provisional) =
        transport::record_in_tx(&mut tx, &receipt_scope)
            .await
            .unwrap()
    else {
        panic!("late original transport receipt")
    };
    assert!(provisional.received_at >= offered.original.expires_at);
    assert_eq!(provisional.exposed_at, offered.exposed_at);
    assert_eq!(provisional.received_at.unix_nanoseconds() % 1_000, 0);
    let outside: Option<OffsetDateTime> = sqlx::query_scalar(
        "SELECT received_at FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(tenant)
    .bind(&offered.original.command_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(outside, None);
    tx.rollback().await.unwrap();

    let mut winner = crate::db::begin(&pool).await.unwrap();
    let winner_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *winner)
        .await
        .unwrap();
    let transport::Outcome::Recorded(first_receipt) =
        transport::record_in_tx(&mut winner, &receipt_scope)
            .await
            .unwrap()
    else {
        panic!("first transport receipt")
    };
    let receipt_pool = pool.clone();
    let waiting_scope = transport::Scope {
        tenant: receipt_scope.tenant,
        node: receipt_scope.node,
        command: receipt_scope.command,
    };
    let (pid_tx, pid_rx) = tokio::sync::oneshot::channel();
    let waiting = tokio::spawn(async move {
        let mut tx = crate::db::begin(&receipt_pool).await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        pid_tx.send(pid).unwrap();
        let result = transport::record_in_tx(&mut tx, &waiting_scope)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        result
    });
    let contender_pid = pid_rx.await.unwrap();
    let limit = Instant::now() + Duration::from_secs(5);
    loop {
        let blocked:bool=sqlx::query_scalar("SELECT $1=ANY(pg_blocking_pids($2)) AND EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$2 AND query LIKE '%mailbox_command_accounting%')")
            .bind(winner_pid).bind(contender_pid).fetch_one(&pool).await.unwrap();
        if blocked {
            break;
        }
        assert!(
            Instant::now() < limit,
            "receipt contender must wait on actual accounting row"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    winner.commit().await.unwrap();
    assert_eq!(
        waiting.await.unwrap(),
        transport::Outcome::Existing(transport::Receipt {
            command_id: first_receipt.command_id.clone(),
            exposed_at: first_receipt.exposed_at,
            received_at: first_receipt.received_at
        })
    );
    let mut tx = crate::db::begin(&pool).await.unwrap();
    assert_eq!(
        transport::record_in_tx(&mut tx, &receipt_scope)
            .await
            .unwrap(),
        transport::Outcome::Existing(transport::Receipt {
            command_id: first_receipt.command_id.clone(),
            exposed_at: first_receipt.exposed_at,
            received_at: first_receipt.received_at
        })
    );
    // Even already-terminal history may return an EXISTING first receipt, never reopen it.
    sqlx::query("UPDATE mailbox_command_accounting SET state='outcome_unknown',closed_at=clock_timestamp() WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant).bind(&offered.original.command_id).execute(&mut *tx).await.unwrap();
    assert_eq!(
        transport::record_in_tx(&mut tx, &receipt_scope)
            .await
            .unwrap(),
        transport::Outcome::Existing(first_receipt)
    );
    let totals = super::super::ledger::totals(
        &mut tx,
        tenant,
        recipient,
        &offered.original.root_message_id,
    )
    .await
    .unwrap();
    assert_eq!(totals.recipient, serde_json::from_value(amount(2)).unwrap());
    assert_eq!(totals.root, serde_json::from_value(amount(1)).unwrap());
    assert_eq!((totals.recipient_open, totals.root_open), (2, 1));
    let ack: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(tenant)
    .bind(third.as_str())
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert!(ack);
    tx.rollback().await.unwrap();
    super::super::settlement::tests::received_and_unknown(&pool, &offered.original, &orphan).await;
    let fourth = source(&client, &base, sender, recipient, "private-report-fourth").await;
    // Explicit owned fixture headroom, not legitimate administrative issuance.
    sqlx::query("INSERT INTO mailbox_policy_versions (tenant_id,recipient_role,policy_version,enabled,total_dimensions,per_attempt,per_root,max_reply_depth,max_concurrent,issued_at,expires_at,authz_ref,created_at) VALUES($1,$2,3,TRUE,$3,$4,$4,1,3,clock_timestamp()-interval '1 hour',clock_timestamp()+interval '1 hour',$5,clock_timestamp())")
        .bind(tenant).bind(recipient).bind(amount(3)).bind(amount(1)).bind(&audit).execute(&pool).await.unwrap();
    sqlx::query(
        "UPDATE mailbox_allocations SET policy_version=3 WHERE tenant_id=$1 AND recipient_role=$2",
    )
    .bind(tenant)
    .bind(recipient)
    .execute(&pool)
    .await
    .unwrap();
    let report_request = Request {
        input: &fourth,
        command: MailboxCommandId::new(),
        not_after: UtcTimestamp::now().checked_add_millis(2_000).unwrap(),
        ..offered_request
    };
    let mut tx = crate::db::begin(&pool).await.unwrap();
    let PendingOutcome::New(private) = reserve_in_tx(&mut tx, &report_request).await.unwrap()
    else {
        panic!("fresh original report command")
    };
    let ExposureOutcome::Exposed(report_original) = private.expose().await.unwrap() else {
        panic!("original report command exposure")
    };
    tx.commit().await.unwrap();
    after_expiry(&pool, report_original.original.expires_at).await;
    super::super::settlement::report::tests::atomic_original_receipts(
        &pool,
        &report_original.original,
        &offered.original,
        &GrantSubject::Human(admin["principal_id"].as_str().unwrap().parse().unwrap()),
    )
    .await;
    println!("mailbox receipt witness: post-expiry original receipt rollback/commit; actual accounting wait {winner_pid}->{contender_pid}; fixed winner stamp on repeats/terminal lookup; node/tenant/reserved/missing/closed scope refusals; full hold/slot and input ACK unchanged");
    println!("mailbox exposure witness: one post-lock SQL clock; original closed-window object retained for release; actual provisional rollback and committed fixed exposure; no ACK/owner from metadata; full hold and slot after expiry");
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("mailbox private release witness: original creating transaction rollback/commit; late private cancellation gives four zeros; no source ACK; existing metadata never becomes owner; actual exposed/missing accounting refuses; abandoned expired reserved history remains fully held");
}
