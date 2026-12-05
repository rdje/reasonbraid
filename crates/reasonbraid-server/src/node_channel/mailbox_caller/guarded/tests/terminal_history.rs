//! Signed original writer/reader with synthetic report/completion/correction
//! data through existing private producers. No host, issuer or BODY proof.
use super::offer_reader::{send, Session as ReaderSession};
use super::*;
use crate::mailbox::{
    claim::{first::Offer, replay::Outcome as Read, Error},
    ledger,
    settlement::{
        self,
        report::{self, completion, correction},
        Disposition,
    },
};
use reasonbraid_core::{
    AdministrativeReason, AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject,
    MailboxBody, MailboxFailureReason, MailboxOutcome, MailboxReport, MailboxUnknownReason,
    MailboxUsage, ProviderAttemptId, RequestId, RiskClass, TargetSelector, UtcTimestamp,
};
use sha2::{Digest, Sha256};
use std::sync::atomic::AtomicUsize;

struct Case {
    offer: Offer,
    report: MailboxReport,
    event: EventId,
    input: String,
}
impl ReaderSession {
    async fn complete(&self, case: &Case) -> report::Outcome {
        let (event, authz, report) = (case.event, case.offer.authz_ref, case.report.clone());
        self.state
            .with_mailbox_caller(&self.node, &self.token, self.epoch, move |caller| {
                Box::pin(async move {
                    let principal = GrantSubject::Role(caller.route().role_id());
                    let context = report::Context {
                        scope: settlement::Scope {
                            tenant: caller.route().tenant_id(),
                            node: caller.route().node_id().parse().unwrap(),
                        },
                        event,
                        lease_epoch: caller.lease_epoch(),
                        channel_version: 9,
                        authz_ref: authz,
                    };
                    let result = completion::complete_in_tx(
                        &mut *caller.transaction,
                        &principal,
                        &context,
                        &report,
                    )
                    .await
                    .unwrap();
                    Ok::<_, Error>(result)
                })
            })
            .await
            .unwrap()
    }
    async fn uncertain(&self, case: &Case) -> report::Outcome {
        let (event, authz, report) = (case.event, case.offer.authz_ref, case.report.clone());
        self.state
            .with_mailbox_caller(&self.node, &self.token, self.epoch, move |mut caller| {
                Box::pin(async move {
                    let context = report::Context {
                        scope: settlement::Scope {
                            tenant: caller.route().tenant_id(),
                            node: caller.route().node_id().parse().unwrap(),
                        },
                        event,
                        lease_epoch: caller.lease_epoch(),
                        channel_version: 9,
                        authz_ref: authz,
                    };
                    let result = report::accept_in_tx(
                        caller.transaction()?,
                        &context,
                        &report,
                        Disposition::CompletionUncertain,
                    )
                    .await?;
                    Ok::<_, Error>(result)
                })
            })
            .await
            .unwrap()
    }
    async fn correct(&self, case: &Case, key: EventId) -> correction::Outcome {
        let event = case.event;
        self.state
            .with_mailbox_caller(&self.node, &self.token, self.epoch, move |caller| {
                Box::pin(async move {
                    let principal = GrantSubject::Role(caller.route().role_id());
                    let reason =
                        AdministrativeReason::new("Publish exact retained synthetic answer")
                            .unwrap();
                    let request = correction::Request {
                        tenant: caller.route().tenant_id(),
                        principal: &principal,
                        delegation: None,
                        event,
                        correction: key,
                        reason: &reason,
                    };
                    let result = correction::publish_in_tx(&mut *caller.transaction, &request)
                        .await
                        .unwrap();
                    Ok::<_, Error>(result)
                })
            })
            .await
            .unwrap()
    }
}
async fn case(
    session: &ReaderSession,
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    key: &str,
    outcome: MailboxOutcome,
    calls: Arc<AtomicUsize>,
) -> Case {
    let input = send(client, base, sender, &session.node, key).await;
    let offer = session.offer(RequestId::new(), calls).await;
    let report = MailboxReport {
        command_id: offer.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome,
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: None,
            output_tokens: None,
            wall_clock_seconds: Some(0),
        }),
    };
    Case {
        offer,
        report,
        event: EventId::new(),
        input,
    }
}
async fn read_exact(session: &ReaderSession, case: &Case) {
    let result = session.read(case.offer.request_id).await.unwrap();
    assert!(
        matches!(result,Read::Offered(ref receipt) if receipt==&case.offer),
        "unchanged original receipt: {result:?}"
    );
}
async fn counts(pool: &PgPool, tenant: &str) -> Value {
    sqlx::query_scalar("SELECT jsonb_build_array((SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_local_bindings WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_scan_positions WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_report_receipts WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_answers WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_corrections WHERE tenant_id=$1),(SELECT count(*) FROM quota_events q JOIN usage_quotas quota ON quota.quota_id=q.quota_id WHERE quota.tenant_id=$1),(SELECT count(*) FROM administrative_effects WHERE tenant_id=$1))")
        .bind(tenant).fetch_one(pool).await.unwrap()
}
async fn put_policy(
    client: &reqwest::Client,
    base: &str,
    tenant: &str,
    role: &str,
    owner: &str,
    version: Option<i64>,
    until: time::OffsetDateTime,
) {
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,owner)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":version,"reason":"synthetic terminal history fixture",
            "config":{"enabled":true,"total_dimensions":{"calls":30,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":30},
                "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
                "per_root":{"calls":3,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":3},"max_reply_depth":4,"max_concurrent":8,
                "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
}

#[tokio::test]
async fn terminal_original_offer_requires_complete_history_and_fresh_h_after_child_wait() {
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
        json!({"kind":"human","name":"terminal-history-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"terminal-history-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"terminal-history-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let session = ReaderSession {
        state: state.clone(),
        node: role.into(),
        token,
        epoch,
    };
    // Explicit synthetic H/admin mandate; no legitimate issuer qualification.
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("terminal-history-{role}"),
        boundary_id: boundary,
        tenant_id: tenant.parse().unwrap(),
        issuer: owner.parse().unwrap(),
        subject: GrantSubject::Role(role.parse().unwrap()),
        actions: vec![GrantAction::MessageHandle, GrantAction::TenantAdmin],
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
    put_policy(&client, &base, tenant, role, owner, None, until).await;
    let calls = Arc::new(AtomicUsize::new(0));
    let known = case(
        &session,
        &client,
        &base,
        sender,
        "known",
        MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        calls.clone(),
    )
    .await;
    assert!(matches!(
        session.complete(&known).await,
        report::Outcome::Recorded(_)
    ));
    read_exact(&session, &known).await;
    assert!(matches!(
        session.complete(&known).await,
        report::Outcome::Existing(_)
    ));
    let answered = case(
        &session,
        &client,
        &base,
        sender,
        "answered",
        MailboxOutcome::Answer {
            body: MailboxBody::new("exact synthetic answer é🦀").unwrap(),
        },
        calls.clone(),
    )
    .await;
    assert!(matches!(
        session.complete(&answered).await,
        report::Outcome::Recorded(_)
    ));
    read_exact(&session, &answered).await;
    assert!(matches!(
        session.complete(&answered).await,
        report::Outcome::Existing(_)
    ));
    let unknown = case(
        &session,
        &client,
        &base,
        sender,
        "unknown",
        MailboxOutcome::OutcomeUnknown {
            reason: MailboxUnknownReason::DispatchUncertain,
        },
        calls.clone(),
    )
    .await;
    assert!(matches!(
        session.complete(&unknown).await,
        report::Outcome::Recorded(_)
    ));
    read_exact(&session, &unknown).await;
    let saved = case(
        &session,
        &client,
        &base,
        sender,
        "saved",
        MailboxOutcome::Answer {
            body: MailboxBody::new("exact corrected synthetic answer").unwrap(),
        },
        calls.clone(),
    )
    .await;
    assert!(matches!(
        session.uncertain(&saved).await,
        report::Outcome::Recorded(_)
    ));
    read_exact(&session, &saved).await;
    let correction_id = EventId::new();
    let result = session.correct(&saved, correction_id).await;
    assert!(
        matches!(result, correction::Outcome::Published(_)),
        "actual private correction: {result:?}"
    );
    read_exact(&session, &saved).await;
    let result = session.correct(&saved, correction_id).await;
    assert!(
        matches!(result, correction::Outcome::Existing(_)),
        "actual private correction replay: {result:?}"
    );
    let before = counts(&pool, tenant).await;
    let held = ledger::tenant_total_in_tx(&pool, tenant).await.unwrap();
    for case in [&known, &answered, &unknown, &saved] {
        read_exact(&session, case).await;
    }
    assert_eq!(counts(&pool,tenant).await,before,"reader changes no original paid/claim/binding/cursor/report/answer/correction/quota/effect");
    assert_eq!(
        ledger::tenant_total_in_tx(&pool, tenant).await.unwrap(),
        held
    );
    // A REAL terminal-child wait occurs after the earlier joined-history H gate.
    let until:time::OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT report_event_id FROM mailbox_answers WHERE tenant_id=$1 AND input_message_id=$2 FOR UPDATE")
        .bind(tenant).bind(&answered.input).execute(&mut *holder).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let worker = session.clone();
    let key = answered.offer.request_id;
    let job = tokio::spawn(async move { worker.read(key).await });
    let waiter=tokio::time::timeout(Duration::from_secs(4),async {
        loop {
            assert!(!job.is_finished(),"actual required answer row must wait");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE 'SELECT report_event_id FROM mailbox_answers%' LIMIT 1")
                .bind(holder_pid).fetch_optional(&pool).await.unwrap();
            if let Some(pid)=pid{break pid;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    expired(
        &pool,
        crate::db::decode_utc_timestamp(until, "expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    let result = job.await.unwrap().unwrap();
    let Read::Denied { record_id, .. } = result else {
        panic!("H expired after real terminal-child wait: {result:?}")
    };
    let denied_at:time::OffsetDateTime=sqlx::query_scalar("SELECT decided_at FROM authorization_records WHERE tenant_id=$1 AND record_id=$2 AND decision='denied' AND action='message_handle'")
        .bind(tenant).bind(record_id).fetch_one(&pool).await.unwrap();
    assert!(denied_at >= until);
    let live:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM enrollment_boundaries b JOIN node_leases l ON l.node_id=$2 WHERE b.boundary_id=$1 AND b.status='active' AND b.expires_at>clock_timestamp() AND l.lease_expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM node_certificates c WHERE c.node_id=l.node_id AND c.revoked_at IS NULL AND c.expires_at>clock_timestamp()))")
        .bind(&grant.boundary_id).bind(role).fetch_one(&pool).await.unwrap();
    assert!(
        live,
        "only H grant expires; parent and signed session remain live"
    );
    assert_eq!(counts(&pool, tenant).await, before);
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '20 minutes' WHERE grant_id=$1").bind(&grant.grant_id).execute(&pool).await.unwrap();
    // SQL's shape codec accepts whitespace; strict original canonical bytes do not.
    let row: Value = sqlx::query_scalar(
        "SELECT to_jsonb(r) FROM mailbox_report_receipts r WHERE tenant_id=$1 AND event_id=$2",
    )
    .bind(tenant)
    .bind(known.event.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("DELETE FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2")
        .bind(tenant)
        .bind(known.event.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let mut changed = row.clone();
    let bytes = format!(" \n{}", row["report_json"].as_str().unwrap());
    changed["report_json"] = Value::String(bytes.clone());
    changed["report_fingerprint"] = Value::String(format!(
        "\\x{}",
        Sha256::digest(bytes.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ));
    sqlx::query("INSERT INTO mailbox_report_receipts SELECT * FROM jsonb_populate_record(NULL::mailbox_report_receipts,$1)").bind(changed).execute(&pool).await.unwrap();
    let result = session.read(known.offer.request_id).await;
    assert!(
        matches!(result, Err(Error::Incomplete)),
        "noncanonical original: {result:?}"
    );
    sqlx::query("DELETE FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2")
        .bind(tenant)
        .bind(known.event.to_string())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_report_receipts SELECT * FROM jsonb_populate_record(NULL::mailbox_report_receipts,$1)").bind(row).execute(&pool).await.unwrap();
    read_exact(&session, &known).await;
    let reply:(String,String)=sqlx::query_as("SELECT reply_message_id,report_json::jsonb#>>'{outcome,body}' FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2")
        .bind(tenant).bind(answered.event.to_string()).fetch_one(&pool).await.unwrap();
    sqlx::query("UPDATE role_messages SET body='owned reply drift' WHERE message_id=$1")
        .bind(&reply.0)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        session.read(answered.offer.request_id).await,
        Err(Error::Incomplete)
    ));
    sqlx::query("UPDATE role_messages SET body=$2 WHERE message_id=$1")
        .bind(&reply.0)
        .bind(&reply.1)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_answers WHERE tenant_id=$1 AND report_event_id=$2")
        .bind(tenant)
        .bind(answered.event.to_string())
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        session.read(answered.offer.request_id).await,
        Err(Error::Incomplete)
    ));
    assert!(matches!(
        session.complete(&answered).await,
        report::Outcome::Refused(report::Refusal::Incomplete)
    ));
    sqlx::query("DELETE FROM administrative_effects WHERE tenant_id=$1 AND record_id=(SELECT authz_ref FROM mailbox_corrections WHERE tenant_id=$1 AND report_event_id=$2)")
        .bind(tenant).bind(saved.event.to_string()).execute(&pool).await.unwrap();
    assert!(matches!(
        session.read(saved.offer.request_id).await,
        Err(Error::Incomplete)
    ));
    let result = session.correct(&saved, correction_id).await;
    assert!(
        matches!(
            result,
            correction::Outcome::Refused {
                reason: correction::Refusal::Incomplete,
                ..
            }
        ),
        "missing Applied effect old replay: {result:?}"
    );
    sqlx::query("DELETE FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2")
        .bind(tenant)
        .bind(known.event.to_string())
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        session.read(known.offer.request_id).await,
        Err(Error::Incomplete)
    ));
    let held = ledger::tenant_total_in_tx(&pool, tenant).await.unwrap();
    assert!(
        held.calls >= 4,
        "missing known/answer children and unknowns retain original holds"
    );
    // A short ORIGINAL command window can expire without changing once history.
    let short_until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '3 seconds'")
            .fetch_one(&pool)
            .await
            .unwrap();
    put_policy(&client, &base, tenant, role, owner, Some(1), short_until).await;
    let short = case(
        &session,
        &client,
        &base,
        sender,
        "expired-original",
        MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        calls.clone(),
    )
    .await;
    assert!(matches!(
        session.complete(&short).await,
        report::Outcome::Recorded(_)
    ));
    let expires: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT expires_at FROM mailbox_commands WHERE tenant_id=$1 AND command_id=$2",
    )
    .bind(tenant)
    .bind(short.offer.command_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    expired(
        &pool,
        crate::db::decode_utc_timestamp(expires, "expires_at").unwrap(),
    )
    .await;
    let before = counts(&pool, tenant).await;
    read_exact(&session, &short).await;
    assert!(matches!(
        session.complete(&short).await,
        report::Outcome::Existing(_)
    ));
    assert_eq!(counts(&pool, tenant).await, before);
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("terminal original history witness: actual signed first writer, synthetic private original report/completion/correction producers and exact old replays; known/unknown/answered/corrected original once receipts unchanged; no new effects/paid owner/hold credit, required report/answer/reply/Applied effect/canonical checks, original window expiry still DATA; actual answer-row wait holder={holder_pid} waiter={waiter} crosses H expiry, final current H denies; no host/BODY/issuer/channel9 qualification");
}
