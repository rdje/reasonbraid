//! Actual signed lookup/original writer and tenant transfer. H and received/
//! terminal-state setup are explicit fixtures, not issuer/body/host proof.
use super::*;
use crate::mailbox::claim::{
    first,
    replay::{self, Outcome},
    Error, Request,
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RequestId, RiskClass, TargetSelector,
    UtcTimestamp,
};
use std::sync::atomic::AtomicUsize;
use time::OffsetDateTime;

#[derive(Clone)]
pub(super) struct Session {
    pub(super) state: Arc<NodeChannelState>,
    pub(super) node: String,
    pub(super) token: String,
    pub(super) epoch: i64,
}
impl Session {
    pub(super) async fn read(&self, key: RequestId) -> Result<Outcome, Error> {
        replay::reconcile(
            &self.state,
            &self.node,
            &self.token,
            self.epoch,
            Request { request_id: key },
        )
        .await
    }
    pub(super) async fn offer(&self, key: RequestId, calls: Arc<AtomicUsize>) -> first::Offer {
        match first::admit(
            &self.state,
            &self.node,
            &self.token,
            self.epoch,
            Request { request_id: key },
            move |_| {
                Box::pin(async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
            },
        )
        .await
        .unwrap()
        {
            first::Outcome::Original { receipt, .. } => receipt,
            other => panic!("actual original fixture: {other:?}"),
        }
    }
}
pub(super) async fn send(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    recipient: &str,
    key: &str,
) -> String {
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":recipient,"kind":"question","body":format!("exact source {key} 🦀"),"idempotency_key":key})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned()
}
async fn counts(pool: &PgPool, tenant: &str) -> (i64, i64, i64, i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_command_accounting WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_local_bindings WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_handlings WHERE tenant_id=$1),(SELECT count(*) FROM mailbox_scan_positions WHERE tenant_id=$1)")
        .bind(tenant).fetch_one(pool).await.unwrap()
}
pub(super) async fn imported<F>(
    pool: &PgPool,
    tenant: &str,
    role: &str,
    key: RequestId,
    epoch: i64,
    factories: F,
) where
    F: FnOnce(Session, RequestId) -> futures_util::future::BoxFuture<'static, ()>,
{
    use crate::{site_authority, tenant_export};
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-offer-reader", "identities").unwrap();
    let identity =
        tenant_export::ExportIdentity::load_or_create(&fixture.join("source.pk8")).unwrap();
    let reason = |value: &str| site_authority::Reason::new(value).unwrap();
    let (_, bytes) = site_authority::export_tenant(
        pool,
        tenant,
        &identity,
        &reason("Carry complete original offer history"),
    )
    .await
    .unwrap();
    let database = format!("rb_offer_site_b_{}", uuid::Uuid::now_v7().simple());
    sqlx::query(&format!("CREATE DATABASE {database}"))
        .execute(pool)
        .await
        .unwrap();
    let b = PgPool::connect_with((*pool.connect_options()).clone().database(&database))
        .await
        .unwrap();
    sqlx::migrate!("../../migrations").run(&b).await.unwrap();
    site_authority::trust_exporter(
        &b,
        &identity.public_key(),
        &reason("Trust explicit source export"),
    )
    .await
    .unwrap();
    site_authority::import_tenant(
        &b,
        &bytes,
        &reason("Import original offer without local custody"),
    )
    .await
    .unwrap();
    let ca = Arc::new(ensure_server_ca(&b).await.unwrap());
    let state = Arc::new(NodeChannelState::new(b.clone(), ca.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(b.clone()).merge(crate::node_router(b.clone(), ca));
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let (channel, token, new_epoch, _) = registered_session(&b, &base, tenant, role).await;
    assert_eq!(
        new_epoch, epoch,
        "actual fresh signed destination coincides with original node and epoch"
    );
    let session = Session {
        state,
        node: role.into(),
        token,
        epoch: new_epoch,
    };
    let before = counts(&b, tenant).await;
    assert_eq!(before.2, 0, "no carried local binding");
    let audit:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM authorization_records WHERE tenant_id=$1 AND action='message_handle' AND decision='allowed')")
        .bind(tenant).fetch_one(&b).await.unwrap();
    assert!(audit);
    assert!(
        matches!(session.read(key).await, Err(Error::Incomplete)),
        "coincident current node/epoch cannot recreate original local binding"
    );
    factories(session.clone(), key).await;
    assert_eq!(
        counts(&b, tenant).await,
        before,
        "reader creates no new paid/claim/local binding/cursor data"
    );
    assert_eq!(
        tenant_export::collect(&b, tenant).await.unwrap()["mailbox_commands"],
        tenant_export::collect(pool, tenant).await.unwrap()["mailbox_commands"]
    );
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    b.close().await;
    sqlx::query(&format!("DROP DATABASE {database}"))
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn original_offer_reader_requires_current_h_and_exact_local_history() {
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
        json!({"kind":"human","name":"offer-reader-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"offer-reader-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"offer-reader-sender","tenant_id":tenant}),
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
    assert!(matches!(
        session.read(RequestId::new()).await.unwrap(),
        Outcome::Denied { .. }
    ));
    assert_eq!(counts(&pool, tenant).await, (0, 0, 0, 0, 0, 0));
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("offer-reader-{role}"),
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
    assert_eq!(
        session.read(RequestId::new()).await.unwrap(),
        Outcome::Missing
    );
    let empty_key = RequestId::new();
    let empty = match crate::mailbox::claim::empty(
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
        crate::mailbox::claim::Outcome::Empty {
            receipt,
            replayed: false,
        } => receipt,
        other => panic!("original Empty setup: {other:?}"),
    };
    assert_eq!(
        session.read(empty_key).await.unwrap(),
        Outcome::Empty(empty)
    );
    let until: OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,owner)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":null,"reason":"actual original offer metadata control",
            "config":{"enabled":true,"total_dimensions":{"calls":10,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":10},
                "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
                "per_root":{"calls":2,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":2},"max_reply_depth":4,"max_concurrent":8,
                "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let input = send(&client, &base, sender, role, "original-one").await;
    let calls = Arc::new(AtomicUsize::new(0));
    let key = RequestId::new();
    let offered = session.offer(key, calls.clone()).await;
    assert_eq!(
        session.read(key).await.unwrap(),
        Outcome::Offered(first::Offer {
            request_id: offered.request_id,
            command_id: offered.command_id,
            authz_ref: offered.authz_ref,
            decided_at: offered.decided_at
        })
    );
    let before = counts(&pool, tenant).await;
    assert_eq!(before, (1, 1, 1, 2, 1, 0));
    for _ in 0..2 {
        assert!(
            matches!(session.read(key).await.unwrap(),Outcome::Offered(receipt) if receipt==offered)
        );
    }
    assert_eq!(counts(&pool, tenant).await, before);
    let second_input = send(&client, &base, sender, role, "original-two").await;
    let second_key = RequestId::new();
    let second = session.offer(second_key, calls.clone()).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    // Explicit transport-state fixture only. No BODY delivery or host receipt proof.
    sqlx::query("UPDATE mailbox_command_accounting SET state='received',received_at=clock_timestamp() WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant).bind(second.command_id.to_string()).execute(&pool).await.unwrap();
    assert!(
        matches!(session.read(second_key).await.unwrap(),Outcome::Offered(receipt) if receipt==second)
    );
    imported(&pool, tenant, role, key, epoch, |_, _| Box::pin(async {})).await;
    let before = counts(&pool, tenant).await;
    let until:OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    sqlx::query("LOCK TABLE mailbox_commands IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *holder)
        .await
        .unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let worker = session.clone();
    let job = tokio::spawn(async move { worker.read(key).await });
    let waiter=tokio::time::timeout(Duration::from_secs(4),async {
        loop {
            assert!(!job.is_finished(),"actual joined original read must wait");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE 'SELECT c.authz_ref,c.reservation_id%' LIMIT 1")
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
    assert!(matches!(
        job.await.unwrap().unwrap(),
        Outcome::Denied { .. }
    ));
    assert_eq!(counts(&pool, tenant).await, before);
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '20 minutes' WHERE grant_id=$1").bind(&grant.grant_id).execute(&pool).await.unwrap();
    let original_body: String =
        sqlx::query_scalar("SELECT body FROM role_messages WHERE message_id=$1")
            .bind(&input)
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("UPDATE role_messages SET body='owned drift fixture' WHERE message_id=$1")
        .bind(&input)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(session.read(key).await, Err(Error::Incomplete)));
    sqlx::query("UPDATE role_messages SET body=$2 WHERE message_id=$1")
        .bind(&input)
        .bind(original_body)
        .execute(&pool)
        .await
        .unwrap();
    // Shape-only terminal fixture deliberately lacks a report. Complete history
    // cannot be reconstructed from the accounting state alone.
    sqlx::query("UPDATE mailbox_command_accounting SET state='outcome_unknown',closed_at=clock_timestamp() WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant).bind(offered.command_id.to_string()).execute(&pool).await.unwrap();
    assert!(matches!(session.read(key).await, Err(Error::Incomplete)));
    sqlx::query("DELETE FROM mailbox_command_accounting WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant)
        .bind(offered.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(session.read(key).await, Err(Error::Incomplete)));
    sqlx::query("DELETE FROM mailbox_local_bindings WHERE tenant_id=$1 AND command_id=$2")
        .bind(tenant)
        .bind(second.command_id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        session.read(second_key).await,
        Err(Error::Incomplete)
    ));
    let after = counts(&pool, tenant).await;
    assert_eq!(
        after,
        (2, 1, 1, 3, 2, 0),
        "no reader repairs the missing child or creates a new command/receipt/cursor"
    );
    let held:i64=sqlx::query_scalar("SELECT sum((effective_dimensions->>'calls')::bigint)::bigint FROM mailbox_accounting_effective WHERE tenant_id=$1")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    assert_eq!(
        held, 2,
        "missing accounting and received state retain original full holds"
    );
    let (other_channel, other_token, other_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let other = Session {
        state: state.clone(),
        node: sender.into(),
        token: other_token,
        epoch: other_epoch,
    };
    assert!(matches!(other.read(key).await, Err(Error::Conflict)));
    let replacement = channel.handshake(&handshake(role)).await.unwrap();
    assert_ne!(replacement.lease_epoch, epoch);
    let replacement = Session {
        state,
        node: role.into(),
        token: replacement.fencing_token,
        epoch: replacement.lease_epoch,
    };
    assert!(matches!(replacement.read(key).await, Err(Error::Conflict)));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(counts(&pool, tenant).await, after);
    assert_ne!(input, second_input);
    drop((channel, other_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("original offer reader witness: real signed caller/original first writer, current H/exact once receipt/no callback/new owner/paid mutation, SQL source hash/required parents/binding/accounting, received and terminal-pending fixtures explicit, exact public transfer with coincident signed node/epoch cannot recreate binding; actual history wait holder={holder_pid} waiter={waiter} crosses H expiry, missing children retain full holds/no repair, other Role/new epoch conflict; no BODY/terminal closure/channel9");
}
