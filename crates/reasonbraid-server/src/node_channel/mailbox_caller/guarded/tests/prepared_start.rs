//! Actual signed private HTTP check; no original Node/host producer is enabled.
use super::factory_replay::unchanged;
use super::offer_reader::Session;
use super::transport_receipt::{held, offer, policy};
use super::*;
use crate::mailbox::transport::{codec, http, metadata};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, MailboxCommandId, RiskClass,
    TargetSelector,
};

fn envelope(session: &Session, command: MailboxCommandId) -> Value {
    json!({"channel_version":9,"node_id":session.node,"fencing_token":session.token,
        "lease_epoch":session.epoch,"operation":{"kind":"check_start","command_id":command}})
}
pub(super) async fn response(client: &reqwest::Client, url: &str, value: &Value) -> (u16, Value) {
    let result = client
        .post(url)
        .timeout(Duration::from_secs(30))
        .json(value)
        .send()
        .await
        .unwrap();
    let status = result.status().as_u16();
    assert_eq!(
        result.headers()[reqwest::header::CONTENT_TYPE],
        "application/json"
    );
    let bytes = result.bytes().await.unwrap();
    assert!(bytes.len() <= metadata::MAX_JSON_BYTES);
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn private_start_check_is_strict_scoped_body_free_and_not_publicly_mounted() {
    metadata::tests::check_bound();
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
        json!({"kind":"human","name":"start-http-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"start-http-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"start-http-sender","tenant_id":tenant}),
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
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1")
        .bind(role).execute(&pool).await.unwrap();
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("start-http-{role}"),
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
        valid_from: Utc::now(),
        expires_at: Utc::now() + chrono::Duration::minutes(20),
        status: GrantStatus::Active,
    };
    crate::authority::create_grant(&pool, &grant).await.unwrap();
    let until: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
        .fetch_one(&pool)
        .await
        .unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    let original = offer(&session, &client, &base, sender, "start-http-original").await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}{}", listener.local_addr().unwrap(), http::PATH);
    let router = http::prepared_router(state);
    let prepared = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let request = envelope(&session, original.command_id);
    let before = unchanged(&pool, tenant).await;
    let amount = held(&pool, tenant).await;
    assert_eq!(
        client
            .post(format!("{base}{}", http::PATH))
            .json(&request)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let (status, value) = response(&client, &url, &request).await;
    assert_eq!(status, 200);
    assert_eq!(value["channel_version"], 9);
    let result = &value["result"];
    let mut keys: Vec<_> = result
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "checked_at",
            "command_id",
            "handle_authorization_id",
            "kind",
            "lease_epoch",
            "node_id",
            "recipient_role",
            "send_authorization_id",
            "tenant_id"
        ]
    );
    assert_eq!(result["kind"], "start_checked");
    assert_eq!(result["command_id"], original.command_id.to_string());
    assert_eq!(result["tenant_id"], tenant);
    assert_eq!(result["recipient_role"], role);
    assert_eq!(result["node_id"], role);
    assert_eq!(result["lease_epoch"], epoch);
    assert!(
        serde_json::from_value::<DateTime<Utc>>(result["checked_at"].clone()).unwrap()
            >= original.decided_at
    );
    assert_ne!(
        result["handle_authorization_id"],
        result["send_authorization_id"]
    );
    assert!(!value.to_string().contains(&session.token));
    assert_eq!(
        response(&client, &url, &envelope(&session, MailboxCommandId::new()))
            .await
            .1["result"]["kind"],
        "not_found"
    );
    for selector in [
        "tenant_id",
        "recipient_role",
        "root",
        "held",
        "profile",
        "extensions",
    ] {
        let mut bad = request.clone();
        bad["operation"][selector] = json!("participant-secret-selector");
        let (status, value) = response(&client, &url, &bad).await;
        assert_eq!(status, 400);
        assert_eq!(value["code"], "invalid_command");
        assert!(!value.to_string().contains("secret"));
    }
    let duplicate = serde_json::to_string(&request).unwrap().replace(
        "\"kind\":\"check_start\"",
        "\"command_id\":\"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff\",\"kind\":\"check_start\"",
    );
    assert_eq!(
        client
            .post(&url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(duplicate)
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    let mut bad = request.clone();
    bad["operation"]["command_id"] = json!(role);
    assert_eq!(response(&client, &url, &bad).await.0, 400);
    bad = request.clone();
    bad["fencing_token"] = json!("fnc_wrong-secret");
    assert_eq!(response(&client, &url, &bad).await.0, 401);
    // Revoke every actual recipient Send grant, including enrollment defaults.
    let revoked:Vec<String>=sqlx::query_scalar("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 AND status='active' AND actions @> '[\"message_send\"]'::jsonb RETURNING grant_id")
        .bind(tenant).bind(role).fetch_all(&pool).await.unwrap();
    assert!(!revoked.is_empty());
    let (status, denied) = response(&client, &url, &request).await;
    assert_eq!(status, 200);
    assert_eq!(denied["result"]["kind"], "denied");
    let action: String = sqlx::query_scalar(
        "SELECT action FROM authorization_records WHERE record_id=$1 AND decision='denied'",
    )
    .bind(denied["result"]["authorization_id"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(action, "message_send");
    sqlx::query("UPDATE authority_grants SET status='active' WHERE grant_id=ANY($1)")
        .bind(&revoked)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(unchanged(&pool, tenant).await, before);
    // A distinct expiry creates a real version2. Exact config replay is a
    // documented no-op200 and would not test captured-version refusal.
    policy(
        &client,
        &base,
        tenant,
        role,
        owner,
        Some(1),
        until + chrono::Duration::minutes(1),
    )
    .await;
    let after_policy = unchanged(&pool, tenant).await;
    let (_, refused) = response(&client, &url, &request).await;
    assert_eq!(refused["result"]["kind"], "refused");
    assert_eq!(refused["result"]["reason"]["code"], "ineligible");
    assert_eq!(refused["result"]["reason"]["reason"], "policy_changed");
    assert_eq!(unchanged(&pool, tenant).await, after_policy);
    assert_eq!(held(&pool, tenant).await, amount);
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    assert_eq!(response(&client, &url, &request).await.0, 401);
    assert_eq!(
        response(&client, &url, &envelope(&session, original.command_id))
            .await
            .1["result"]["reason"]["code"],
        "ineligible"
    );
    assert_eq!(unchanged(&pool, tenant).await, after_policy);
    assert!(serde_json::to_vec(&request).unwrap().len() <= codec::MAX_REQUEST_JSON_BYTES);
    println!("private check_start HTTP witness: unchanged public404, actual signed caller exact scoped/time/audit metadata only; strict selectors/duplicate/wrong-ID reject, bad/fenced credential401, actual Send revocation denied, policy replacement refuses across current lease; fixed request{}/metadata22528 caps and independent shape witnesses; domain/held unchanged; no Node/host owner/provider/production9/full qualification",codec::MAX_REQUEST_JSON_BYTES);
    drop(channel);
    prepared.abort();
    server.abort();
    assert!(prepared.await.unwrap_err().is_cancelled());
    assert!(server.await.unwrap_err().is_cancelled());
    pool.close().await;
}
