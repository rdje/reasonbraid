//! Real production mailbox9 HTTP. Report/H configuration remains synthetic,
//! not host, producer or issuer qualification.
use super::factory_replay::unchanged;
use super::offer_reader::Session;
use super::transport_receipt::policy;
use super::*;
use crate::mailbox::{
    claim,
    transport::{self, codec, http},
};
use futures_util::StreamExt;
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxCommandId,
    MailboxOutcome, MailboxReport, MailboxUsage, ProviderAttemptId, RequestId, RiskClass,
    TargetSelector, UtcTimestamp,
};
use std::time::Instant;
use time::OffsetDateTime;

fn envelope(session: &Session, operation: Value) -> Value {
    json!({"channel_version":9,"node_id":session.node,"fencing_token":session.token,
        "lease_epoch":session.epoch,"operation":operation})
}
async fn response(
    client: &reqwest::Client,
    url: &str,
    value: &Value,
) -> (reqwest::StatusCode, Value) {
    let result = client
        .post(url)
        .timeout(Duration::from_secs(30))
        .json(value)
        .send()
        .await
        .unwrap();
    assert_eq!(
        result.headers()[reqwest::header::CONTENT_TYPE],
        "application/json"
    );
    let status = result.status();
    (status, result.json().await.unwrap())
}
async fn audits(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1")
        .bind(tenant)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn typed_uncertainty_mapping() {
    for error in [
        transport::Error::Claim(claim::Error::Caller(MailboxCallerError::Guard(
            GuardError::CommitDeadline,
        ))),
        transport::Error::Report(crate::mailbox::settlement::report::guarded::Error::Caller(
            MailboxCallerError::Guard(GuardError::Commit(sqlx::Error::Protocol(
                "participant-secret-driver-detail".into(),
            ))),
        )),
    ] {
        let result = http::error_response(error);
        assert_eq!(
            result.status(),
            axum::http::StatusCode::INTERNAL_SERVER_ERROR
        );
        let bytes = axum::body::to_bytes(result.into_body(), 2048)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["code"], "commit_outcome_unconfirmed");
        assert!(!std::str::from_utf8(&bytes)
            .unwrap()
            .contains("participant-secret"));
    }
}

#[tokio::test]
async fn prepared_http_bounds_authenticates_and_keeps_failures_private() {
    typed_uncertainty_mapping().await;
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
    let url = format!("{base}{}", http::PATH);
    let key = RequestId::new();
    let before_versions = unchanged(&pool, tenant).await;
    let audit_versions = audits(&pool, tenant).await;
    // A body naming9 cannot upgrade an actual signed8 or unversioned lease.
    for version in [Some(8), None] {
        let (token, epoch) = if let Some(version) = version {
            let mut request = handshake(role);
            request.channel_version = version;
            let issued = channel.handshake(&request).await.unwrap();
            (issued.fencing_token, issued.lease_epoch)
        } else {
            let (token, epoch, _) = channel_state
                .issue_lease(role, UtcTimestamp::now())
                .await
                .unwrap();
            (token, epoch)
        };
        let candidate = Session {
            state: channel_state.clone(),
            node: role.into(),
            token,
            epoch,
        };
        let (status, value) = response(
            &client,
            &url,
            &envelope(&candidate, json!({"kind":"claim","request_id":key})),
        )
        .await;
        assert_eq!(status, 401);
        assert_eq!(value["code"], "unauthorized");
        assert_eq!(unchanged(&pool, tenant).await, before_versions);
        assert_eq!(audits(&pool, tenant).await, audit_versions);
    }
    // Even live credentials from a legacy-style write cannot inherit retained
    // signed9 metadata when only the token or only the epoch has changed.
    for change_token in [true, false] {
        let issued = channel.handshake(&handshake(role)).await.unwrap();
        let (token, epoch): (String, i64) = if change_token {
            sqlx::query_as("UPDATE node_leases SET fencing_token='fnc_controlled_protocol_drift' WHERE node_id=$1 RETURNING fencing_token,lease_epoch")
                .bind(role).fetch_one(&pool).await.unwrap()
        } else {
            sqlx::query_as("UPDATE node_leases SET lease_epoch=lease_epoch+1 WHERE node_id=$1 RETURNING fencing_token,lease_epoch")
                .bind(role).fetch_one(&pool).await.unwrap()
        };
        assert!(token != issued.fencing_token || epoch != issued.lease_epoch);
        let candidate = Session {
            state: channel_state.clone(),
            node: role.into(),
            token,
            epoch,
        };
        assert_eq!(
            response(
                &client,
                &url,
                &envelope(&candidate, json!({"kind":"claim","request_id":key}))
            )
            .await
            .0,
            401
        );
        assert_eq!(unchanged(&pool, tenant).await, before_versions);
        assert_eq!(audits(&pool, tenant).await, audit_versions);
    }
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1")
        .bind(role).execute(&pool).await.unwrap();
    let valid = envelope(&session, json!({"kind":"claim","request_id":key}));
    let before = unchanged(&pool, tenant).await;
    let audit_before = audits(&pool, tenant).await;
    for version in [7, 8, 10] {
        let mut bad = valid.clone();
        bad["channel_version"] = json!(version);
        let (status, value) = response(&client, &url, &bad).await;
        assert_eq!(status, 400);
        assert_eq!(value["code"], "protocol_incompatible");
    }
    let mut bad = valid.clone();
    bad["participant-secret-field"] = json!("credential-secret-value");
    let (status, value) = response(&client, &url, &bad).await;
    assert_eq!(status, 400);
    assert_eq!(value["code"], "invalid_command");
    assert!(!value.to_string().contains("secret"));
    let duplicate = serde_json::to_string(&valid)
        .unwrap()
        .replacen("{", "{\"lease_epoch\":1,", 1);
    let result = client
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(duplicate)
        .send()
        .await
        .unwrap();
    assert_eq!(result.status(), 400);
    for (name, value, status) in [
        (reqwest::header::CONTENT_TYPE, "text/plain", 415),
        (reqwest::header::CONTENT_ENCODING, "gzip", 415),
    ] {
        // Observe only nonsecret media headers of the original failed fixture.
        let prior = client
            .post(&url)
            .json(&valid)
            .header(name.clone(), value)
            .build()
            .unwrap();
        println!(
            "owned media fixture diagnostic: {} values {:?}",
            name,
            prior
                .headers()
                .get_all(&name)
                .iter()
                .map(|v| v.to_str().unwrap())
                .collect::<Vec<_>>()
        );
        let mut request = client.post(&url).body(serde_json::to_vec(&valid).unwrap());
        if name != reqwest::header::CONTENT_TYPE {
            request = request.header(reqwest::header::CONTENT_TYPE, "application/json");
        }
        let result = request.header(name.clone(), value).send().await.unwrap();
        assert_eq!(result.status(), status, "single explicit {name}");
    }
    assert_eq!(
        response(&client, &format!("{url}?tenant_id=secret-selector"), &valid)
            .await
            .0,
        400
    );
    let oversized = vec![b'x'; codec::MAX_REQUEST_JSON_BYTES + 1];
    let result = client
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(oversized.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(result.status(), 413);
    let chunks = futures_util::stream::iter([
        Ok::<_, std::io::Error>(oversized[..codec::MAX_REQUEST_JSON_BYTES].to_vec()),
        Ok(oversized[codec::MAX_REQUEST_JSON_BYTES..].to_vec()),
    ]);
    let result = client
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(reqwest::Body::wrap_stream(chunks))
        .send()
        .await
        .unwrap();
    assert_eq!(
        result.status(),
        413,
        "chunked excess is bounded before JSON syntax parsing"
    );
    let mut bad = valid.clone();
    bad["fencing_token"] = json!("fnc_not-current-secret");
    let result = client
        .post(&url)
        .header(crate::PRINCIPAL_HEADER, owner)
        .json(&bad)
        .send()
        .await
        .unwrap();
    assert_eq!(
        result.status(),
        401,
        "development principal cannot supply node authority"
    );
    let value: Value = result.json().await.unwrap();
    assert_eq!(value["code"], "unauthorized");
    assert!(!value.to_string().contains("secret"));
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(audits(&pool, tenant).await, audit_before);
    let mut exact = serde_json::to_vec(&valid).unwrap();
    exact.resize(codec::MAX_REQUEST_JSON_BYTES, b' ');
    let result = client
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(exact)
        .send()
        .await
        .unwrap();
    assert_eq!(result.status(), 200);
    let empty: Value = result.json().await.unwrap();
    assert_eq!(empty["result"]["kind"], "empty");
    let identity = client
        .post(&url)
        .json(&valid)
        .header(reqwest::header::CONTENT_ENCODING, "Identity")
        .send()
        .await
        .unwrap();
    assert_eq!(
        identity.status(),
        200,
        "uncompressed identity token is case insensitive"
    );
    let body = format!("{}zz\r\n", "🦀".repeat(16383));
    assert_eq!(body.len(), 65536);
    let sent=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":role,"kind":"question","body":body,"idempotency_key":"prepared-http-original"})).send().await.unwrap();
    assert_eq!(sent.status(), 201);
    let input = sent.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let claim_key = RequestId::new();
    let request = envelope(&session, json!({"kind":"claim","request_id":claim_key}));
    let (status, original) = response(&client, &url, &request).await;
    assert_eq!(status, 200);
    assert_eq!(original["result"]["kind"], "original");
    assert_eq!(original["result"]["command"]["input"]["body"], body);
    let command: MailboxCommandId =
        serde_json::from_value(original["result"]["command"]["command_id"].clone()).unwrap();
    let (_, known) = response(&client, &url, &request).await;
    assert_eq!(known["result"]["kind"], "claim_known");
    assert!(!known.to_string().contains("body"));
    let answer = "\u{1}".repeat(65536);
    let event = EventId::new();
    let report = MailboxReport {
        command_id: command,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::Answer {
            body: reasonbraid_core::MailboxBody::new(answer.clone()).unwrap(),
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    };
    let request = envelope(
        &session,
        json!({"kind":"report","event_id":event,"report":report}),
    );
    sqlx::query("CREATE FUNCTION prepared_http_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'participant-secret-storage-detail' USING ERRCODE='23514'; END $$")
        .execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER prepared_http_fault BEFORE INSERT ON mailbox_report_receipts FOR EACH ROW EXECUTE FUNCTION prepared_http_fault()")
        .execute(&pool).await.unwrap();
    let before = unchanged(&pool, tenant).await;
    let audit_before = audits(&pool, tenant).await;
    let (status, value) = response(&client, &url, &request).await;
    assert_eq!(status, 500);
    assert_eq!(value["code"], "dependency_unavailable");
    assert!(!value.to_string().contains("secret"));
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(audits(&pool, tenant).await, audit_before);
    sqlx::query("DROP TRIGGER prepared_http_fault ON mailbox_report_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION prepared_http_fault()")
        .execute(&pool)
        .await
        .unwrap();
    let (status, accepted) = response(&client, &url, &request).await;
    assert_eq!(status, 200);
    assert_eq!(accepted["result"]["kind"], "report_accepted");
    assert_eq!(accepted["result"]["state"], "answered");
    let actual:String=sqlx::query_scalar("SELECT body FROM role_messages WHERE tenant_id=$1 AND reply_to=$2 AND sender_id=$3 AND recipient_role=$4")
        .bind(tenant).bind(&input).bind(role).bind(sender).fetch_one(&pool).await.unwrap();
    assert_eq!(actual, answer);
    let ack:bool=sqlx::query_scalar("SELECT acknowledged_at IS NOT NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2")
        .bind(tenant).bind(&input).fetch_one(&pool).await.unwrap();
    assert!(ack);
    let before = unchanged(&pool, tenant).await;
    let (_, replayed) = response(&client, &url, &request).await;
    assert_eq!(replayed["result"]["replayed"], true);
    assert_eq!(
        replayed["result"]["accepted_at"],
        accepted["result"]["accepted_at"]
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let (_, snapshot) = response(
        &client,
        &url,
        &envelope(
            &session,
            json!({"kind":"inspect_command","command_id":command}),
        ),
    )
    .await;
    assert_eq!(snapshot["result"]["kind"], "inspection");
    assert_eq!(snapshot["result"]["snapshot"]["state"]["state"], "answered");
    assert!(!snapshot.to_string().contains("body"));
    let before = unchanged(&pool, tenant).await;
    let audit_before = audits(&pool, tenant).await;
    let slow = futures_util::stream::once(async { Ok::<_, std::io::Error>(vec![b'{']) })
        .chain(futures_util::stream::pending());
    let started = Instant::now();
    let result = client
        .post(&url)
        .timeout(Duration::from_secs(30))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(reqwest::Body::wrap_stream(slow))
        .send()
        .await
        .unwrap();
    assert_eq!(result.status(), 408);
    assert!(started.elapsed() >= Duration::from_secs(14));
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(audits(&pool, tenant).await, audit_before);
    let obsolete = envelope(
        &session,
        json!({"kind":"inspect_command","command_id":command}),
    );
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    assert_eq!(response(&client, &url, &obsolete).await.0, 401);
    let (status, conflicted) = response(
        &client,
        &url,
        &envelope(&session, json!({"kind":"claim","request_id":claim_key})),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(conflicted["code"], "invalid_transition");
    println!("prepared HTTP witness: production mailbox9 on actual signed9 certificate-issued session; signed8/unknown/token-only/epoch-only drift401 before domain/audit effects; JSON/query/encoding/duplicate/old-version/credential/principal controls, exact{} and content-length/chunked excess gate before parser; original full64KiB UTF8+CRLF once and full64KiB sixfold Answer exact atomic reply/ACK, real receipt SQL fault500 sanitized and whole audit/quota/publication rollback; fixed report replay/inspection metadata, actual15-second streaming deadline408 with no state/audit writes, fenced credential401/new-lease conflict409; typed commit uncertainty mapping only, no actual commit fault/host/provider qualification",codec::MAX_REQUEST_JSON_BYTES);
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
