//! Prepared9 dispatch and historical HTTP reads on actual signed sessions.
//! The fixtures use synthetic Handle issuance and observations of host activity.
use super::factory_replay::unchanged;
use super::offer_reader::Session;
use super::saved_correction::{grant_admin, saved};
use super::transport_receipt::{block_accounting, held, policy, wait_accounting};
use super::*;
use crate::mailbox::{
    claim,
    transport::{self, codec, metadata},
};
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxCommandId,
    MailboxFailureReason, MailboxOutcome, MailboxReport, MailboxUsage, ProviderAttemptId,
    RequestId, RiskClass, TargetSelector, UtcTimestamp,
};
use reasonbraid_node::MailboxWireMetadata;
use time::OffsetDateTime;

fn request(session: &Session, operation: Value) -> codec::Request {
    codec::Request::from_json_slice(
        &serde_json::to_vec(&json!({"channel_version":9,
        "node_id":session.node,"fencing_token":session.token,"lease_epoch":session.epoch,
        "operation":operation}))
        .unwrap(),
    )
    .unwrap()
}
async fn run(session: &Session, operation: Value) -> Result<Value, transport::Error> {
    let bytes = transport::dispatch(&session.state, request(session, operation)).await?;
    assert!(bytes.len() <= codec::MAX_ORIGINAL_JSON_BYTES);
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    if value["result"]["kind"] != "original" {
        assert!(bytes.len() <= metadata::MAX_JSON_BYTES);
    }
    Ok(value)
}
fn no_body(value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                assert!(![
                    "body",
                    "saved_answer",
                    "report_json",
                    "token",
                    "fencing_token",
                    "execution_owner",
                    "permission"
                ]
                .contains(&key.as_str()));
                no_body(value);
            }
        }
        Value::Array(values) => {
            for value in values {
                no_body(value);
            }
        }
        _ => (),
    }
}

#[tokio::test]
async fn prepared_dispatch_preserves_original_only_body_receipts_and_actual_caller_failure() {
    metadata::tests::check_bound();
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
        run(
            &session,
            json!({"kind":"inspect_command","command_id":MailboxCommandId::new()})
        )
        .await
        .unwrap()["result"]["kind"]
            .as_str()
            .unwrap(),
        "denied"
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
    let until: OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    let empty_key = RequestId::new();
    let empty = run(&session, json!({"kind":"claim","request_id":empty_key}))
        .await
        .unwrap();
    assert_eq!(empty["result"]["kind"], "empty");
    assert_eq!(empty["result"]["replayed"], false);
    let body = format!("{}\r\n", "🦀".repeat(16383) + "zz");
    assert_eq!(body.len(), 65536);
    let sent=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":role,"kind":"question","body":body,"idempotency_key":"prepared-dispatch-full-body"}))
        .send().await.unwrap();
    assert_eq!(sent.status(), 201);
    let input = sent.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let key = RequestId::new();
    let operation = json!({"kind":"claim","request_id":key});
    let original = run(&session, operation.clone()).await.unwrap();
    assert_eq!(original["result"]["kind"], "original");
    assert_eq!(original["result"]["command"]["input"]["body"], body);
    assert_eq!(original["result"]["command"]["input"]["message_id"], input);
    let command: MailboxCommandId =
        serde_json::from_value(original["result"]["command"]["command_id"].clone()).unwrap();
    let before = unchanged(&pool, tenant).await;
    let replay = run(&session, operation).await.unwrap();
    assert_eq!(replay["result"]["kind"], "claim_known");
    no_body(&replay);
    assert_eq!(replay["result"]["command_id"], json!(command));
    assert_eq!(unchanged(&pool, tenant).await, before);
    let known_empty = run(&session, json!({"kind":"claim","request_id":empty_key}))
        .await
        .unwrap();
    assert_eq!(known_empty["result"]["kind"], "empty");
    assert_eq!(known_empty["result"]["replayed"], true);
    no_body(&known_empty);
    let received = run(&session, json!({"kind":"receipt","command_id":command}))
        .await
        .unwrap();
    assert_eq!(received["result"]["kind"], "received");
    assert_eq!(received["result"]["replayed"], false);
    let fixed = run(&session, json!({"kind":"receipt","command_id":command}))
        .await
        .unwrap();
    assert_eq!(
        fixed["result"]["received_at"],
        received["result"]["received_at"]
    );
    assert_eq!(fixed["result"]["replayed"], true);
    let report = MailboxReport {
        command_id: command,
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
    let intent = json!({"kind":"report","event_id":event,"report":report});
    let closed = run(&session, intent.clone()).await.unwrap();
    assert_eq!(closed["result"]["kind"], "report_accepted");
    assert_eq!(closed["result"]["state"], "closed_no_reply");
    assert_eq!(closed["result"]["replayed"], false);
    no_body(&closed);
    let replayed = run(&session, intent).await.unwrap();
    assert_eq!(
        replayed["result"]["accepted_at"],
        closed["result"]["accepted_at"]
    );
    assert_eq!(replayed["result"]["replayed"], true);
    let snapshot = run(
        &session,
        json!({"kind":"inspect_command","command_id":command}),
    )
    .await
    .unwrap();
    assert_eq!(snapshot["result"]["kind"], "inspection");
    assert_eq!(
        snapshot["result"]["snapshot"]["report_receipt"]["accepted_at"],
        closed["result"]["accepted_at"]
    );
    no_body(&snapshot);
    let historical = run(&session, json!({"kind":"inspect_claim","request_id":key}))
        .await
        .unwrap();
    assert_eq!(historical, snapshot);
    let historical_empty = run(
        &session,
        json!({"kind":"inspect_claim","request_id":empty_key}),
    )
    .await
    .unwrap();
    assert_eq!(historical_empty["result"]["kind"], "historical_empty");
    assert_eq!(
        historical_empty["result"]["receipt"]["decided_at"],
        empty["result"]["decided_at"]
    );
    no_body(&historical_empty);
    for (operation, expected) in [
        (
            json!({"kind":"inspect_command","command_id":command}),
            &snapshot,
        ),
        (
            json!({"kind":"inspect_claim","request_id":empty_key}),
            &historical_empty,
        ),
    ] {
        let response = client
            .post(format!("{base}{}", transport::http::PATH))
            .json(&json!({
                "channel_version":9,
                "node_id":session.node,
                "fencing_token":session.token,
                "lease_epoch":session.epoch,
                "operation":operation
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        let bytes = response.bytes().await.unwrap();
        let parsed = MailboxWireMetadata::from_json_slice(&bytes).unwrap();
        assert_eq!(&serde_json::to_value(parsed).unwrap(), expected);
    }
    assert_eq!(
        run(
            &session,
            json!({"kind":"inspect_command","command_id":MailboxCommandId::new()})
        )
        .await
        .unwrap()["result"]["kind"],
        "not_found"
    );
    let private = saved(
        &session,
        &client,
        &base,
        sender,
        "prepared-dispatch-saved-body",
    )
    .await;
    let correction = EventId::new();
    let intent = json!({"kind":"publish_saved","report_event_id":private.event,"correction_id":correction,"reason":"Publish saved original through prepared adapter"});
    assert_eq!(
        run(&session, intent.clone()).await.unwrap()["result"]["kind"],
        "denied"
    );
    grant_admin(
        &pool,
        tenant,
        owner,
        role,
        &format!("prepared-admin-{role}"),
    )
    .await;
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    let published = run(&session, intent.clone()).await.unwrap();
    assert_eq!(published["result"]["kind"], "correction_published");
    assert_eq!(published["result"]["replayed"], false);
    no_body(&published);
    let before = unchanged(&pool, tenant).await;
    let again = run(&session, intent).await.unwrap();
    assert_eq!(
        again["result"]["reply_message_id"],
        published["result"]["reply_message_id"]
    );
    assert_eq!(again["result"]["replayed"], true);
    assert_eq!(
        held(&pool, tenant).await["calls"],
        1,
        "unknown full hold survives publication"
    );
    // Existing correction also records a NoOp administrative effect; its
    // original unknown accounting and reply/ACK remain fixed.
    let after = unchanged(&pool, tenant).await;
    assert_eq!(&after[..after.len() - 1], &before[..before.len() - 1]);
    assert_eq!(after.last().unwrap()[0], before.last().unwrap()[0]);
    assert_eq!(
        after.last().unwrap()[1].as_i64().unwrap(),
        before.last().unwrap()[1].as_i64().unwrap() + 1
    );
    let missing = run(
        &session,
        json!({"kind":"receipt","command_id":MailboxCommandId::new()}),
    )
    .await
    .unwrap();
    assert_eq!(missing["result"]["kind"], "refused");
    assert_eq!(missing["result"]["reason"]["code"], "not_found");
    no_body(&missing);
    sqlx::query("UPDATE authority_grants SET status='active' WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    assert!(matches!(
        transport::dispatch(
            &session.state,
            request(&session, json!({"kind":"claim","request_id":key}))
        )
        .await,
        Err(transport::Error::Claim(claim::Error::Conflict))
    ));
    let before = unchanged(&pool, tenant).await;
    let (holder, holder_pid) = block_accounting(&pool, tenant, command).await;
    let at:OffsetDateTime=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let job = tokio::spawn(async move {
        transport::dispatch(
            &worker.state,
            request(&worker, json!({"kind":"receipt","command_id":command})),
        )
        .await
    });
    let waiter = wait_accounting(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "lease_expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    assert!(matches!(
        job.await.unwrap(),
        Err(transport::Error::Claim(claim::Error::Caller(
            MailboxCallerError::Ineligible
        )))
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    let uncertain = transport::Error::from(claim::Error::Caller(MailboxCallerError::Guard(
        GuardError::CommitDeadline,
    )));
    assert!(matches!(
        uncertain,
        transport::Error::Claim(claim::Error::Caller(MailboxCallerError::Guard(
            GuardError::CommitDeadline
        )))
    ));
    assert_eq!(
        uncertain.to_string(),
        "prepared mailbox service did not complete"
    );
    println!(
        "The signed channel 9 inspection responses decode as original metadata in the Node reader. \
         Original creation carries the full 64 KiB body. Replay, Empty, receipt, report, inspection \
         and correction metadata are bounded and body-free. Fixed receipts and the unknown hold \
         survive. Correction requires explicit Admin and Send authority. A new lease conflicts \
         with the original claim. An unchanged accounting wait {holder_pid}->{waiter} crosses lease \
         expiry and produces a typed refusal with the original accounting intact. The commit deadline \
         check covers typed conversion. Native commit faults, host and provider behavior have separate checks."
    );
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
