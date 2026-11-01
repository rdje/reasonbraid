//! Actual signed private archival transport; completion and usage remain fixture DATA.
use super::factory_replay::unchanged;
use super::offer_reader::Session;
use super::prepared_start::response;
use super::saved_correction::grant_admin;
use super::transport_receipt::{held, offer, policy};
use super::*;
use crate::mailbox::transport::{codec, http};
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxBody,
    MailboxFailureReason, MailboxOutcome, MailboxReport, MailboxUsage, ProviderAttemptId,
    RiskClass, TargetSelector,
};
fn envelope(session: &Session, operation: Value) -> Value {
    json!({"channel_version":9,"node_id":session.node,"fencing_token":session.token,
        "lease_epoch":session.epoch,"operation":operation})
}
fn report(session: &Session, kind: &str, event: EventId, report: &MailboxReport) -> Value {
    envelope(
        session,
        json!({"kind":kind,"event_id":event,"report":report}),
    )
}
#[tokio::test]
async fn uncertain_report_wire_archives_exact_data_without_reply_or_credit() {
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
        json!({"kind":"human","name":"uncertain-http-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"uncertain-http-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"uncertain-http-sender","tenant_id":tenant}),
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
        grant_id: format!("uncertain-http-{role}"),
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

    let first = offer(&session, &client, &base, sender, "uncertain-first").await;
    let known = offer(&session, &client, &base, sender, "uncertain-known-mode").await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}{}", listener.local_addr().unwrap(), http::PATH);
    let router = http::prepared_router(state);
    let prepared = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    // All current recipient H/S grants are revoked; bookkeeping needs current
    // original custody scope, not new publication or provider permissions.
    let revoked:Vec<(String,Value)>=sqlx::query_as("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2 AND status='active' AND (actions @> '[\"message_send\"]'::jsonb OR actions @> '[\"message_handle\"]'::jsonb) RETURNING grant_id,actions")
        .bind(tenant).bind(role).fetch_all(&pool).await.unwrap();
    assert!(revoked.len() >= 2);
    let body = "\u{1}".repeat(65536);
    let saved = MailboxReport {
        command_id: first.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new(&body).unwrap(),
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    };
    let event = EventId::new();
    let request = report(&session, "report_uncertain", event, &saved);
    assert!(serde_json::to_vec(&request).unwrap().len() <= codec::MAX_REQUEST_JSON_BYTES);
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
    let before = unchanged(&pool, tenant).await;
    let amount = held(&pool, tenant).await;
    let (status, accepted) = response(&client, &url, &request).await;
    assert_eq!(status, 200);
    assert_eq!(accepted["result"]["kind"], "report_accepted");
    assert_eq!(accepted["result"]["state"], "outcome_unknown");
    assert_eq!(accepted["result"]["replayed"], false);
    assert!(!accepted.to_string().contains("body"));
    let after = unchanged(&pool, tenant).await;
    for index in 0..before.len() {
        if ![3, 8].contains(&index) {
            assert_eq!(
                before[index], after[index],
                "only original accounting and receipt may change"
            );
        }
    }
    assert_eq!(
        held(&pool, tenant).await,
        amount,
        "zero report counts never credit uncertainty"
    );
    let (state,uncharged,unacked):(String,bool,bool)=sqlx::query_as("SELECT a.state,a.charged_dimensions IS NULL,m.acknowledged_at IS NULL FROM mailbox_commands c JOIN mailbox_command_accounting a USING(tenant_id,command_id) JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) WHERE c.command_id=$1")
        .bind(first.command_id.to_string()).fetch_one(&pool).await.unwrap();
    assert_eq!(
        (state.as_str(), uncharged, unacked),
        ("outcome_unknown", true, true)
    );
    let stored: String =
        sqlx::query_scalar("SELECT report_json FROM mailbox_report_receipts WHERE command_id=$1")
            .bind(first.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        MailboxReport::from_json_slice(stored.as_bytes()).unwrap(),
        saved
    );
    let mut replayed = accepted["result"].clone();
    replayed["replayed"] = json!(true);
    for kind in ["report_uncertain", "report"] {
        let (status, value) = response(&client, &url, &report(&session, kind, event, &saved)).await;
        assert_eq!(status, 200);
        assert_eq!(
            value["result"], replayed,
            "ordinary replay cannot promote a saved unknown"
        );
    }
    let (_, conflict) = response(
        &client,
        &url,
        &report(&session, "report_uncertain", EventId::new(), &saved),
    )
    .await;
    assert_eq!(conflict["result"]["reason"]["code"], "conflict");
    let mut bad = request.clone();
    bad["operation"]["completion_confirmed"] = json!(true);
    assert_eq!(response(&client, &url, &bad).await.0, 400);
    assert_eq!(unchanged(&pool, tenant).await, after);
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    assert_eq!(response(&client, &url, &request).await.0, 401);
    let (_, value) = response(
        &client,
        &url,
        &report(&session, "report_uncertain", event, &saved),
    )
    .await;
    assert_eq!(
        value["result"], replayed,
        "first receipt epoch/time stay fixed under newer carrier"
    );
    assert_eq!(unchanged(&pool, tenant).await, after);

    // Fault the later report insert after provisional unknown closure. The same
    // conservative mode also accepts non-Answer reports, matching local intent.
    let failure = MailboxReport {
        command_id: known.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: saved.usage.clone(),
    };
    let known_event = EventId::new();
    sqlx::query("CREATE FUNCTION uncertain_wire_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'controlled-private-storage-detail' USING ERRCODE='23514'; END $$")
        .execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER uncertain_wire_fault BEFORE INSERT ON mailbox_report_receipts FOR EACH ROW EXECUTE FUNCTION uncertain_wire_fault()")
        .execute(&pool).await.unwrap();
    let (status, error) = response(
        &client,
        &url,
        &report(&session, "report_uncertain", known_event, &failure),
    )
    .await;
    assert_eq!(status, 500);
    assert_eq!(error["code"], "dependency_unavailable");
    assert!(!error.to_string().contains("private-storage"));
    assert_eq!(unchanged(&pool, tenant).await, after);
    assert_eq!(held(&pool, tenant).await, amount);
    sqlx::query("DROP TRIGGER uncertain_wire_fault ON mailbox_report_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION uncertain_wire_fault()")
        .execute(&pool)
        .await
        .unwrap();
    // Separate synthetic known terminal for the other original, not an actual
    // host-completion proof. Uncertain mode must refuse its known receipt.
    let (_, known_receipt) = response(
        &client,
        &url,
        &report(&session, "report", known_event, &failure),
    )
    .await;
    assert_eq!(known_receipt["result"]["state"], "closed_no_reply");
    let after_known = unchanged(&pool, tenant).await;
    let amount = held(&pool, tenant).await;
    assert_eq!(
        response(
            &client,
            &url,
            &report(&session, "report_uncertain", known_event, &failure)
        )
        .await
        .0,
        409
    );
    assert_eq!(unchanged(&pool, tenant).await, after_known);
    assert_eq!(held(&pool, tenant).await, amount);

    // Explicit operator correction uses Admin+Send with Handle still revoked;
    // it publishes the saved answer without changing original unknown/held state.
    let send_grants: Vec<_> = revoked
        .iter()
        .filter(|(_, actions)| actions.as_array().unwrap().contains(&json!("message_send")))
        .map(|(id, _)| id.clone())
        .collect();
    assert!(!send_grants.is_empty());
    sqlx::query("UPDATE authority_grants SET status='active' WHERE grant_id=ANY($1)")
        .bind(&send_grants)
        .execute(&pool)
        .await
        .unwrap();
    grant_admin(
        &pool,
        tenant,
        owner,
        role,
        &format!("uncertain-admin-{role}"),
    )
    .await;
    let active_handles: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM authority_grants WHERE tenant_id=$1 AND subject_kind='role'
         AND subject_id=$2 AND status='active'
         AND actions @> jsonb_build_array('message_handle'::text)",
    )
    .bind(tenant)
    .bind(role)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        active_handles, 0,
        "correction must run with no active Handle grant"
    );
    let correction = EventId::new();
    let (_,published)=response(&client,&url,&envelope(&session,json!({"kind":"publish_saved","report_event_id":event,"correction_id":correction,"reason":"Publish exact archived data while execution remains unknown"}))).await;
    assert_eq!(published["result"]["kind"], "correction_published");
    let actual: String =
        sqlx::query_scalar("SELECT body FROM role_messages WHERE message_id=$1 AND tenant_id=$2")
            .bind(published["result"]["reply_message_id"].as_str().unwrap())
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(actual, body);
    assert_eq!(
        held(&pool, tenant).await,
        amount,
        "manual publication does not release original uncertainty"
    );
    let state: String =
        sqlx::query_scalar("SELECT state FROM mailbox_command_accounting WHERE command_id=$1")
            .bind(first.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state, "outcome_unknown");
    let (_, last) = response(
        &client,
        &url,
        &report(&session, "report_uncertain", event, &saved),
    )
    .await;
    assert_eq!(last["result"], replayed);
    println!("uncertain wire witness: actual signed private report_uncertain archives exact full64KiB sixfold answer/zero counts under unknown/full-held with H/S revoked; no reply/quota/input ACK, strict unknown fields and changed event refuse; ordinary/new-lease replays preserve first receipt and unknown, actual later insert fault rolls back; known receipt cannot acknowledge uncertain mode; explicit Admin+Send/Handle-revoked correction publishes exact saved data without releasing original unknown; current public404, no Node/provider/host completion or production9/full qualification");
    drop(channel);
    prepared.abort();
    server.abort();
    assert!(prepared.await.unwrap_err().is_cancelled());
    assert!(server.await.unwrap_err().is_cancelled());
    pool.close().await;
}
