//! Actual signed window and waiting mail; no producer or old-binary recovery.
use super::*;
use reasonbraid_core::RequestId;
use reasonbraid_node::{HandshakeResponse, MailboxExchangeError, MailboxWireOperation};

const EVENT: &str = "evt_mailbox_window_8";
const OPERATION: &str = "op_mailbox_window_8";
const BODY: &str = "still waiting for the role\r\né🦀";

fn frame8(node: &str, lease: &HandshakeResponse, extra: Value) -> Value {
    let mut body = json!({"channel_version":8,"node_id":node,
        "fencing_token":lease.fencing_token,"lease_epoch":lease.lease_epoch});
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    body
}

async fn post(client: &reqwest::Client, server: &TestServer, route: &str, body: Value) -> Value {
    let response = client
        .post(format!("{}/v1/nodes/{route}", server.base_url()))
        .timeout(std::time::Duration::from_secs(10))
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let value: Value = response.json().await.unwrap();
    assert_eq!(status, 200, "{route}: {value}");
    value
}

async fn waiting(client: &reqwest::Client, server: &TestServer, role: &str, message: &str) {
    let response = client
        .get(format!("{}/v1/messages", server.base_url()))
        .header(PRINCIPAL_HEADER, role)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let page: Value = response.json().await.unwrap();
    let messages = page["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["message_id"], message);
    assert_eq!(messages[0]["body"], BODY);
    assert!(messages[0]["acknowledged_at"].is_null());
}

async fn mailbox_rows(pool: &PgPool, tenant: &str) -> (i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1), (SELECT count(*) FROM mailbox_allocations WHERE tenant_id=$1), (SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1)")
        .bind(tenant).fetch_one(pool).await.unwrap()
}

#[tokio::test]
async fn signed8_keeps_mail_waiting_while_original_receipts_drain_across_signed9_upgrade() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let human = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"mailbox-window-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-window-recipient","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-window-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let response = client
        .post(format!("{}/v1/messages", server.base_url()))
        .header(PRINCIPAL_HEADER, sender)
        .json(&json!({"recipient_role":role,"kind":"question","body":BODY,
            "idempotency_key":"mailbox-window-input"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let message = response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();
    waiting(&client, &server, role, &message).await;

    let (cert, key) = seed_node_in_tenant(&pool, tenant, role).await;
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        role.into(),
        cert,
        key_from_der(&key),
    );
    let state = NodeChannelState::new(
        pool.clone(),
        Arc::new(ensure_server_ca(&pool).await.unwrap()),
    );
    // Ordinary channel fixture DATA only: no admission or mailbox text/owner.
    let cursor = state
        .enqueue(
            role,
            "cmd_mailbox_window_ordinary",
            tenant,
            "thr_mailbox_window_fixture",
            &json!({"operation":"contribute","command_id":"cmd_mailbox_window_ordinary"}),
        )
        .await
        .unwrap();
    let mut request = handshake(role);
    request.channel_version = PREVIOUS_CHANNEL_VERSION;
    let lease8 = channel.handshake(&request).await.unwrap();
    assert_answered_in_version_8(
        "handshake-response",
        &serde_json::to_value(&lease8).unwrap(),
    );
    assert_eq!(channel.handshake_channel_version().unwrap(), Some(8));
    assert_eq!(lease8.replay.len(), 1);

    let operation = MailboxWireOperation::Claim {
        request_id: RequestId::new(),
    };
    assert!(matches!(
        channel.prepare_mailbox_exchange(
            operation.clone(),
            tenant.parse().unwrap(),
            role.parse().unwrap()
        ),
        Err(MailboxExchangeError::RequiresChannel9)
    ));
    let audits: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    let response = client
        .post(format!("{}/v1/nodes/mailbox", server.base_url()))
        .json(
            &json!({"channel_version":9,"node_id":role,"fencing_token":lease8.fencing_token,
            "lease_epoch":lease8.lease_epoch,"operation":operation}),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
    assert_eq!(
        response.json::<Value>().await.unwrap()["code"],
        "unauthorized"
    );
    assert_eq!(mailbox_rows(&pool, tenant).await, (0, 0, 0));
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM authorization_records WHERE tenant_id=$1"
        )
        .bind(tenant)
        .fetch_one(&pool)
        .await
        .unwrap(),
        audits
    );

    let polled = post(
        &client,
        &server,
        "poll",
        frame8(role, &lease8, json!({"after_cursor":0})),
    )
    .await;
    assert_answered_in_version_8("poll-response", &polled);
    assert_eq!(polled["commands"].as_array().unwrap().len(), 1);
    assert_eq!(
        polled["commands"][0]["payload"],
        json!({"operation":"contribute","command_id":"cmd_mailbox_window_ordinary"})
    );
    assert!(!polled.to_string().contains("still waiting for the role"));
    let payload = json!({"event_type":"ready"});
    let receipt = post(
        &client,
        &server,
        "events",
        frame8(
            role,
            &lease8,
            json!({"event_id":EVENT,"operation_id":OPERATION,"payload":payload}),
        ),
    )
    .await;
    assert_answered_in_version_8("events-receipt", &receipt);
    assert_eq!(receipt["accepted"], true);
    let ack = post(
        &client,
        &server,
        "ack",
        frame8(role, &lease8, json!({"ack_cursor":cursor})),
    )
    .await;
    assert_answered_in_version_8("ack-response", &ack);
    assert_eq!(acked_rows(&pool, role).await, 1);
    let beat = post(
        &client,
        &server,
        "heartbeat",
        frame8(role, &lease8, json!({})),
    )
    .await;
    assert_answered_in_version_8("heartbeat-response", &beat);
    waiting(&client, &server, role, &message).await;

    request.channel_version = CHANNEL_VERSION;
    request.last_acked_cursor = cursor;
    request.pending_operations = vec![OPERATION.into()];
    let lease9 = channel.handshake(&request).await.unwrap();
    assert_eq!(lease9.channel_version, 9);
    assert!(lease9.replay.is_empty());
    assert!(lease9
        .known_events
        .iter()
        .any(|known| known.event_id == EVENT && known.operation_id == OPERATION));
    // The original version8 emission is resent unchanged under the renewed
    // lease; knowing9 is not permission to rewrite its saved identity/version.
    let receipt = channel
        .send_event_at_version(8, EVENT, OPERATION, &payload)
        .await
        .unwrap();
    assert_eq!(receipt.channel_version, 8);
    let stored: Vec<(String, Value)> = sqlx::query_as(
        "SELECT operation_id,payload FROM node_events WHERE node_id=$1 AND event_id=$2",
    )
    .bind(role)
    .bind(EVENT)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(stored, vec![(OPERATION.into(), payload)]);
    let capture = channel
        .prepare_mailbox_exchange(operation, tenant.parse().unwrap(), role.parse().unwrap())
        .unwrap();
    assert_eq!(capture.handshake_channel_version_data(), Some(9));
    // A capture is provenance, not actual delivery or execution permission.
    drop(capture);
    assert_eq!(mailbox_rows(&pool, tenant).await, (0, 0, 0));
    waiting(&client, &server, role, &message).await;
    assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM role_messages WHERE tenant_id=$1 AND message_id=$2 AND acknowledged_at IS NULL")
        .bind(tenant).bind(message).fetch_one(&pool).await.unwrap(), 1);
    println!("signed8 waiting-mail witness: frozen8 ordinary replies/no mailbox command; original version8 event/ACK/heartbeat drain, signed8 client capture and forged9 body refuse before mailbox/audit effects; actual signed9 upgrade recognizes same event, original8 resend once, current9 capture supplies no delivery/producer authority and full mail remains readable/unacknowledged. No old executable/journal/rollback/full qualification");
}
