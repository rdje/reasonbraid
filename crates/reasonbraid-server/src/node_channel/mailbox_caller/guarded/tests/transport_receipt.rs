//! Signed sessions/original exposure and synthetic report data. No node journal,
//! host dispatch or mounted channel9 is inferred from transport bookkeeping.
use super::factory_replay::unchanged;
use super::offer_reader::{imported, send, Session};
use super::*;
use crate::mailbox::{
    claim::{first::Offer, Error},
    ledger,
    receipt::{self, guarded, Outcome, Receipt, Refusal},
    settlement::{self, report, Disposition},
};
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxCommandId,
    MailboxFailureReason, MailboxOutcome, MailboxReport, ProviderAttemptId, RequestId, RiskClass,
    TargetSelector, UtcTimestamp,
};
use std::sync::atomic::AtomicUsize;

async fn record(session: &Session, command: MailboxCommandId) -> Result<Outcome, Error> {
    guarded::record(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        command,
    )
    .await
}
pub(super) async fn offer(
    session: &Session,
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    key: &str,
) -> Offer {
    send(client, base, sender, &session.node, key).await;
    session
        .offer(RequestId::new(), Arc::new(AtomicUsize::new(0)))
        .await
}
pub(super) async fn policy(
    client: &reqwest::Client,
    base: &str,
    tenant: &str,
    role: &str,
    owner: &str,
    version: Option<i64>,
    until: impl Into<UtcTimestamp>,
) {
    let expires_at = policy_expiry_wire(
        crate::db::encode_utc_timestamp(until.into()).expect("valid policy fixture expiry"),
    );
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,owner)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":version,"reason":"guarded receipt fixture",
            "config":{"enabled":true,"total_dimensions":{"calls":30,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":30},
                "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
                "per_root":{"calls":5,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":5},"max_reply_depth":4,"max_concurrent":8,
                "expires_at":expires_at}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
}
async fn no_reply(session: &Session, offer: &Offer) {
    let (command, authz) = (offer.command_id, offer.authz_ref);
    let result = session
        .state
        .with_mailbox_caller(
            &session.node,
            &session.token,
            session.epoch,
            move |mut caller| {
                Box::pin(async move {
                    let context = report::Context {
                        scope: settlement::Scope {
                            tenant: caller.route().tenant_id(),
                            node: caller.route().node_id().parse().unwrap(),
                        },
                        event: EventId::new(),
                        lease_epoch: caller.lease_epoch(),
                        channel_version: 9,
                        authz_ref: authz,
                    };
                    let report = MailboxReport {
                        command_id: command,
                        attempt_id: ProviderAttemptId::new(),
                        outcome: MailboxOutcome::KnownFailure {
                            reason: MailboxFailureReason::ExecutionFailed,
                        },
                        usage: None,
                    };
                    Ok::<_, Error>(
                        report::accept_in_tx(
                            caller.transaction()?,
                            &context,
                            &report,
                            Disposition::ReportOnly,
                        )
                        .await?,
                    )
                })
            },
        )
        .await
        .unwrap();
    assert!(matches!(result, report::Outcome::Recorded(_)));
}
fn without_receipt(mut snapshot: Vec<Value>, command: MailboxCommandId) -> Vec<Value> {
    // The shared snapshot's accounting table is index3. Only the two receipt
    // fields may change for this one command; every other byte stays compared.
    for row in snapshot[3].as_array_mut().unwrap() {
        if row["command_id"] == command.to_string() {
            row.as_object_mut().unwrap().remove("state");
            row.as_object_mut().unwrap().remove("received_at");
        }
    }
    // The source snapshot orders by complete JSON, which changes when receipt
    // fields change. Compare the accounting set by its immutable command key.
    snapshot[3].as_array_mut().unwrap().sort_by(|a, b| {
        a["command_id"]
            .as_str()
            .unwrap()
            .cmp(b["command_id"].as_str().unwrap())
    });
    snapshot
}
pub(super) async fn wait_accounting<T>(
    pool: &PgPool,
    holder: i32,
    job: &tokio::task::JoinHandle<T>,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            assert!(!job.is_finished(), "actual wrapper must queue on accounting");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%mailbox_command_accounting%' LIMIT 1")
                .bind(holder).fetch_optional(pool).await.unwrap();
            if let Some(pid)=pid {return pid;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}
pub(super) async fn block_accounting<'a>(
    pool: &'a PgPool,
    tenant: &str,
    command: MailboxCommandId,
) -> (Transaction<'a, Postgres>, i32) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    crate::authority::transaction::acquire_in_tx(
        &mut tx,
        tenant.parse().unwrap(),
        GuardMode::Shared,
    )
    .await
    .unwrap();
    let pid = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    sqlx::query("SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR UPDATE")
        .bind(tenant).bind(command.to_string()).execute(&mut *tx).await.unwrap();
    (tx, pid)
}
pub(super) async fn held(pool: &PgPool, tenant: &str) -> Value {
    serde_json::to_value(ledger::tenant_total_in_tx(pool, tenant).await.unwrap()).unwrap()
}

#[tokio::test]
async fn current_caller_records_only_original_transport_receipt_after_waits() {
    let Some(pool) = pg_test_support::pool().await else {
        return;
    };
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let state = Arc::new(NodeChannelState::new(pool.clone(), ca.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone()).merge(crate::node_router(pool.clone(), ca));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let human = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"receipt-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"receipt-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"receipt-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let mut session = Session {
        state: state.clone(),
        node: role.into(),
        token,
        epoch,
    };
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("receipt-{role}"),
        boundary_id: boundary,
        tenant_id: tenant.parse().unwrap(),
        issuer: owner.parse().unwrap(),
        subject: GrantSubject::Role(role.parse().unwrap()),
        actions: vec![GrantAction::MessageHandle],
        selector: TargetSelector::TenantWide,
        risk_ceiling: RiskClass::Low,
        spend_limits: None,
        auto_bounds: None,
        decision_rule_constraints: None,
        conditions: None,
        delegable: false,
        valid_from: UtcTimestamp::now(),
        expires_at: UtcTimestamp::now().checked_add_millis(1_200_000).unwrap(),
        status: GrantStatus::Active,
    };
    crate::authority::create_grant(&pool, &grant).await.unwrap();
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    let first = offer(&session, &client, &base, sender, "receipt-first").await;
    let before = unchanged(&pool, tenant).await;
    let hold = held(&pool, tenant).await;
    let fixed = match record(&session, first.command_id).await.unwrap() {
        Outcome::Recorded(value) => value,
        other => panic!("actual first receipt: {other:?}"),
    };
    assert_eq!(fixed.command_id, first.command_id.to_string());
    assert_eq!(fixed.exposed_at, first.decided_at);
    assert!(fixed.received_at >= fixed.exposed_at);
    assert_eq!(
        without_receipt(before, first.command_id),
        without_receipt(unchanged(&pool, tenant).await, first.command_id)
    );
    let (accounting_state, received_at): (String, time::OffsetDateTime) = sqlx::query_as(
        "SELECT state, received_at FROM mailbox_command_accounting
         WHERE tenant_id = $1 AND command_id = $2",
    )
    .bind(tenant)
    .bind(first.command_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(accounting_state, "received");
    assert_eq!(
        fixed.received_at.unix_nanoseconds(),
        received_at.unix_timestamp_nanos()
    );
    assert_eq!(held(&pool, tenant).await, hold);
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        record(&session, first.command_id).await.unwrap(),
        Outcome::Existing(Receipt {
            command_id: fixed.command_id.clone(),
            exposed_at: fixed.exposed_at,
            received_at: fixed.received_at
        })
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let command = first.command_id;
    imported(
        &pool,
        tenant,
        role,
        first.request_id,
        epoch,
        move |destination, _| {
            Box::pin(async move {
                assert!(
                    matches!(record(&destination, command).await, Err(Error::Incomplete)),
                    "carried data cannot create excluded local binding"
                );
            })
        },
    )
    .await;

    let obsolete = session.clone();
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    assert!(issued.lease_epoch > session.epoch);
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert!(matches!(
        record(&obsolete, first.command_id).await,
        Err(Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert_eq!(
        record(&session, first.command_id).await.unwrap(),
        Outcome::Existing(Receipt {
            command_id: fixed.command_id.clone(),
            exposed_at: fixed.exposed_at,
            received_at: fixed.received_at
        })
    );
    let old_epoch: i64 =
        sqlx::query_scalar("SELECT lease_epoch FROM mailbox_local_bindings WHERE command_id=$1")
            .bind(first.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        old_epoch, epoch,
        "new current epoch does not rewrite original site binding"
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let (foreign_channel, foreign_token, foreign_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let foreign = Session {
        state: state.clone(),
        node: sender.into(),
        token: foreign_token,
        epoch: foreign_epoch,
    };
    for id in [first.command_id, MailboxCommandId::new()] {
        assert_eq!(
            record(&foreign, id).await.unwrap(),
            Outcome::Refused(Refusal::NotFound)
        );
    }
    assert_eq!(unchanged(&pool, tenant).await, before);

    no_reply(&session, &first).await;
    let terminal = unchanged(&pool, tenant).await;
    assert!(
        matches!(record(&session, first.command_id).await.unwrap(), Outcome::Existing(ref value) if value==&fixed)
    );
    assert_eq!(unchanged(&pool, tenant).await, terminal);
    let original: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM mailbox_report_receipts r WHERE command_id=$1")
            .bind(first.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("DELETE FROM mailbox_report_receipts WHERE command_id=$1")
        .bind(first.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let incomplete = unchanged(&pool, tenant).await;
    assert!(matches!(
        record(&session, first.command_id).await,
        Err(Error::Incomplete)
    ));
    assert_eq!(unchanged(&pool, tenant).await, incomplete);
    sqlx::query("INSERT INTO mailbox_report_receipts SELECT * FROM jsonb_populate_record(NULL::mailbox_report_receipts,$1)").bind(original).execute(&pool).await.unwrap();

    let second = offer(&session, &client, &base, sender, "receipt-incomplete").await;
    for table in [
        "mailbox_local_bindings",
        "mailbox_claim_receipts",
        "mailbox_command_accounting",
    ] {
        let original: Value = sqlx::query_scalar(&format!(
            "SELECT to_jsonb(r) FROM {table} r WHERE command_id=$1"
        ))
        .bind(second.command_id.to_string())
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(&format!("DELETE FROM {table} WHERE command_id=$1"))
            .bind(second.command_id.to_string())
            .execute(&pool)
            .await
            .unwrap();
        let before = unchanged(&pool, tenant).await;
        let result = record(&session, second.command_id).await;
        assert!(
            matches!(
                result,
                Err(Error::Incomplete) | Ok(Outcome::Refused(Refusal::Incomplete))
            ),
            "missing {table}: {result:?}"
        );
        assert_eq!(unchanged(&pool, tenant).await, before);
        sqlx::query(&format!(
            "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table},$1)"
        ))
        .bind(original)
        .execute(&pool)
        .await
        .unwrap();
    }
    let original: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM mailbox_claim_receipts r WHERE command_id=$1")
            .bind(second.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("DELETE FROM mailbox_claim_receipts WHERE command_id=$1")
        .bind(second.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let mut corrupt = original.clone();
    corrupt["request_fingerprint"] = json!(format!("\\x{}", "00".repeat(32)));
    sqlx::query("INSERT INTO mailbox_claim_receipts SELECT * FROM jsonb_populate_record(NULL::mailbox_claim_receipts,$1)").bind(corrupt).execute(&pool).await.unwrap();
    let before = unchanged(&pool, tenant).await;
    assert!(matches!(
        record(&session, second.command_id).await,
        Err(Error::Incomplete)
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("DELETE FROM mailbox_claim_receipts WHERE command_id=$1")
        .bind(second.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_claim_receipts SELECT * FROM jsonb_populate_record(NULL::mailbox_claim_receipts,$1)").bind(original).execute(&pool).await.unwrap();

    let before = unchanged(&pool, tenant).await;
    sqlx::query("CREATE FUNCTION receipt_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned receipt storage fault'; END $$").execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER receipt_fault BEFORE UPDATE ON mailbox_command_accounting FOR EACH ROW EXECUTE FUNCTION receipt_fault()").execute(&pool).await.unwrap();
    assert!(matches!(
        record(&session, second.command_id).await,
        Err(Error::Caller(MailboxCallerError::Guard(
            GuardError::Storage(_)
        )))
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("DROP TRIGGER receipt_fault ON mailbox_command_accounting")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION receipt_fault()")
        .execute(&pool)
        .await
        .unwrap();

    let (holder, holder_pid) = block_accounting(&pool, tenant, second.command_id).await;
    let at:time::OffsetDateTime=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at").bind(role).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let command = second.command_id;
    let job = tokio::spawn(async move { record(&worker, command).await });
    let waiter = wait_accounting(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "lease_expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap(); // no row update: actual time crosses expiry
    assert!(matches!(
        job.await.unwrap(),
        Err(Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert_eq!(
        unchanged(&pool, tenant).await,
        before,
        "provisional timestamp rolled back after actual accounting wait"
    );
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert!(matches!(
        record(&session, second.command_id).await.unwrap(),
        Outcome::Recorded(_)
    ));

    let third = offer(&session, &client, &base, sender, "receipt-winner").await;
    let (mut holder, winner_pid) = block_accounting(&pool, tenant, third.command_id).await;
    let worker = session.clone();
    let command = third.command_id;
    let job = tokio::spawn(async move { record(&worker, command).await });
    let contender = wait_accounting(&pool, winner_pid, &job).await;
    let winner = receipt::record_in_tx(
        &mut holder,
        &receipt::Scope {
            tenant: tenant.parse().unwrap(),
            node: role.parse().unwrap(),
            command: third.command_id,
        },
    )
    .await
    .unwrap();
    let Outcome::Recorded(winner) = winner else {
        panic!("original fixture winner required");
    };
    holder.commit().await.unwrap();
    assert_eq!(job.await.unwrap().unwrap(), Outcome::Existing(winner));

    let closed = offer(&session, &client, &base, sender, "receipt-closed").await;
    no_reply(&session, &closed).await;
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        record(&session, closed.command_id).await.unwrap(),
        Outcome::Refused(Refusal::Closed)
    );
    assert_eq!(
        unchanged(&pool, tenant).await,
        before,
        "late transport cannot reopen terminal without first receipt"
    );

    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '3 seconds'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, Some(1), until).await;
    let late = offer(&session, &client, &base, sender, "receipt-late").await;
    let command_until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT expires_at FROM mailbox_commands WHERE command_id=$1")
            .bind(late.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    let command_until = crate::db::decode_utc_timestamp(command_until, "expires_at").unwrap();
    assert!(command_until <= until);
    expired(&pool, command_until).await;
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    let before = unchanged(&pool, tenant).await;
    let hold = held(&pool, tenant).await;
    let late_receipt = match record(&session, late.command_id).await.unwrap() {
        Outcome::Recorded(value) => value,
        other => panic!("late bookkeeping under current node session: {other:?}"),
    };
    assert!(late_receipt.received_at > command_until);
    assert_eq!(
        without_receipt(before, late.command_id),
        without_receipt(unchanged(&pool, tenant).await, late.command_id)
    );
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        record(&session, late.command_id).await.unwrap(),
        Outcome::Existing(late_receipt)
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(held(&pool, tenant).await, hold);
    println!("guarded command receipt witness: actual signed same/newer session, immutable original epoch/checksum/site binding, imported/missing/foreign/obsolete history refused; actual unchanged accounting wait {holder_pid}->{waiter} crosses lease expiry and rolls back, winner {winner_pid}->{contender} returns exact fixed receipt; late receipt after window/Handle revocation changes only receipt state/time, no BODY/ACK/hold credit/reopening/host proof");
    drop((channel, foreign_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
