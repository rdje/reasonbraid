//! Actual signed caller/original exposure with synthetic non-answer reports.
//! No original host completion, provider usage or live channel9 is qualified.
use super::factory_replay::unchanged;
use super::offer_reader::{imported, Session};
use super::transport_receipt::{block_accounting, held, offer, policy, wait_accounting};
use super::*;
use crate::mailbox::{
    receipt,
    settlement::{
        self,
        report::{guarded, Outcome, Refusal},
    },
};
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxBody,
    MailboxFailureReason, MailboxOutcome, MailboxReport, MailboxUnknownReason, MailboxUsage,
    ProviderAttemptId, RiskClass, TargetSelector,
};

async fn accept(
    session: &Session,
    event: EventId,
    report: &MailboxReport,
) -> Result<Outcome, guarded::Error> {
    guarded::accept(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        guarded::Request {
            event,
            report: report.clone(),
        },
    )
    .await
}
fn usage(calls: u64) -> Option<MailboxUsage> {
    Some(MailboxUsage {
        calls: Some(calls),
        input_tokens: Some(0),
        output_tokens: Some(0),
        wall_clock_seconds: Some(0),
    })
}
async fn state(
    pool: &PgPool,
    command: reasonbraid_core::MailboxCommandId,
) -> (String, bool, i64, i64, i64) {
    sqlx::query_as("SELECT a.state,m.acknowledged_at IS NOT NULL,(SELECT count(*) FROM mailbox_report_receipts r WHERE r.command_id=c.command_id),(SELECT count(*) FROM mailbox_answers ans WHERE ans.tenant_id=c.tenant_id AND ans.input_message_id=c.input_message_id),(SELECT count(*) FROM role_messages reply WHERE reply.tenant_id=c.tenant_id AND reply.reply_to=c.input_message_id) FROM mailbox_commands c JOIN mailbox_command_accounting a USING(tenant_id,command_id) JOIN role_messages m ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) WHERE c.command_id=$1")
        .bind(command.to_string()).fetch_one(pool).await.unwrap()
}

#[tokio::test]
async fn current_caller_keeps_original_report_and_unknown_holds_across_waits() {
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
        valid_from: Utc::now(),
        expires_at: Utc::now() + chrono::Duration::minutes(20),
        status: GrantStatus::Active,
    };
    crate::authority::create_grant(&pool, &grant).await.unwrap();
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    let until: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
        .fetch_one(&pool)
        .await
        .unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    let known = offer(&session, &client, &base, sender, "report-known").await;
    let unknown = offer(&session, &client, &base, sender, "report-unknown").await;
    // This also exercises receipt's shared command reader after its extraction.
    assert!(matches!(
        receipt::guarded::record(
            &session.state,
            role,
            &session.token,
            epoch,
            known.command_id
        )
        .await
        .unwrap(),
        receipt::Outcome::Recorded(_)
    ));
    let known_report = MailboxReport {
        command_id: known.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: usage(0),
    };
    let known_event = EventId::new();
    let fixed = match accept(&session, known_event, &known_report).await.unwrap() {
        Outcome::Recorded(value) => value,
        other => panic!("original known report required: {other:?}"),
    };
    assert_eq!(fixed.accepted_lease_epoch, epoch);
    assert_eq!(fixed.channel_version, 9);
    assert_eq!(
        state(&pool, known.command_id).await,
        ("closed_no_reply".into(), false, 1, 0, 0)
    );
    assert_eq!(
        held(&pool, tenant).await["calls"],
        1,
        "only the offered unknown candidate remains fully held"
    );
    let before = unchanged(&pool, tenant).await;
    assert!(
        matches!(accept(&session, known_event, &known_report).await.unwrap(), Outcome::Existing(ref value) if value==&fixed)
    );
    let imported_report = known_report.clone();
    imported(
        &pool,
        tenant,
        role,
        known.request_id,
        epoch,
        move |destination, _| {
            Box::pin(async move {
                assert!(matches!(
                    accept(&destination, known_event, &imported_report).await,
                    Err(guarded::Error::Incomplete)
                ));
            })
        },
    )
    .await;
    assert_eq!(unchanged(&pool, tenant).await, before);
    let obsolete = session.clone();
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    assert!(issued.lease_epoch > epoch);
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    assert!(matches!(
        accept(&obsolete, known_event, &known_report).await,
        Err(guarded::Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert!(
        matches!(accept(&session, known_event, &known_report).await.unwrap(), Outcome::Existing(ref value) if value==&fixed)
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    for table in ["mailbox_local_bindings", "mailbox_report_receipts"] {
        let row: Value = sqlx::query_scalar(&format!(
            "SELECT to_jsonb(r) FROM {table} r WHERE command_id=$1"
        ))
        .bind(known.command_id.to_string())
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(&format!("DELETE FROM {table} WHERE command_id=$1"))
            .bind(known.command_id.to_string())
            .execute(&pool)
            .await
            .unwrap();
        let before = unchanged(&pool, tenant).await;
        assert!(matches!(
            accept(&session, known_event, &known_report).await,
            Err(guarded::Error::Incomplete)
        ));
        assert_eq!(unchanged(&pool, tenant).await, before);
        sqlx::query(&format!(
            "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table},$1)"
        ))
        .bind(row)
        .execute(&pool)
        .await
        .unwrap();
    }
    for changed in [
        MailboxReport {
            usage: usage(1),
            ..known_report.clone()
        },
        MailboxReport {
            attempt_id: ProviderAttemptId::new(),
            ..known_report.clone()
        },
    ] {
        assert_eq!(
            accept(&session, known_event, &changed).await.unwrap(),
            Outcome::Refused(Refusal::Conflict)
        );
    }
    assert_eq!(
        accept(&session, EventId::new(), &known_report)
            .await
            .unwrap(),
        Outcome::Refused(Refusal::Conflict)
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let (foreign_channel, token, epoch_other, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let foreign = Session {
        state: channel_state.clone(),
        node: sender.into(),
        token,
        epoch: epoch_other,
    };
    assert_eq!(
        accept(&foreign, known_event, &known_report).await.unwrap(),
        Outcome::Refused(Refusal::Accounting(settlement::Refusal::NotFound))
    );

    let unknown_report = MailboxReport {
        command_id: unknown.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::OutcomeUnknown {
            reason: MailboxUnknownReason::DispatchUncertain,
        },
        usage: usage(0),
    };
    let unknown_event = EventId::new();
    let fixed_unknown = match accept(&session, unknown_event, &unknown_report)
        .await
        .unwrap()
    {
        Outcome::Recorded(value) => value,
        other => panic!("actual old-command report under newer session: {other:?}"),
    };
    assert_eq!(fixed_unknown.accepted_lease_epoch, session.epoch);
    assert_eq!(
        state(&pool, unknown.command_id).await,
        ("outcome_unknown".into(), false, 1, 0, 0)
    );
    assert_eq!(
        held(&pool, tenant).await["calls"],
        1,
        "asserted zero never credits unknown"
    );
    let original_epoch: i64 =
        sqlx::query_scalar("SELECT lease_epoch FROM mailbox_local_bindings WHERE command_id=$1")
            .bind(unknown.command_id.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(original_epoch, epoch);
    let before = unchanged(&pool, tenant).await;
    assert!(
        matches!(accept(&session, unknown_event, &unknown_report).await.unwrap(), Outcome::Existing(ref value) if value==&fixed_unknown)
    );
    assert_eq!(
        accept(
            &session,
            unknown_event,
            &MailboxReport {
                outcome: known_report.outcome.clone(),
                ..unknown_report.clone()
            }
        )
        .await
        .unwrap(),
        Outcome::Refused(Refusal::Conflict)
    );
    assert_eq!(unchanged(&pool, tenant).await, before);

    let third = offer(&session, &client, &base, sender, "report-rollback").await;
    let report = MailboxReport {
        command_id: third.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: known_report.outcome.clone(),
        usage: usage(0),
    };
    let event = EventId::new();
    let before = unchanged(&pool, tenant).await;
    assert!(
        matches!(
            accept(&session, known_event, &report).await,
            Err(guarded::Error::RollbackRequired)
        ),
        "unique event collision must roll back provisional closure"
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    let answer = MailboxReport {
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new("not yet composed").unwrap(),
        },
        ..report.clone()
    };
    assert!(matches!(
        accept(&session, event, &answer).await,
        Err(guarded::Error::PublicationPending)
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("CREATE FUNCTION report_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'owned report receipt fault'; END $$").execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER report_fault BEFORE INSERT ON mailbox_report_receipts FOR EACH ROW EXECUTE FUNCTION report_fault()").execute(&pool).await.unwrap();
    assert!(matches!(
        accept(&session, event, &report).await,
        Err(guarded::Error::Caller(MailboxCallerError::Guard(
            GuardError::Storage(_)
        )))
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("DROP TRIGGER report_fault ON mailbox_report_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION report_fault()")
        .execute(&pool)
        .await
        .unwrap();
    let (holder, holder_pid) = block_accounting(&pool, tenant, third.command_id).await;
    let at:DateTime<Utc>=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at").bind(role).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let report_copy = report.clone();
    let job = tokio::spawn(async move { accept(&worker, event, &report_copy).await });
    let waiter = wait_accounting(&pool, holder_pid, &job).await;
    expired(&pool, at).await;
    holder.commit().await.unwrap();
    assert!(matches!(
        job.await.unwrap(),
        Err(guarded::Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1").bind(role).execute(&pool).await.unwrap();
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE grant_id=$1")
        .bind(&grant.grant_id)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        accept(&session, event, &report).await.unwrap(),
        Outcome::Recorded(_)
    ));
    assert_eq!(
        state(&pool, third.command_id).await,
        ("closed_no_reply".into(), false, 1, 0, 0)
    );
    assert_eq!(
        held(&pool, tenant).await["calls"],
        1,
        "unknown full hold survives independent known bookkeeping"
    );
    println!("guarded non-answer report witness: signed original known zero/unknown zero full hold, current replacement carries original command without rebinding and exact immutable event replay; obsolete/foreign/imported/missing originals and changed event/usage/attempt refuse; actual no-update accounting wait {holder_pid}->{waiter} crosses lease expiry, collision and storage faults roll back all provisional closure; no input ACK/reply/answer/new execution; Answer explicitly pending composition");
    drop((channel, foreign_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
