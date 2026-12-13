//! Signed original reports with synthetic Answer/usage DATA. No original host,
//! provider or mounted channel9 qualification follows from these assertions.
use super::factory_replay::unchanged;
use super::handling_report::accept;
use super::offer_reader::Session;
use super::transport_receipt::{held, offer, policy};
use super::*;
use crate::mailbox::settlement::report::{guarded, Outcome, Receipt};
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxBody, MailboxCommandId,
    MailboxOutcome, MailboxReport, MailboxUsage, ProviderAttemptId, RiskClass, TargetSelector,
    UtcTimestamp, MAX_MAILBOX_BODY_BYTES,
};

fn answer(command: MailboxCommandId, body: &str) -> MailboxReport {
    MailboxReport {
        command_id: command,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new(body).unwrap(),
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }),
    }
}
fn recorded(value: Outcome) -> Receipt {
    let Outcome::Recorded(receipt) = value else {
        panic!("first acceptance required: {value:?}");
    };
    receipt
}
async fn input(pool: &PgPool, command: MailboxCommandId) -> String {
    sqlx::query_scalar("SELECT input_message_id FROM mailbox_commands WHERE command_id=$1")
        .bind(command.to_string())
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn quota(pool: &PgPool, tenant: &str, role: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=$1 AND q.scope_kind='sender' AND q.scope_id=$2")
        .bind(tenant).bind(role).fetch_one(pool).await.unwrap()
}
async fn summary(
    pool: &PgPool,
    command: MailboxCommandId,
) -> (String, Option<String>, bool, i64, i64, i64) {
    sqlx::query_as("SELECT a.state,a.no_reply_reason,m.acknowledged_at IS NOT NULL,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.command_id=c.command_id),(SELECT count(*) FROM mailbox_answers ans WHERE ans.tenant_id=c.tenant_id AND ans.input_message_id=c.input_message_id),(SELECT count(*) FROM role_messages reply WHERE reply.tenant_id=c.tenant_id AND reply.reply_to=c.input_message_id) FROM mailbox_commands c JOIN mailbox_command_accounting a USING(tenant_id,command_id) JOIN role_messages m ON(m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) WHERE c.command_id=$1")
        .bind(command.to_string()).fetch_one(pool).await.unwrap()
}
pub(super) async fn wait_quota<T>(
    pool: &PgPool,
    holder: i32,
    job: &tokio::task::JoinHandle<T>,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            assert!(!job.is_finished(), "ordinary completion must actually wait on quota");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%usage_quotas%' LIMIT 1")
                .bind(holder).fetch_optional(pool).await.unwrap();
            if let Some(pid)=pid { return pid; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}

#[tokio::test]
async fn signed_ordinary_answer_commits_whole_tuple_and_rolls_back_after_quota_wait() {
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
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    let first = offer(&session, &client, &base, sender, "answer-full-body").await;
    let prefix = "whole answer 🦀\r\n";
    let body = format!(
        "{prefix}{}",
        "a".repeat(MAX_MAILBOX_BODY_BYTES - prefix.len())
    );
    let report = answer(first.command_id, &body);
    let event = EventId::new();
    let quota_before = quota(&pool, tenant, role).await;
    let fixed = recorded(accept(&session, event, &report).await.unwrap());
    assert_eq!(fixed.completion_status, "answered");
    assert_eq!(fixed.accepted_lease_epoch, epoch);
    assert_eq!(
        summary(&pool, first.command_id).await,
        ("answered".into(), None, true, 1, 1, 1)
    );
    let actual:(String,String,String,String,bool,Value,String,time::OffsetDateTime,bool)=sqlx::query_as(
        "SELECT reply.body,reply.sender_id,reply.recipient_role,reply.reply_to,
          m.acknowledged_at=reply.created_at AND r.authz_ref=ans.authz_ref AND audit.action='message_send' AND audit.decided_at=reply.created_at,
          a.charged_dimensions,r.report_json,r.accepted_at,
          a.closed_at=r.accepted_at AND ans.published_at=r.accepted_at
         FROM mailbox_commands c JOIN mailbox_command_accounting a USING(tenant_id,command_id)
         JOIN mailbox_report_receipts r USING(tenant_id,command_id)
         JOIN mailbox_answers ans ON (ans.tenant_id,ans.report_event_id)=(r.tenant_id,r.event_id)
         JOIN role_messages m ON(m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role)
         JOIN role_messages reply ON(reply.tenant_id,reply.message_id)=(r.tenant_id,r.reply_message_id)
         JOIN authorization_records audit ON(audit.tenant_id,audit.record_id)=(r.tenant_id,r.authz_ref)
         WHERE c.command_id=$1")
        .bind(first.command_id.to_string()).fetch_one(&pool).await.unwrap();
    assert_eq!(
        (
            actual.0.as_str(),
            actual.1.as_str(),
            actual.2.as_str(),
            actual.3
        ),
        (
            body.as_str(),
            role,
            sender,
            input(&pool, first.command_id).await
        )
    );
    assert!(actual.4);
    assert_eq!(
        actual.5,
        json!({"calls":0,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":0})
    );
    assert_eq!(actual.6, serde_json::to_string(&report).unwrap());
    assert_eq!(
        actual.7.unix_timestamp_nanos(),
        fixed.accepted_at.unix_nanoseconds()
    );
    assert!(actual.8);
    assert_eq!(quota(&pool, tenant, role).await, quota_before + 1);
    assert_eq!(held(&pool, tenant).await["calls"], 0);
    let before = unchanged(&pool, tenant).await;
    assert!(
        matches!(accept(&session, event, &report).await.unwrap(), Outcome::Existing(ref r) if r==&fixed)
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    assert!(issued.lease_epoch > epoch);
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert!(
        matches!(accept(&session, event, &report).await.unwrap(), Outcome::Existing(ref r) if r==&fixed)
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let original: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM mailbox_answers r WHERE report_event_id=$1")
            .bind(event.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("DELETE FROM mailbox_answers WHERE report_event_id=$1")
        .bind(event.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let broken = unchanged(&pool, tenant).await;
    assert!(matches!(
        accept(&session, event, &report).await,
        Err(guarded::Error::Incomplete)
    ));
    assert_eq!(unchanged(&pool, tenant).await, broken);
    sqlx::query(
        "INSERT INTO mailbox_answers SELECT * FROM jsonb_populate_record(NULL::mailbox_answers,$1)",
    )
    .bind(original)
    .execute(&pool)
    .await
    .unwrap();

    let manual = offer(&session, &client, &base, sender, "answer-manual-ack").await;
    let manual_input = input(&pool, manual.command_id).await;
    let ack = client
        .post(format!("{base}/v1/messages/{manual_input}/ack"))
        .header(crate::PRINCIPAL_HEADER, role)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(ack.status(), 200);
    let first_ack: time::OffsetDateTime =
        sqlx::query_scalar("SELECT acknowledged_at FROM role_messages WHERE message_id=$1")
            .bind(&manual_input)
            .fetch_one(&pool)
            .await
            .unwrap();
    let receipt = recorded(
        accept(
            &session,
            EventId::new(),
            &answer(manual.command_id, "manual ACK won"),
        )
        .await
        .unwrap(),
    );
    assert_eq!(receipt.completion_status, "closed_no_reply");
    assert_eq!(
        summary(&pool, manual.command_id).await,
        (
            "closed_no_reply".into(),
            Some("input_acknowledged".into()),
            true,
            1,
            0,
            0
        )
    );
    let after_ack: time::OffsetDateTime =
        sqlx::query_scalar("SELECT acknowledged_at FROM role_messages WHERE message_id=$1")
            .bind(&manual_input)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after_ack, first_ack);
    assert_eq!(quota(&pool, tenant, role).await, quota_before + 1);

    let drift = offer(&session, &client, &base, sender, "answer-source-drift").await;
    let drift_input = input(&pool, drift.command_id).await;
    let source: String = sqlx::query_scalar("SELECT body FROM role_messages WHERE message_id=$1")
        .bind(&drift_input)
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE role_messages SET body=body || ' changed' WHERE message_id=$1")
        .bind(&drift_input)
        .execute(&pool)
        .await
        .unwrap();
    let before = unchanged(&pool, tenant).await;
    assert!(matches!(
        accept(
            &session,
            EventId::new(),
            &answer(drift.command_id, "source differs")
        )
        .await,
        Err(guarded::Error::Incomplete)
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("UPDATE role_messages SET body=$2 WHERE message_id=$1")
        .bind(&drift_input)
        .bind(source)
        .execute(&pool)
        .await
        .unwrap();

    let waiting = offer(&session, &client, &base, sender, "answer-quota-wait").await;
    let waiting_report = answer(waiting.command_id, "provisional whole answer");
    let waiting_event = EventId::new();
    let before = unchanged(&pool, tenant).await;
    sqlx::query("CREATE FUNCTION answer_receipt_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned answered receipt fault'; END $$").execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER answer_receipt_fault BEFORE INSERT ON mailbox_report_receipts FOR EACH ROW EXECUTE FUNCTION answer_receipt_fault()").execute(&pool).await.unwrap();
    assert!(matches!(
        accept(&session, waiting_event, &waiting_report).await,
        Err(guarded::Error::Caller(MailboxCallerError::Guard(
            GuardError::Storage(_)
        )))
    ));
    assert_eq!(
        unchanged(&pool, tenant).await,
        before,
        "reply/quota/ACK/closure all rollback on receipt fault"
    );
    sqlx::query("DROP TRIGGER answer_receipt_fault ON mailbox_report_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION answer_receipt_fault()")
        .execute(&pool)
        .await
        .unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    crate::authority::transaction::acquire_in_tx(
        &mut holder,
        tenant.parse().unwrap(),
        GuardMode::Shared,
    )
    .await
    .unwrap();
    sqlx::query("SELECT quota_id FROM usage_quotas WHERE tenant_id=$1 AND scope_kind='sender' AND scope_id=$2 FOR UPDATE").bind(tenant).bind(role).fetch_one(&mut *holder).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let at:time::OffsetDateTime=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at").bind(role).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let report_copy = waiting_report.clone();
    let job = tokio::spawn(async move { accept(&worker, waiting_event, &report_copy).await });
    let waiter = wait_quota(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "lease_expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    assert!(matches!(
        job.await.unwrap(),
        Err(guarded::Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert_eq!(
        unchanged(&pool, tenant).await,
        before,
        "final caller failure rolls back complete provisional tuple"
    );
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert_eq!(
        recorded(
            accept(&session, waiting_event, &waiting_report)
                .await
                .unwrap()
        )
        .completion_status,
        "answered"
    );
    assert_eq!(
        summary(&pool, waiting.command_id).await,
        ("answered".into(), None, true, 1, 1, 1)
    );

    let denied = offer(&session, &client, &base, sender, "answer-current-h").await;
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    let q = quota(&pool, tenant, role).await;
    assert_eq!(
        recorded(
            accept(
                &session,
                EventId::new(),
                &answer(denied.command_id, "no current H")
            )
            .await
            .unwrap()
        )
        .completion_status,
        "closed_no_reply"
    );
    assert_eq!(
        summary(&pool, denied.command_id).await,
        (
            "closed_no_reply".into(),
            Some("authority_revoked".into()),
            false,
            1,
            0,
            0
        )
    );
    assert_eq!(quota(&pool, tenant, role).await, q);
    assert!(
        matches!(accept(&session,event,&report).await.unwrap(),Outcome::Existing(ref r) if r==&fixed)
    );
    let mut renewed = grant.clone();
    renewed.grant_id = format!("report-answer-renewed-{role}");
    renewed.valid_from = UtcTimestamp::now();
    renewed.expires_at = UtcTimestamp::now().checked_add_millis(1_200_000).unwrap();
    crate::authority::create_grant(&pool, &renewed)
        .await
        .unwrap();
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '3 seconds'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, Some(1), until).await;
    let late = offer(&session, &client, &base, sender, "answer-late-root").await;
    expired(&pool, until).await;
    let q = quota(&pool, tenant, role).await;
    assert_eq!(
        recorded(
            accept(
                &session,
                EventId::new(),
                &answer(late.command_id, "root expired")
            )
            .await
            .unwrap()
        )
        .completion_status,
        "closed_no_reply"
    );
    assert_eq!(
        summary(&pool, late.command_id).await,
        (
            "closed_no_reply".into(),
            Some("policy_changed".into()),
            false,
            1,
            0,
            0
        )
    );
    assert_eq!(quota(&pool, tenant, role).await, q);
    println!("guarded ordinary Answer witness: exact full64KiB UTF-8 body, derived participants/reply, one quota/ACK/accounting/receipt/answer tuple; exact newer-lease replay and missing-answer refusal; manual ACK preserved, source drift refused, revoked H and expired root named no-reply; receipt storage fault and actual no-update quota wait {holder_pid}->{waiter} crossing lease expiry roll back the whole provisional tuple; synthetic report assertions, no host/provider/channel9 proof");
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
