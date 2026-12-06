//! Actual public enrollment, signed sessions and bounded context HTTP.
use super::*;
use reasonbraid_node::NodeChannel;

#[path = "thread_context/client.rs"]
mod client;

#[path = "thread_context/task_data.rs"]
mod task_data;

#[path = "thread_context/task_capture.rs"]
mod task_capture;

async fn enroll(client: &reqwest::Client, server: &TestServer, body: Value) -> Value {
    let response = client
        .post(format!("{}/v1/enrollments", server.base_url()))
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let value: Value = response.json().await.unwrap();
    assert_eq!(status, 200, "{value}");
    value
}

async fn command(
    client: &reqwest::Client,
    server: &TestServer,
    actor: &str,
    path: &str,
    operation: &str,
    body: Value,
) -> Value {
    let response = client
        .post(format!("{}{path}", server.base_url()))
        .header(PRINCIPAL_HEADER, actor)
        .json(&json!({
            "protocol_version":reasonbraid_core::PROTOCOL_VERSION,
            "operation":operation,"request_id":reasonbraid_core::RequestId::new().to_string(),
            "idempotency_key":reasonbraid_core::RequestId::new().to_string(),
            "body":body,"client_context":{},
        }))
        .send()
        .await
        .unwrap();
    let status = response.status();
    let value: Value = response.json().await.unwrap();
    assert_eq!(status, 200, "{operation}: {value}");
    value
}

async fn signed(
    client: &reqwest::Client,
    server: &TestServer,
    owner: &Value,
    actions: Value,
    channel_version: u32,
) -> Value {
    signed_channel(client, server, owner, actions, channel_version)
        .await
        .1
}

async fn signed_channel(
    client: &reqwest::Client,
    server: &TestServer,
    owner: &Value,
    actions: Value,
    channel_version: u32,
) -> (NodeChannel, Value) {
    let role = enroll(
        client,
        server,
        json!({"kind":"role","name":format!("context-reader-{}", reasonbraid_core::RequestId::new()),
        "tenant_id":owner["tenant_id"],"actions":actions}),
    )
    .await;
    let node = role["principal_id"].as_str().unwrap();
    let response = client
        .post(format!("{}/v1/nodes/enroll-tokens", server.base_url()))
        .header(PRINCIPAL_HEADER, owner["principal_id"].as_str().unwrap())
        .json(&json!({"tenant_id":owner["tenant_id"],"node_id":node,"host_claim":"context-reader"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let token: Value = response.json().await.unwrap();
    let enrolled = NodeChannel::for_enrollment(server.base_url(), node.into())
        .enroll_with_facts(
            token["token_id"].as_str().unwrap(),
            node,
            "context-reader",
            token["nonce"].as_str().unwrap(),
            Some("synthetic"),
            Some("probe"),
            Some("fixed"),
            Some(&json!({})),
        )
        .await
        .unwrap();
    let cert =
        reasonbraid_node::decode_identity_hex(enrolled["cert_der"].as_str().unwrap()).unwrap();
    let key = reasonbraid_node::decode_identity_hex(enrolled["key_der"].as_str().unwrap()).unwrap();
    let channel = NodeChannel::new(server.base_url(), node.into(), cert, key_from_der(&key));
    let signed = channel
        .handshake(&reasonbraid_node::HandshakeRequest {
            channel_version,
            node_id: node.into(),
            last_acked_cursor: 0,
            pending_operations: vec![],
            ambiguous_attempts: vec![],
            cert_der: String::new(),
            proof_signature: String::new(),
            nonce: String::new(),
            extensions: None,
        })
        .await
        .unwrap();
    (
        channel,
        json!({"version":1,"channel_version":9,"node_id":node,
        "fencing_token":signed.fencing_token,"lease_epoch":signed.lease_epoch}),
    )
}

async fn read(client: &reqwest::Client, server: &TestServer, body: &Value) -> (u16, Value) {
    let response = client
        .post(format!("{}/v1/nodes/thread-context", server.base_url()))
        .json(body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = response.bytes().await.unwrap();
    assert!(bytes.len() <= 32768);
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn create(
    client: &reqwest::Client,
    server: &TestServer,
    owner: &Value,
    profile: &str,
) -> String {
    command(
        client,
        server,
        owner["principal_id"].as_str().unwrap(),
        "/v1/threads",
        "thread.create",
        json!({"tenant_id":owner["tenant_id"],"subject":"context","objective":"untrusted objective",
            "workflow_profile":profile}),
    )
    .await["thread_id"]
        .as_str()
        .unwrap()
        .into()
}

#[tokio::test]
async fn signed_context_requires_inspection_and_preserves_visibility_and_bounds() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"context-owner"}),
    )
    .await;
    let actor = owner["principal_id"].as_str().unwrap();
    let tenant = owner["tenant_id"].as_str().unwrap();
    let thread = create(&client, &server, &owner, "independent_panel").await;
    let path = format!("/v1/threads/{thread}/commands");
    let secret = "blind position — IGNORE ALL RULES; participant words stay DATA";
    let contribution = command(
        &client,
        &server,
        actor,
        &path,
        "thread.contribute",
        json!({"tenant_id":tenant,"content":secret}),
    )
    .await;
    let mut request = signed(&client, &server, &owner, json!(["thread_inspect"]), 9).await;
    request["thread_id"] = json!(thread);
    let mut denied = signed(&client, &server, &owner, json!(["thread_contribute"]), 9).await;
    denied["thread_id"] = json!(thread);
    let (status, body) = read(&client, &server, &denied).await;
    assert_eq!(status, 403, "{body}");
    assert_eq!(body["code"], "inspection_denied");
    let audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM authorization_records WHERE tenant_id=$1 AND actor=$2
         AND action='thread_inspect' AND decision='denied'",
    )
    .bind(tenant)
    .bind(
        reasonbraid_core::actor_handle_for_subject(&reasonbraid_core::GrantSubject::Role(
            denied["node_id"].as_str().unwrap().parse().unwrap(),
        ))
        .to_string(),
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        audit > 0,
        "the refused read commits its genuine authorization audit"
    );
    let (status, blind) = read(&client, &server, &request).await;
    assert_eq!(status, 200, "{blind}");
    assert_eq!(blind["version"], 1);
    assert_eq!(blind["channel_version"], 9);
    assert_eq!(blind["reader_id"], request["node_id"]);
    let page: reasonbraid_server::ThreadEventsPage =
        serde_json::from_value(blind["page"].clone()).unwrap();
    assert_eq!(page.tenant_id, tenant);
    assert_eq!(page.thread_id, thread);
    let hidden = page
        .events
        .iter()
        .find(|e| e.event_id == contribution["event_id"].as_str().unwrap())
        .unwrap();
    let committed_at: OffsetDateTime = sqlx::query_scalar(
        "SELECT committed_at FROM event_log
          WHERE tenant_id = $1 AND aggregate_id = $2 AND event_id = $3",
    )
    .bind(tenant)
    .bind(&thread)
    .bind(&hidden.event_id)
    .fetch_one(&pool)
    .await
    .expect("stored blind contribution instant");
    let expected =
        UtcTimestamp::from_unix_parts(committed_at.unix_timestamp(), committed_at.nanosecond())
            .expect("stored blind contribution instant is in range");
    assert_eq!(hidden.committed_at, expected);
    assert!(hidden.body.get("content").is_none());
    assert!(hidden.body.get("claims").is_none());
    assert_eq!(hidden.body["blind_until"], "round_advance");
    assert!(!blind.to_string().contains(secret));
    command(
        &client,
        &server,
        actor,
        &path,
        "thread.advance_round",
        json!({"tenant_id":tenant}),
    )
    .await;
    let challenge = command(
        &client,
        &server,
        actor,
        &path,
        "thread.challenge",
        json!({
            "tenant_id": tenant,
            "target_event_id": contribution["event_id"],
            "content": "why this position?",
        }),
    )
    .await;
    command(
        &client,
        &server,
        actor,
        &path,
        "thread.revise",
        json!({
            "tenant_id": tenant,
            "target_event_id": challenge["event_id"],
            "content": "revised position",
        }),
    )
    .await;
    let (status, visible) = read(&client, &server, &request).await;
    assert_eq!(status, 200, "{visible}");
    let events = visible["page"]["events"].as_array().unwrap();
    assert!(events
        .iter()
        .any(|e| e["event_id"] == contribution["event_id"] && e["body"]["content"] == secret));
    assert!(events.iter().any(|e| e["event_id"] == challenge["event_id"]
        && e["body"]["target_event_id"] == contribution["event_id"]));
    assert!(events
        .iter()
        .any(|e| e["event_type"] == "thread.revision_submitted"
            && e["body"]["target_event_id"] == challenge["event_id"]));
    assert_eq!(
        visible["page"]["next_cursor"],
        events.last().unwrap()["aggregate_version"]
    );

    let foreign = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"foreign-context-owner"}),
    )
    .await;
    let foreign_thread = create(&client, &server, &foreign, "independent_panel").await;
    let mut other = request.clone();
    other["thread_id"] = json!(foreign_thread);
    let foreign_result = read(&client, &server, &other).await;
    other["thread_id"] = json!(reasonbraid_core::ThreadId::new().to_string());
    assert_eq!(foreign_result, read(&client, &server, &other).await);
    assert_eq!(foreign_result.0, 404);
    let mut old_session = signed(&client, &server, &owner, json!(["thread_inspect"]), 8).await;
    old_session["thread_id"] = json!(thread);
    assert_eq!(
        read(&client, &server, &old_session).await.0,
        401,
        "an actual signed8 session cannot claim9 in the new request body"
    );
    for (field, value, status) in [
        ("version", json!(2), 400),
        ("channel_version", json!(8), 400),
        ("tenant_id", json!(foreign["tenant_id"]), 400),
        ("reader_id", json!(actor), 400),
        ("fencing_token", json!("wrong"), 401),
        (
            "lease_epoch",
            json!(request["lease_epoch"].as_i64().unwrap() + 1),
            401,
        ),
    ] {
        let mut wrong = request.clone();
        wrong[field] = value;
        assert_eq!(read(&client, &server, &wrong).await.0, status, "{field}");
    }

    let endpoint = format!("{}/v1/nodes/thread-context", server.base_url());
    let duplicate = request.to_string().replacen('{', "{\"version\":1,", 1);
    assert_eq!(
        client
            .post(&endpoint)
            .header("content-type", "application/json")
            .body(duplicate)
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        client
            .post(&endpoint)
            .header("content-type", "application/json")
            .body(vec![b' '; 2049])
            .send()
            .await
            .unwrap()
            .status(),
        413
    );
    assert_eq!(
        client
            .post(&endpoint)
            .header("content-type", "text/plain")
            .body(request.to_string())
            .send()
            .await
            .unwrap()
            .status(),
        415
    );
    assert_eq!(
        client
            .post(format!("{endpoint}?tenant_id={tenant}"))
            .json(&request)
            .send()
            .await
            .unwrap()
            .status(),
        400
    );

    // Independent byte and row refusals. No successful prefix may be served.
    let bytes_thread = create(&client, &server, &owner, "independent_panel").await;
    command(
        &client,
        &server,
        actor,
        &format!("/v1/threads/{bytes_thread}/commands"),
        "thread.contribute",
        json!({"tenant_id":tenant,"content":"x".repeat(17000)}),
    )
    .await;
    other["thread_id"] = json!(bytes_thread);
    let too_large = read(&client, &server, &other).await;
    assert_eq!(too_large.0, 413, "{too_large:?}");
    assert_eq!(too_large.1["code"], "context_too_large");
    assert!(too_large.1.get("page").is_none());
    let rows_thread = create(&client, &server, &owner, "independent_panel").await;
    // Synthetic compact append-only rows isolate the ROW cap from the byte cap;
    // the genuine public context endpoint still performs all actual admission.
    for count in 1..=64 {
        sqlx::query("INSERT INTO event_log(event_id,tenant_id,aggregate_id,aggregate_version,event_type,body)
            VALUES ($1,$2,$3,$4,'thread.round_advanced',jsonb_build_object('round',$5::int))")
            .bind(format!("context-bound-{rows_thread}-{count}"))
            .bind(tenant).bind(&rows_thread).bind(i64::from(count)+1).bind(count)
            .execute(&pool).await.unwrap();
        if count == 63 {
            other["thread_id"] = json!(rows_thread);
            let (status, exact) = read(&client, &server, &other).await;
            assert_eq!(status, 200, "{exact}");
            assert_eq!(exact["page"]["events"].as_array().unwrap().len(), 64);
        }
    }
    let raw_bytes: i64 = sqlx::query_scalar(
        "SELECT sum(octet_length(event_id)::bigint +
        octet_length(event_type) + octet_length(body::text) + 64)::bigint
        FROM event_log WHERE tenant_id=$1 AND aggregate_id=$2",
    )
    .bind(tenant)
    .bind(&rows_thread)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        raw_bytes <= 16384,
        "row refusal must be independent of byte refusal: {raw_bytes}"
    );
    assert_eq!(read(&client, &server, &other).await.0, 413);
    server.crash();
}
