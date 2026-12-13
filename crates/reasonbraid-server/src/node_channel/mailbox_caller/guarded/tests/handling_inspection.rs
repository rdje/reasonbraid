//! Signed current caller/original metadata. Synthetic report and correction
//! data prove no host completion, provider observation or channel9 activation.
use super::factory_replay::unchanged;
use super::handling_report::accept;
use super::offer_reader::{imported, Session};
use super::saved_correction::{grant_admin, publish, saved};
use super::transport_receipt::{block_accounting, held, offer, policy, wait_accounting};
use super::*;
use crate::mailbox::{
    claim,
    inspection::{self, Outcome, Snapshot},
    receipt,
};
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxCommandId,
    MailboxFailureReason, MailboxHandlingState, MailboxNoReplyReason, MailboxOutcome,
    MailboxReport, MailboxUsage, ProviderAttemptId, RiskClass, TargetSelector, UtcTimestamp,
};

async fn read(session: &Session, command: MailboxCommandId) -> Result<Outcome, claim::Error> {
    inspection::command(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        command,
    )
    .await
}
fn found(value: Outcome) -> Snapshot {
    let Outcome::Found(snapshot) = value else {
        panic!("complete own original metadata required: {value:?}");
    };
    *snapshot
}
fn no_bodies(value: &Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                assert!(
                    ![
                        "body",
                        "report_json",
                        "saved_answer",
                        "token",
                        "fencing_token",
                        "execution_owner",
                        "permission"
                    ]
                    .contains(&key.as_str()),
                    "forbidden projection field {key}"
                );
                no_bodies(value);
            }
        }
        Value::Array(values) => {
            for value in values {
                no_bodies(value);
            }
        }
        _ => (),
    }
}

#[tokio::test]
async fn own_historical_handling_inspection_is_body_free_and_rechecks_handle_after_waits() {
    let Some(pool) = pg_test_support::pool().await else {
        return;
    };
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let channel_state = Arc::new(NodeChannelState::new(pool.clone(), ca.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone()).merge(crate::node_router(pool.clone(), ca));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let human = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"report-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"report-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"report-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let mut session = Session {
        state: channel_state.clone(),
        node: role.into(),
        token,
        epoch,
    };
    assert!(matches!(
        read(&session, MailboxCommandId::new()).await.unwrap(),
        Outcome::Denied { .. }
    ));
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("report-{role}"),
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
    let first = offer(&session, &client, &base, sender, "inspection-source-marker").await;
    let before = unchanged(&pool, tenant).await;
    let offered = found(read(&session, first.command_id).await.unwrap());
    assert_eq!(offered.command_id, first.command_id);
    assert_eq!(offered.request_id, first.request_id);
    assert_eq!(offered.issuing_lease_epoch, epoch);
    assert_eq!(offered.state, MailboxHandlingState::Offered {});
    assert_eq!(offered.exposed_at, first.decided_at);
    let (issued_at, expires_at): (time::OffsetDateTime, time::OffsetDateTime) = sqlx::query_as(
        "SELECT issued_at, expires_at FROM mailbox_commands
          WHERE tenant_id = $1 AND command_id = $2",
    )
    .bind(tenant)
    .bind(first.command_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        offered.issued_at.unix_nanoseconds(),
        issued_at.unix_timestamp_nanos()
    );
    assert_eq!(
        offered.expires_at.unix_nanoseconds(),
        expires_at.unix_timestamp_nanos()
    );
    assert!(
        offered.received_at.is_none()
            && offered.closed_at.is_none()
            && offered.report_receipt.is_none()
    );
    assert_eq!(offered.held.calls, 1);
    assert!(offered.reported_usage.is_none() && offered.charged_dimensions.is_none());
    assert_eq!(unchanged(&pool, tenant).await, before);
    no_bodies(&serde_json::to_value(&offered).unwrap());
    receipt::guarded::record(
        &session.state,
        role,
        &session.token,
        epoch,
        first.command_id,
    )
    .await
    .unwrap();
    let received = found(read(&session, first.command_id).await.unwrap());
    assert_eq!(received.state, MailboxHandlingState::Received {});
    assert!(received.received_at.is_some());
    let report = MailboxReport {
        command_id: first.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    };
    let event = EventId::new();
    assert!(matches!(
        accept(&session, event, &report).await.unwrap(),
        crate::mailbox::settlement::report::Outcome::Recorded(_)
    ));
    let closed = found(read(&session, first.command_id).await.unwrap());
    assert_eq!(
        closed.state,
        MailboxHandlingState::ClosedNoReply {
            reason: MailboxNoReplyReason::KnownFailure
        }
    );
    assert_eq!(closed.reported_usage.as_ref().unwrap().calls, Some(0));
    assert_eq!(closed.charged_dimensions.unwrap().calls, 0);
    assert_eq!(closed.attempt_id, Some(report.attempt_id));
    assert_eq!(closed.report_receipt.as_ref().unwrap().event_id, event);
    assert_eq!(
        closed.report_receipt.as_ref().unwrap().accepted_lease_epoch,
        epoch
    );
    let (received_at, closed_at, accepted_at): (
        time::OffsetDateTime,
        time::OffsetDateTime,
        time::OffsetDateTime,
    ) = sqlx::query_as(
        "SELECT a.received_at, a.closed_at, r.accepted_at \
         FROM mailbox_command_accounting a JOIN mailbox_report_receipts r \
         USING (tenant_id, command_id) WHERE a.tenant_id = $1 AND a.command_id = $2",
    )
    .bind(tenant)
    .bind(first.command_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        closed.received_at.unwrap().unix_nanoseconds(),
        received_at.unix_timestamp_nanos()
    );
    assert_eq!(
        closed.closed_at.unwrap().unix_nanoseconds(),
        closed_at.unix_timestamp_nanos()
    );
    assert_eq!(
        closed
            .report_receipt
            .as_ref()
            .unwrap()
            .accepted_at
            .unix_nanoseconds(),
        accepted_at.unix_timestamp_nanos()
    );
    assert!(closed.correction_receipt.is_none() && closed.input_acknowledged_at.is_none());
    let current = closed;
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        found(read(&session, first.command_id).await.unwrap()),
        current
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
                assert_eq!(
                    read(&destination, command).await.unwrap(),
                    Outcome::Incomplete
                );
            })
        },
    )
    .await;
    let mut other_h = grant.clone();
    other_h.grant_id = format!("inspection-h-{sender}");
    other_h.subject = GrantSubject::Role(sender.parse().unwrap());
    crate::authority::create_grant(&pool, &other_h)
        .await
        .unwrap();
    let (foreign_channel, token, other_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let foreign = Session {
        state: channel_state.clone(),
        node: sender.into(),
        token,
        epoch: other_epoch,
    };
    assert_eq!(
        read(&foreign, first.command_id).await.unwrap(),
        Outcome::NotFound
    );
    assert_eq!(
        read(&foreign, MailboxCommandId::new()).await.unwrap(),
        Outcome::NotFound
    );
    let obsolete = session.clone();
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert!(matches!(
        read(&obsolete, first.command_id).await,
        Err(claim::Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert_eq!(
        found(read(&session, first.command_id).await.unwrap()),
        current,
        "new current lease never changes historical data"
    );
    for table in ["mailbox_local_bindings", "mailbox_report_receipts"] {
        let original: Value = sqlx::query_scalar(&format!(
            "SELECT to_jsonb(r) FROM {table} r WHERE command_id=$1"
        ))
        .bind(first.command_id.to_string())
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(&format!("DELETE FROM {table} WHERE command_id=$1"))
            .bind(first.command_id.to_string())
            .execute(&pool)
            .await
            .unwrap();
        let before = unchanged(&pool, tenant).await;
        assert_eq!(
            read(&session, first.command_id).await.unwrap(),
            Outcome::Incomplete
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
    let private = saved(
        &session,
        &client,
        &base,
        sender,
        "inspection-saved-secret-marker",
    )
    .await;
    let unknown = found(read(&session, private.offer.command_id).await.unwrap());
    assert_eq!(unknown.state, MailboxHandlingState::OutcomeUnknown {});
    assert!(
        unknown.charged_dimensions.is_none()
            && unknown.reported_usage.is_none()
            && unknown.correction_receipt.is_none()
    );
    grant_admin(
        &pool,
        tenant,
        owner,
        role,
        &format!("inspection-admin-{role}"),
    )
    .await;
    let correction_id = EventId::new();
    assert!(matches!(
        publish(
            &session,
            private.event,
            correction_id,
            "Publish exact original for inspection fixture"
        )
        .await
        .unwrap(),
        crate::mailbox::settlement::report::correction::Outcome::Published(_)
    ));
    let corrected = found(read(&session, private.offer.command_id).await.unwrap());
    assert_eq!(corrected.state, MailboxHandlingState::OutcomeUnknown {});
    assert_eq!(corrected.held, unknown.held);
    assert!(corrected.charged_dimensions.is_none());
    assert_eq!(corrected.report_receipt, unknown.report_receipt);
    let correction = corrected.correction_receipt.as_ref().unwrap();
    assert_eq!(correction.correction_id, correction_id);
    let recorded_at: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT recorded_at FROM mailbox_corrections WHERE tenant_id = $1 AND correction_id = $2",
    )
    .bind(tenant)
    .bind(correction_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        correction.recorded_at.unix_nanoseconds(),
        recorded_at.unix_timestamp_nanos()
    );
    let acknowledged_at: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT acknowledged_at FROM role_messages \
         WHERE tenant_id = $1 AND message_id = $2 AND recipient_role = $3",
    )
    .bind(tenant)
    .bind(corrected.input_message_id.as_str())
    .bind(role)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        corrected.input_acknowledged_at.unwrap().unix_nanoseconds(),
        acknowledged_at.unix_timestamp_nanos()
    );
    let encoded = serde_json::to_string(&corrected).unwrap();
    no_bodies(&serde_json::to_value(&corrected).unwrap());
    for secret in [&private.body, &session.token] {
        assert!(
            !encoded.contains(secret),
            "projection must not contain saved text or credential"
        );
    }
    let late_until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '3 seconds'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let late_until = crate::db::decode_utc_timestamp(late_until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, Some(1), late_until).await;
    let late = offer(
        &session,
        &client,
        &base,
        sender,
        "inspection-expired-original",
    )
    .await;
    expired(&pool, late_until).await;
    let expired_snapshot = found(read(&session, late.command_id).await.unwrap());
    assert_eq!(expired_snapshot.state, MailboxHandlingState::Offered {});
    assert!(expired_snapshot.expires_at <= late_until);
    assert_eq!(expired_snapshot.held.calls, 1);
    let late_input = expired_snapshot.input_message_id.as_str();
    let ack = client
        .post(format!("{base}/v1/messages/{late_input}/ack"))
        .header(crate::PRINCIPAL_HEADER, role)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 200);
    let manual = found(read(&session, late.command_id).await.unwrap());
    assert!(manual.input_acknowledged_at.is_some());
    assert_eq!(manual.state, MailboxHandlingState::Offered {});
    assert_eq!(manual.held, expired_snapshot.held);
    let account: Value = sqlx::query_scalar(
        "SELECT to_jsonb(a) FROM mailbox_command_accounting a WHERE command_id=$1",
    )
    .bind(late.command_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM mailbox_command_accounting WHERE command_id=$1")
        .bind(late.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        read(&session, late.command_id).await.unwrap(),
        Outcome::Incomplete
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("INSERT INTO mailbox_command_accounting SELECT * FROM jsonb_populate_record(NULL::mailbox_command_accounting,$1)").bind(account).execute(&pool).await.unwrap();
    let before = unchanged(&pool, tenant).await;
    let held_before = held(&pool, tenant).await;
    let (holder, holder_pid) = block_accounting(&pool, tenant, first.command_id).await;
    let at:time::OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at").bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let command = first.command_id;
    let job = tokio::spawn(async move { read(&worker, command).await });
    let waiter = wait_accounting(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    let Outcome::Denied { record_id, .. } = job.await.unwrap().unwrap() else {
        panic!("final actual Handle expiry must hide metadata");
    };
    let fresh:bool=sqlx::query_scalar("SELECT decision='denied' AND action='message_handle' AND decided_at>=$2 FROM authorization_records WHERE record_id=$1").bind(record_id).bind(at).fetch_one(&pool).await.unwrap();
    assert!(fresh);
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(held(&pool, tenant).await, held_before);
    println!("handling inspection witness: actual signed current H/caller; scoped missing/foreign equal, new lease preserves original known/unknown/correction/expiry/manual-ACK metadata; imported or missing original rows refuse without repair; no source/saved/reply text or credential fields, no ACK/ledger/cursor/owner mutation; actual unchanged accounting wait {holder_pid}->{waiter} crosses Handle expiry and returns fresh denial, never cached metadata; no host/provider/channel9 proof");
    drop((channel, foreign_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
