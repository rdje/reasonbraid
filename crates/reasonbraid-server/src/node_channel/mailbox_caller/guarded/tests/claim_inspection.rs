//! Historical read selectors use actual signed sessions. No channel9 wire,
//! legitimate H issuer, original host completion or provider proof is inferred.
use super::factory_replay::unchanged;
use super::offer_reader::{imported, Session};
use super::transport_receipt::{held, offer, policy};
use super::*;
use crate::mailbox::{
    claim,
    inspection::{
        self,
        request::{self, Outcome},
    },
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RequestId, RiskClass, TargetSelector,
    UtcTimestamp,
};

async fn read(session: &Session, key: RequestId) -> Result<Outcome, claim::Error> {
    request::inspect(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        claim::Request { request_id: key },
    )
    .await
}
async fn wait_claim<T>(pool: &PgPool, holder: i32, job: &tokio::task::JoinHandle<T>) -> i32 {
    tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            assert!(!job.is_finished(), "must actually wait on unchanged original receipt");
            let pid: Option<i32> = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%mailbox_claim_receipts%' LIMIT 1")
                .bind(holder).fetch_optional(pool).await.unwrap();
            if let Some(pid) = pid { return pid; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}
async fn block_claim(
    pool: &PgPool,
    key: RequestId,
) -> (sqlx::Transaction<'_, sqlx::Postgres>, i32) {
    let mut tx = crate::db::begin(pool).await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    sqlx::query("SELECT request_id FROM mailbox_claim_receipts WHERE request_id=$1 FOR UPDATE")
        .bind(key.to_string())
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    (tx, pid)
}

#[tokio::test]
async fn historical_claim_selector_preserves_empty_and_original_epoch_without_admission() {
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
    assert!(matches!(
        read(&session, RequestId::new()).await.unwrap(),
        Outcome::Denied { .. }
    ));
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
    let key = RequestId::new();
    let original = match claim::empty(
        &session.state,
        role,
        &session.token,
        epoch,
        claim::Request { request_id: key },
    )
    .await
    .unwrap()
    {
        claim::Outcome::Empty {
            receipt,
            replayed: false,
        } => receipt,
        other => panic!("actual original Empty required: {other:?}"),
    };
    let empty = read(&session, key).await.unwrap();
    let Outcome::Empty(ref metadata) = empty else {
        panic!("original Empty metadata");
    };
    assert_eq!(metadata.request_id, key);
    assert_eq!(metadata.issuing_lease_epoch, epoch);
    assert_eq!(metadata.channel_version, 9);
    assert_eq!(metadata.authz_ref, original.authz_ref);
    assert_eq!(metadata.decided_at, original.decided_at);
    let audit_key = RequestId::new();
    assert!(matches!(
        claim::empty(
            &session.state,
            role,
            &session.token,
            epoch,
            claim::Request {
                request_id: audit_key
            }
        )
        .await
        .unwrap(),
        claim::Outcome::Empty {
            replayed: false,
            ..
        }
    ));
    let first = offer(
        &session,
        &client,
        &base,
        sender,
        "claim-inspection-private-body",
    )
    .await;
    let before = unchanged(&pool, tenant).await;
    let held_before = held(&pool, tenant).await;
    assert_eq!(
        read(&session, key).await.unwrap(),
        empty,
        "later live mail never changes historical Empty into current emptiness"
    );
    let offered = read(&session, first.request_id).await.unwrap();
    let Outcome::Command(ref metadata) = offered else {
        panic!("original command metadata");
    };
    let inspection::Outcome::Found(by_command) = inspection::command(
        &session.state,
        role,
        &session.token,
        epoch,
        first.command_id,
    )
    .await
    .unwrap() else {
        panic!("direct command control");
    };
    assert_eq!(metadata, &by_command);
    assert_eq!(metadata.request_id, first.request_id);
    assert_eq!(metadata.issuing_lease_epoch, epoch);
    assert!(!serde_json::to_string(metadata)
        .unwrap()
        .contains("claim-inspection-private-body"));
    assert_eq!(
        read(&session, RequestId::new()).await.unwrap(),
        Outcome::NotFound
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(held(&pool, tenant).await, held_before);

    let command_key = first.request_id;
    imported(
        &pool,
        tenant,
        role,
        command_key,
        epoch,
        move |destination, _| {
            Box::pin(async move {
                assert_eq!(
                    read(&destination, command_key).await.unwrap(),
                    Outcome::Incomplete
                );
            })
        },
    )
    .await;
    let mut other_h = grant.clone();
    other_h.grant_id = format!("claim-inspection-h-{sender}");
    other_h.subject = GrantSubject::Role(sender.parse().unwrap());
    crate::authority::create_grant(&pool, &other_h)
        .await
        .unwrap();
    let (foreign_channel, token, other_epoch, _) =
        registered_session(&pool, &base, tenant, sender).await;
    let foreign = Session {
        state: channel_state.clone(),
        node: sender.into(),
        token,
        epoch: other_epoch,
    };
    assert_eq!(read(&foreign, key).await.unwrap(), Outcome::NotFound);
    assert_eq!(
        read(&foreign, first.request_id).await.unwrap(),
        Outcome::NotFound
    );
    assert_eq!(
        read(&foreign, RequestId::new()).await.unwrap(),
        Outcome::NotFound
    );

    // A distinct malformed import carries another key's checksum. Retain the
    // real immutable original, with no trigger disabling or product changes.
    let corrupt_key = RequestId::new();
    sqlx::query("INSERT INTO mailbox_claim_receipts SELECT $1,tenant_id,recipient_role,node_id,issuing_lease_epoch,channel_version,request_fingerprint,authz_ref,result,command_id,decided_at FROM mailbox_claim_receipts WHERE request_id=$2")
        .bind(corrupt_key.to_string()).bind(key.to_string()).execute(&pool).await.unwrap();
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        read(&session, corrupt_key).await.unwrap(),
        Outcome::Incomplete
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    // The second actual Empty is replaced only as an explicit imported-history
    // fixture. Its original checksum remains correct, isolating audit correlation.
    let mut audit_row: Value =
        sqlx::query_scalar("SELECT to_jsonb(r) FROM mailbox_claim_receipts r WHERE request_id=$1")
            .bind(audit_key.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
    let altered_decision = original
        .decided_at
        .checked_sub_duration(std::time::Duration::from_secs(1))
        .unwrap();
    audit_row["decided_at"] = serde_json::to_value(altered_decision).unwrap();
    sqlx::query("DELETE FROM mailbox_claim_receipts WHERE request_id=$1")
        .bind(audit_key.to_string())
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_claim_receipts SELECT * FROM jsonb_populate_record(NULL::mailbox_claim_receipts,$1)")
        .bind(audit_row).execute(&pool).await.unwrap();
    let before = unchanged(&pool, tenant).await;
    assert_eq!(
        read(&session, audit_key).await.unwrap(),
        Outcome::Incomplete
    );
    assert_eq!(unchanged(&pool, tenant).await, before);

    let obsolete = session.clone();
    let issued = channel.handshake(&handshake(role)).await.unwrap();
    session.token = issued.fencing_token;
    session.epoch = issued.lease_epoch;
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1")
        .bind(role).execute(&pool).await.unwrap();
    let before = unchanged(&pool, tenant).await;
    assert_eq!(read(&session, key).await.unwrap(), empty);
    assert_eq!(read(&session, first.request_id).await.unwrap(), offered);
    assert!(matches!(
        read(&obsolete, key).await,
        Err(claim::Error::Caller(MailboxCallerError::Ineligible))
    ));
    assert!(matches!(
        claim::empty(
            &session.state,
            role,
            &session.token,
            session.epoch,
            claim::Request { request_id: key }
        )
        .await,
        Err(claim::Error::Conflict)
    ));
    assert!(matches!(
        session.read(first.request_id).await,
        Err(claim::Error::Conflict)
    ));
    let entered = Arc::new(AtomicBool::new(false));
    let called = entered.clone();
    let admission = claim::first::admit(
        &session.state,
        role,
        &session.token,
        session.epoch,
        claim::Request {
            request_id: first.request_id,
        },
        move |_| {
            Box::pin(async move {
                called.store(true, Ordering::SeqCst);
                Ok(())
            })
        },
    )
    .await;
    assert!(matches!(admission, Err(claim::Error::Conflict)));
    assert!(!entered.load(Ordering::SeqCst));
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(held(&pool, tenant).await, held_before);

    // Unchanged original row: no UPDATE wakes the reader with a refreshed tuple.
    let before = unchanged(&pool, tenant).await;
    let (holder, holder_pid) = block_claim(&pool, key).await;
    let at: time::OffsetDateTime = sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let worker = session.clone();
    let job = tokio::spawn(async move { read(&worker, key).await });
    let waiter = wait_claim(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    let Outcome::Denied { record_id, .. } = job.await.unwrap().unwrap() else {
        panic!("Handle expired during actual claim row wait");
    };
    let fresh: bool = sqlx::query_scalar("SELECT decision='denied' AND action='message_handle' AND decided_at>=$2 FROM authorization_records WHERE record_id=$1")
        .bind(record_id).bind(at).fetch_one(&pool).await.unwrap();
    assert!(fresh);
    assert_eq!(unchanged(&pool, tenant).await, before);
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '15 minutes' WHERE grant_id=$1")
        .bind(&grant.grant_id).execute(&pool).await.unwrap();
    let (holder, caller_holder) = block_claim(&pool, key).await;
    let at: time::OffsetDateTime = sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let audit_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    let worker = session.clone();
    let job = tokio::spawn(async move { read(&worker, key).await });
    let caller_waiter = wait_claim(&pool, caller_holder, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(at, "lease_expires_at").unwrap(),
    )
    .await;
    holder.commit().await.unwrap();
    assert!(matches!(
        job.await.unwrap(),
        Err(claim::Error::Caller(MailboxCallerError::Ineligible))
    ));
    let audit_after: i64 =
        sqlx::query_scalar("SELECT count(*) FROM authorization_records WHERE tenant_id=$1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        audit_after, audit_before,
        "actual caller failure rolls back provisional H audit"
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(held(&pool, tenant).await, held_before);
    println!("claim inspection witness: actual signed current caller/H; original Empty survives new mail and newer lease, own command matches body-free command snapshot, foreign/missing equal and imported offered history incomplete; corrupt checksum/audit incomplete without repair; admission/old reader still conflict on original epoch and no original callback; unchanged receipt wait {holder_pid}->{waiter} crosses H expiry with fresh denial; unchanged receipt wait {caller_holder}->{caller_waiter} crosses actual lease expiry with whole rollback; no BODY/ACK/cursor/hold/owner or channel9/host/provider proof");
    drop((channel, foreign_channel));
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
