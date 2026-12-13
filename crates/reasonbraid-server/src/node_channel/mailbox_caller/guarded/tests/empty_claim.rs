//! Empty claim writer/reader with real signed sessions; H is explicit fixture
//! configuration, not legitimate root issuer/new enrollment or channel9 proof.
use super::*;
use crate::mailbox::claim::{self, Error, Outcome, Request};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, RequestId, RiskClass, TargetSelector,
    UtcTimestamp,
};
use time::OffsetDateTime;

fn request() -> Request {
    Request {
        request_id: RequestId::new(),
    }
}
async fn audit_count(pool: &PgPool, tenant: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM authorization_records WHERE tenant_id=$1 AND action='message_handle'",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
    .unwrap()
}
async fn receipt_count(pool: &PgPool, key: RequestId) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM mailbox_claim_receipts WHERE request_id=$1")
        .bind(key.to_string())
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn request_wait(
    pool: &PgPool,
    holder: i32,
    job: &tokio::task::JoinHandle<Result<Outcome, Error>>,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(4),async {
        loop {
            assert!(!job.is_finished(),"claim must actually wait on its global request key");
            let pid: Option<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%pg_advisory_xact_lock%' LIMIT 1")
                .bind(holder).fetch_optional(pool).await.unwrap();
            if let Some(pid)=pid {return pid;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}

#[tokio::test]
async fn once_empty_requires_current_h_after_actual_request_wait() {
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
        json!({"kind":"human","name":"empty-claim-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let principal = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"empty-claim-recipient","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let absent = request();
    assert!(matches!(
        claim::empty(&state, role, &token, epoch, absent.clone())
            .await
            .unwrap(),
        Outcome::Denied { .. }
    ));
    assert_eq!(
        receipt_count(&pool, absent.request_id).await,
        0,
        "default no H creates no original empty"
    );

    // Existing finite own boundary + H-only fixture. This does not qualify the
    // legitimate site-root/additional-H issuer already owned by provisioning3.7.
    let boundary: String = sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("empty-claim-{role}"),
        boundary_id: boundary.clone(),
        tenant_id: tenant.parse().unwrap(),
        issuer: principal.parse().unwrap(),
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
        expires_at: UtcTimestamp::now().checked_add_millis(1_800_000).unwrap(),
        status: GrantStatus::Active,
    };
    crate::authority::create_grant(&pool, &grant).await.unwrap();
    let first = request();
    let decoded: Request = serde_json::from_value(json!({"request_id":first.request_id})).unwrap();
    assert_eq!(decoded.request_id, first.request_id);
    for invalid in [
        json!({}),
        json!({"request_id":role}),
        json!({"request_id":first.request_id,"tenant_id":tenant}),
        json!({"request_id":first.request_id,"recipient_role":role}),
        json!({"request_id":first.request_id,"body":"not a claim selector"}),
    ] {
        assert!(serde_json::from_value::<Request>(invalid).is_err());
    }
    let duplicate = format!(
        "{{\"request_id\":\"{}\",\"request_id\":\"{}\"}}",
        first.request_id, first.request_id
    );
    assert!(serde_json::from_str::<Request>(&duplicate).is_err());
    let original = match claim::empty(&state, role, &token, epoch, first.clone())
        .await
        .unwrap()
    {
        Outcome::Empty {
            receipt,
            replayed: false,
        } => receipt,
        other => panic!("original empty: {other:?}"),
    };
    assert_eq!(original.request_id, first.request_id);
    assert_eq!(receipt_count(&pool, first.request_id).await, 1);
    let (receipt_at, audit_at): (time::OffsetDateTime, time::OffsetDateTime) = sqlx::query_as(
        "SELECT r.decided_at, a.decided_at FROM mailbox_claim_receipts r
         JOIN authorization_records a ON (a.tenant_id, a.record_id) = (r.tenant_id, r.authz_ref)
         WHERE r.tenant_id = $1 AND r.request_id = $2",
    )
    .bind(tenant)
    .bind(first.request_id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        original.decided_at.unix_nanoseconds(),
        receipt_at.unix_timestamp_nanos()
    );
    assert_eq!(receipt_at, audit_at);
    let stored: (Vec<u8>,i64,String,i64) = sqlx::query_as("SELECT request_fingerprint,channel_version,node_id,issuing_lease_epoch FROM mailbox_claim_receipts WHERE request_id=$1")
        .bind(first.request_id.to_string()).fetch_one(&pool).await.unwrap();
    assert_eq!(
        (stored.0.len(), stored.1, stored.2.as_str(), stored.3),
        (32, 9, role, epoch)
    );
    match claim::empty(&state, role, &token, epoch, first.clone())
        .await
        .unwrap()
    {
        Outcome::Empty {
            receipt,
            replayed: true,
        } => assert_eq!(receipt, original),
        other => panic!("exact empty replay: {other:?}"),
    }

    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,principal)
        .json(&json!({"recipient_role":role,"kind":"question","body":"do not turn a populated mailbox into empty","idempotency_key":"empty-claim-populated"}))
        .send().await.unwrap();
    assert_eq!(response.status(), 201);
    let message: Value = response.json().await.unwrap();
    let message = message["message_id"].as_str().unwrap();
    let populated = request();
    let before = audit_count(&pool, tenant).await;
    assert!(matches!(
        claim::empty(&state, role, &token, epoch, populated.clone()).await,
        Err(Error::NonEmpty)
    ));
    assert_eq!(receipt_count(&pool, populated.request_id).await, 0);
    assert_eq!(
        audit_count(&pool, tenant).await,
        before,
        "nonempty branch rolls even provisional H audit back"
    );
    match claim::empty(&state, role, &token, epoch, first.clone())
        .await
        .unwrap()
    {
        Outcome::Empty {
            receipt,
            replayed: true,
        } => assert_eq!(receipt, original),
        other => panic!("mail arriving later must not replace saved empty: {other:?}"),
    }
    let unacked: bool = sqlx::query_scalar(
        "SELECT acknowledged_at IS NULL FROM role_messages WHERE tenant_id=$1 AND message_id=$2",
    )
    .bind(tenant)
    .bind(message)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(unacked);
    let response = client
        .post(format!("{base}/v1/messages/{message}/ack"))
        .header(crate::PRINCIPAL_HEADER, role)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);

    let fault = request();
    let ddl=format!("CREATE FUNCTION empty_claim_fault() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.request_id='{}' THEN RAISE EXCEPTION 'owned empty claim fault' USING ERRCODE='23514'; END IF; RETURN NEW; END $$",fault.request_id);
    sqlx::query(&ddl).execute(&pool).await.unwrap();
    sqlx::query("CREATE TRIGGER empty_claim_fault BEFORE INSERT ON mailbox_claim_receipts FOR EACH ROW EXECUTE FUNCTION empty_claim_fault()")
        .execute(&pool).await.unwrap();
    let before = audit_count(&pool, tenant).await;
    let failed = claim::empty(&state, role, &token, epoch, fault.clone()).await;
    let Err(Error::Caller(MailboxCallerError::Guard(GuardError::Storage(error)))) = failed else {
        panic!("original SQL error lost: {failed:?}")
    };
    assert_eq!(
        error.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    assert_eq!(audit_count(&pool, tenant).await, before);
    assert_eq!(receipt_count(&pool, fault.request_id).await, 0);
    sqlx::query("DROP TRIGGER empty_claim_fault ON mailbox_claim_receipts")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION empty_claim_fault()")
        .execute(&pool)
        .await
        .unwrap();

    // Adversarial stored selector fixture: original digest belongs to a DIFFERENT
    // RequestId. It cannot become a current valid empty claim or be repaired.
    let mismatch = request();
    sqlx::query("INSERT INTO mailbox_claim_receipts SELECT $1,tenant_id,recipient_role,node_id,issuing_lease_epoch,channel_version,request_fingerprint,authz_ref,result,command_id,decided_at FROM mailbox_claim_receipts WHERE request_id=$2")
        .bind(mismatch.request_id.to_string()).bind(first.request_id.to_string()).execute(&pool).await.unwrap();
    let before = audit_count(&pool, tenant).await;
    assert!(matches!(
        claim::empty(&state, role, &token, epoch, mismatch).await,
        Err(Error::Conflict)
    ));
    assert_eq!(audit_count(&pool, tenant).await, before);
    let other = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"empty-claim-other"}),
    )
    .await;
    let other_tenant = other["tenant_id"].as_str().unwrap();
    let foreign = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"empty-claim-foreign","tenant_id":other_tenant}),
    )
    .await;
    let foreign = foreign["principal_id"].as_str().unwrap();
    let (_, foreign_token, foreign_epoch, _) =
        registered_session(&pool, &base, other_tenant, foreign).await;
    let before = audit_count(&pool, other_tenant).await;
    assert!(matches!(
        claim::empty(
            &state,
            foreign,
            &foreign_token,
            foreign_epoch,
            first.clone()
        )
        .await,
        Err(Error::Conflict)
    ));
    assert_eq!(
        audit_count(&pool, other_tenant).await,
        before,
        "foreign collision discloses no outcome and writes no H effect"
    );

    // Owned damaged original evidence, never a legitimate history repair.
    sqlx::query(
        "UPDATE authorization_records SET grant_id=NULL WHERE tenant_id=$1 AND record_id=$2",
    )
    .bind(tenant)
    .bind(original.authz_ref.to_string())
    .execute(&pool)
    .await
    .unwrap();
    let before = audit_count(&pool, tenant).await;
    assert!(matches!(
        claim::empty(&state, role, &token, epoch, first.clone()).await,
        Err(Error::Incomplete)
    ));
    assert_eq!(audit_count(&pool, tenant).await, before);
    let fresh = channel.handshake(&handshake(role)).await.unwrap();
    assert!(fresh.lease_epoch > epoch);
    assert!(matches!(
        claim::empty(
            &state,
            role,
            &fresh.fencing_token,
            fresh.lease_epoch,
            first.clone()
        )
        .await,
        Err(Error::Conflict)
    ));

    // Expiry at this key must be refused before interpreting old history.
    let lease_expiry: OffsetDateTime = sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let mut history_holder = crate::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1,hashtext($2))")
        .bind(claim::CLAIM_LOCK_CLASS)
        .bind(first.request_id.to_string())
        .execute(&mut *history_holder)
        .await
        .unwrap();
    let history_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *history_holder)
        .await
        .unwrap();
    let history_job = {
        let (state, role, token, request) = (
            state.clone(),
            role.to_owned(),
            fresh.fencing_token.clone(),
            first.clone(),
        );
        let epoch = fresh.lease_epoch;
        tokio::spawn(async move { claim::empty(&state, &role, &token, epoch, request).await })
    };
    let history_waiter = request_wait(&pool, history_pid, &history_job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(lease_expiry, "lease_expires_at").unwrap(),
    )
    .await;
    history_holder.commit().await.unwrap();
    let history_result = tokio::time::timeout(Duration::from_secs(8), history_job)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(history_result,Err(Error::Caller(MailboxCallerError::Ineligible))),
        "expired session must be refused before original history after actual key wait: {history_result:?}");
    println!("empty claim eligibility witness: holder={history_pid} waiter={history_waiter}, real key wait expires lease before original history");
    let fresh = channel.handshake(&handshake(role)).await.unwrap();

    // Actual key wait crosses ONLY H's deadline; parent, cert and renewed session
    // remain live. The callback must use its database time after this wait.
    let expiring = request();
    let expiry: OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock($1,hashtext($2))")
        .bind(claim::CLAIM_LOCK_CLASS)
        .bind(expiring.request_id.to_string())
        .execute(&mut *holder)
        .await
        .unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let job = {
        let (state, role, token, request) = (
            state.clone(),
            role.to_owned(),
            fresh.fencing_token.clone(),
            expiring.clone(),
        );
        let epoch = fresh.lease_epoch;
        tokio::spawn(async move { claim::empty(&state, &role, &token, epoch, request).await })
    };
    let waiter = request_wait(&pool, holder_pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(expiry, "expires_at").unwrap(),
    )
    .await;
    let still_live: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM enrollment_boundaries b JOIN node_leases l ON l.node_id=$2 WHERE b.boundary_id=$1 AND b.status='active' AND b.expires_at>clock_timestamp() AND b.permitted_actions ? 'message_handle' AND l.lease_expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM node_certificates c WHERE c.node_id=l.node_id AND c.revoked_at IS NULL AND c.expires_at>clock_timestamp()))")
        .bind(boundary).bind(role).fetch_one(&pool).await.unwrap();
    assert!(
        still_live,
        "only H grant must have expired during actual request wait"
    );
    holder.commit().await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(8), job)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let Outcome::Denied { record_id, .. } = result else {
        panic!("H expired across actual request-key wait: {result:?}")
    };
    let decided: OffsetDateTime=sqlx::query_scalar("SELECT decided_at FROM authorization_records WHERE tenant_id=$1 AND record_id=$2 AND decision='denied' AND action='message_handle'")
        .bind(tenant).bind(record_id).fetch_one(&pool).await.unwrap();
    assert!(decided >= expiry);
    assert_eq!(receipt_count(&pool, expiring.request_id).await, 0);
    let commands: i64 =
        sqlx::query_scalar("SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(commands, 0);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("empty claim witness: actual signed own Role, default no H, explicit H fixture, original/stable empty+exact old audit, strict RequestId-only intent, populated rollback/no false Empty/no ACK, original SQL23514 whole rollback, mismatched/foreign/epoch conflicts and incomplete audit refuse; actual key wait holder={holder_pid} waiter={waiter} crosses H expiry while parent/session/cert stay live, final denial clock after expiry; private9 data/no9 wire/BODY/hold/producer grant");
}
