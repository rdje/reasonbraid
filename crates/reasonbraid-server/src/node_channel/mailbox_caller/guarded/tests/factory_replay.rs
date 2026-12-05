//! Actual signed factories. H and terminal report data are explicit fixtures,
//! not legitimate issuer, host completion, BODY or provider qualification.
use super::offer_reader::{imported, send, Session};
use super::*;
use crate::mailbox::{
    claim::{self, first, select, Empty, Error, Request},
    ledger,
    pending::OriginalExposure,
    settlement::{self, report},
};
use futures_util::future::BoxFuture;
use reasonbraid_core::{
    AuthorityGrant, EventId, GrantAction, GrantStatus, GrantSubject, MailboxFailureReason,
    MailboxOutcome, MailboxReport, MailboxUsage, ProviderAttemptId, RequestId, RiskClass,
    TargetSelector, UtcTimestamp,
};
use std::sync::atomic::AtomicUsize;

#[derive(Clone, Copy, Debug)]
enum Factory {
    First,
    Select,
}
const FACTORIES: [Factory; 2] = [Factory::First, Factory::Select];
#[derive(Debug, PartialEq, Eq)]
enum ResultData {
    Original(first::Offer),
    Replay(first::Offer),
    Empty(Empty, bool),
    Denied(String),
    NotAdmitted,
}
fn original_body(
    calls: Arc<AtomicUsize>,
    key: RequestId,
) -> impl for<'scope, 'connection> FnOnce(
    OriginalExposure<'scope, 'connection>,
) -> BoxFuture<'scope, Result<RequestId, Error>>
       + Send {
    // Moving the box proves FnOnce; only the actual original can enter it.
    let marker = Box::new(key);
    move |_| {
        let marker = *marker;
        Box::pin(async move {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(marker)
        })
    }
}
impl Factory {
    async fn run(
        self,
        session: &Session,
        key: RequestId,
        calls: Arc<AtomicUsize>,
    ) -> Result<ResultData, Error> {
        let body = original_body(calls, key);
        let request = Request { request_id: key };
        Ok(match self {
            Self::First => match first::admit(
                &session.state,
                &session.node,
                &session.token,
                session.epoch,
                request,
                body,
            )
            .await?
            {
                first::Outcome::Original { receipt, value } => {
                    assert_eq!(value, key);
                    ResultData::Original(receipt)
                }
                first::Outcome::OfferedReplay(receipt) => ResultData::Replay(receipt),
                first::Outcome::EmptyReplay(receipt) => ResultData::Empty(receipt, true),
                first::Outcome::Denied { record_id, .. } => ResultData::Denied(record_id),
                first::Outcome::NotAdmitted(_) => ResultData::NotAdmitted,
            },
            Self::Select => match select::admit(
                &session.state,
                &session.node,
                &session.token,
                session.epoch,
                request,
                body,
            )
            .await?
            {
                select::Outcome::Original { receipt, value } => {
                    assert_eq!(value, key);
                    ResultData::Original(receipt)
                }
                select::Outcome::OfferedReplay(receipt) => ResultData::Replay(receipt),
                select::Outcome::Empty { receipt, replayed } => {
                    ResultData::Empty(receipt, replayed)
                }
                select::Outcome::Denied { record_id, .. } => ResultData::Denied(record_id),
                select::Outcome::NotAdmitted { .. } => ResultData::NotAdmitted,
            },
        })
    }
}
pub(super) async fn unchanged(pool: &PgPool, tenant: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    for table in [
        "mailbox_roots",
        "mailbox_message_lineage",
        "mailbox_commands",
        "mailbox_command_accounting",
        "mailbox_local_bindings",
        "mailbox_claim_receipts",
        "mailbox_scan_positions",
        "mailbox_handlings",
        "mailbox_report_receipts",
        "mailbox_answers",
        "mailbox_corrections",
        "role_messages",
    ] {
        rows.push(sqlx::query_scalar(&format!(
            "SELECT COALESCE(jsonb_agg(to_jsonb(r) ORDER BY to_jsonb(r)::text),'[]'::jsonb) FROM {table} r WHERE tenant_id=$1"
        )).bind(tenant).fetch_one(pool).await.unwrap());
    }
    rows.push(sqlx::query_scalar("SELECT jsonb_build_array((SELECT count(*) FROM quota_events e JOIN usage_quotas q USING(quota_id) WHERE q.tenant_id=$1),(SELECT count(*) FROM administrative_effects WHERE tenant_id=$1))")
        .bind(tenant).fetch_one(pool).await.unwrap());
    rows
}
async fn replay(session: &Session, offer: &first::Offer, calls: Arc<AtomicUsize>) {
    for factory in FACTORIES {
        let result = factory
            .run(session, offer.request_id, calls.clone())
            .await
            .unwrap();
        assert!(
            matches!(result, ResultData::Replay(ref receipt) if receipt==offer),
            "{factory:?} returns exact original DATA: {result:?}"
        );
    }
}

#[tokio::test]
async fn factories_reconcile_original_data_before_any_new_selection_or_callback() {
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
        json!({"kind":"human","name":"factory-replay-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"factory-replay-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"factory-replay-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let session = Session {
        state: state.clone(),
        node: role.into(),
        token,
        epoch,
    };
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("factory-replay-{role}"),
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
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,owner)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":null,"reason":"factory replay fixture",
            "config":{"enabled":true,"total_dimensions":{"calls":20,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":20},
                "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
                "per_root":{"calls":3,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":3},"max_reply_depth":4,"max_concurrent":8,
                "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let calls = Arc::new(AtomicUsize::new(0));
    let empty_key = RequestId::new();
    let empty = match claim::empty(
        &state,
        role,
        &session.token,
        epoch,
        Request {
            request_id: empty_key,
        },
    )
    .await
    .unwrap()
    {
        claim::Outcome::Empty {
            receipt,
            replayed: false,
        } => receipt,
        other => panic!("actual empty: {other:?}"),
    };
    send(&client, &base, sender, role, "factory-first").await;
    let first = match Factory::First
        .run(&session, RequestId::new(), calls.clone())
        .await
        .unwrap()
    {
        ResultData::Original(receipt) => receipt,
        other => panic!("actual first: {other:?}"),
    };
    send(&client, &base, sender, role, "factory-select").await;
    let second = match Factory::Select
        .run(&session, RequestId::new(), calls.clone())
        .await
        .unwrap()
    {
        ResultData::Original(receipt) => receipt,
        other => panic!("actual selector: {other:?}"),
    };
    send(&client, &base, sender, role, "must-stay-unhandled").await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let cursor:Option<String>=sqlx::query_scalar("SELECT cursor_message_id FROM mailbox_scan_positions WHERE tenant_id=$1 AND recipient_role=$2")
        .bind(tenant).bind(role).fetch_one(&pool).await.unwrap();
    assert!(
        cursor.is_some(),
        "actual selector established a nonempty cursor"
    );
    let before = unchanged(&pool, tenant).await;
    let held = ledger::tenant_total_in_tx(&pool, tenant).await.unwrap();
    for offer in [&first, &second] {
        replay(&session, offer, calls.clone()).await;
    }
    for factory in FACTORIES {
        assert!(
            matches!(factory.run(&session,empty_key,calls.clone()).await.unwrap(),ResultData::Empty(ref receipt,true) if receipt==&empty)
        );
        assert!(matches!(
            claim::empty(
                &state,
                role,
                &session.token,
                epoch,
                Request {
                    request_id: first.request_id
                }
            )
            .await,
            Err(Error::Offered)
        ));
    }
    assert_eq!(
        unchanged(&pool, tenant).await,
        before,
        "exact originals precede fresh mail and cursor"
    );
    assert_eq!(
        ledger::tenant_total_in_tx(&pool, tenant).await.unwrap(),
        held
    );
    // Existing private producer with explicit synthetic completion data.
    let report = MailboxReport {
        command_id: first.command_id,
        attempt_id: ProviderAttemptId::new(),
        outcome: MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        },
        usage: Some(MailboxUsage {
            calls: Some(0),
            input_tokens: None,
            output_tokens: None,
            wall_clock_seconds: Some(0),
        }),
    };
    let authz = first.authz_ref;
    let event = EventId::new();
    let result = session
        .state
        .with_mailbox_caller(&session.node, &session.token, epoch, move |caller| {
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
                let outcome = report::completion::complete_in_tx(
                    &mut *caller.transaction,
                    &principal,
                    &context,
                    &report,
                )
                .await
                .unwrap();
                Ok::<_, Error>(outcome)
            })
        })
        .await
        .unwrap();
    assert!(matches!(result, report::Outcome::Recorded(_)));
    let before = unchanged(&pool, tenant).await;
    let held = ledger::tenant_total_in_tx(&pool, tenant).await.unwrap();
    replay(&session, &first, calls.clone()).await;
    // Actual carried history and fresh signed coincident destination, no binding.
    let imported_calls = calls.clone();
    imported(
        &pool,
        tenant,
        role,
        first.request_id,
        epoch,
        move |destination, key| {
            Box::pin(async move {
                for factory in FACTORIES {
                    assert!(matches!(
                        factory.run(&destination, key, imported_calls.clone()).await,
                        Err(Error::Incomplete)
                    ));
                }
            })
        },
    )
    .await;
    // Both actual factory paths queue on terminal accounting AFTER earlier H.
    for factory in FACTORIES {
        let until:time::OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
            .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
        let mut holder = crate::db::begin(&pool).await.unwrap();
        sqlx::query("SELECT command_id FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2 FOR UPDATE")
            .bind(tenant).bind(first.command_id.to_string()).execute(&mut *holder).await.unwrap();
        let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *holder)
            .await
            .unwrap();
        let worker = session.clone();
        let key = first.request_id;
        let worker_calls = calls.clone();
        let job = tokio::spawn(async move { factory.run(&worker, key, worker_calls).await });
        let waiter=tokio::time::timeout(Duration::from_secs(4),async {
            loop {
                assert!(!job.is_finished(),"{factory:?} must wait on actual terminal accounting");
                let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE 'SELECT command_id FROM mailbox_command_accounting%' LIMIT 1")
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
        let ResultData::Denied(record) = result else {
            panic!("{factory:?} H expired after accounting wait: {result:?}")
        };
        let at:time::OffsetDateTime=sqlx::query_scalar("SELECT decided_at FROM authorization_records WHERE tenant_id=$1 AND record_id=$2 AND action='message_handle' AND decision='denied'")
            .bind(tenant).bind(record).fetch_one(&pool).await.unwrap();
        assert!(at >= until);
        let live:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM enrollment_boundaries b JOIN node_leases l ON l.node_id=$2 WHERE b.boundary_id=$1 AND b.status='active' AND b.expires_at>clock_timestamp() AND l.lease_expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM node_certificates c WHERE c.node_id=l.node_id AND c.revoked_at IS NULL AND c.expires_at>clock_timestamp()))")
            .bind(&grant.boundary_id).bind(role).fetch_one(&pool).await.unwrap();
        assert!(live, "only H expires; parent/session stay live");
        assert_eq!(unchanged(&pool, tenant).await, before);
        sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '20 minutes' WHERE grant_id=$1").bind(&grant.grant_id).execute(&pool).await.unwrap();
        println!("factory replay {factory:?}: actual accounting/H-expiry holder={holder_pid} waiter={waiter}");
    }
    assert_eq!(
        ledger::tenant_total_in_tx(&pool, tenant).await.unwrap(),
        held
    );
    sqlx::query("DELETE FROM mailbox_local_bindings WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant)
        .bind(second.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_report_receipts WHERE tenant_id=$1 AND event_id=$2")
        .bind(tenant)
        .bind(event.to_string())
        .execute(&pool)
        .await
        .unwrap();
    let broken = unchanged(&pool, tenant).await;
    for factory in FACTORIES {
        for key in [first.request_id, second.request_id] {
            assert!(matches!(
                factory.run(&session, key, calls.clone()).await,
                Err(Error::Incomplete)
            ));
        }
    }
    assert_eq!(
        unchanged(&pool, tenant).await,
        broken,
        "missing children never fall through to new mail/repair"
    );
    let (other_channel, other_token, other_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let other = Session {
        state: state.clone(),
        node: sender.into(),
        token: other_token,
        epoch: other_epoch,
    };
    for factory in FACTORIES {
        assert!(matches!(
            factory.run(&other, first.request_id, calls.clone()).await,
            Err(Error::Conflict)
        ));
    }
    let replacement = channel.handshake(&handshake(role)).await.unwrap();
    assert_ne!(replacement.lease_epoch, epoch);
    let replacement = Session {
        state,
        node: role.into(),
        token: replacement.fencing_token,
        epoch: replacement.lease_epoch,
    };
    for factory in FACTORIES {
        assert!(matches!(
            factory
                .run(&replacement, first.request_id, calls.clone())
                .await,
            Err(Error::Conflict)
        ));
        assert!(matches!(
            factory.run(&session, first.request_id, calls.clone()).await,
            Err(Error::Caller(_))
        ));
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "only actual original first/selector callbacks"
    );
    assert_eq!(unchanged(&pool, tenant).await, broken);
    drop((channel, other_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("factory original replay: exact active/terminal/Empty DATA through both factories before fresh selection; no callback/paid/cursor/hold effects, complete carried import cannot repair local binding, actual accounting waits cross H expiry, missing children/Role/epoch/current lease refuse; synthetic H/report only, no BODY/provider/channel9");
}
