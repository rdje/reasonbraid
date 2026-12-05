//! Original signed admission/projection and actual callback waits. H and policy
//! are explicit fixtures; this is not host execution or mounted channel9 proof.
use super::factory_replay::unchanged;
use super::offer_reader::Session;
use super::*;
use crate::mailbox::{
    claim::{delivery, select, Error, Request},
    ledger,
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, MailboxCommandData, RequestId,
    RiskClass, TargetSelector, UtcTimestamp, MAX_MAILBOX_BODY_BYTES,
};

async fn policy(
    client: &reqwest::Client,
    base: &str,
    tenant: &str,
    role: &str,
    owner: &str,
    version: Option<i64>,
    until: time::OffsetDateTime,
) {
    let calls = if version.is_none() { 1 } else { 2 };
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,owner)
        .json(&json!({"tenant_id":tenant,"recipient_role":role,"expected_version":version,"reason":"original delivery fixture",
            "config":{"enabled":true,"total_dimensions":{"calls":30,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":30},
                "per_attempt":{"calls":calls,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":calls},
                "per_root":{"calls":if version.is_none(){5}else{30},"input_tokens":0,"output_tokens":0,"wall_clock_seconds":if version.is_none(){5}else{30}},
                "max_reply_depth":if version.is_none(){3}else{7},"max_concurrent":8,
                "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
}
async fn send(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    role: &str,
    key: &str,
    body: &str,
    reply: Option<&str>,
) -> String {
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":role,"kind":if reply.is_some(){"reply"}else{"question"},"body":body,"idempotency_key":key,"reply_to":reply})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    response.json::<Value>().await.unwrap()["message_id"]
        .as_str()
        .unwrap()
        .to_owned()
}
async fn deliver(
    session: &Session,
    key: RequestId,
) -> Result<select::Outcome<MailboxCommandData>, Error> {
    delivery::admit(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        Request { request_id: key },
    )
    .await
}

#[tokio::test]
async fn only_original_delivery_projects_exact_command_and_rechecks_after_callback_wait() {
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
        json!({"kind":"human","name":"original-delivery-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"original-delivery-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"original-delivery-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, role).await;
    let session = Session {
        state,
        node: role.into(),
        token,
        epoch,
    };
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("original-delivery-{role}"),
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
    policy(&client, &base, tenant, role, owner, None, until).await;
    let body = "\r\né🦀".repeat(8192);
    assert_eq!(body.len(), MAX_MAILBOX_BODY_BYTES);
    let input = send(&client, &base, sender, role, "full-original", &body, None).await;
    let key = RequestId::new();
    let (offer, command) = match deliver(&session, key).await.unwrap() {
        select::Outcome::Original { receipt, value } => (receipt, value),
        other => panic!("actual original BODY: {other:?}"),
    };
    let parts = command.as_parts();
    assert_eq!(parts.input.as_parts().body.as_str(), body);
    assert_eq!(parts.input.as_parts().message_id.as_str(), input);
    assert_eq!(parts.input.as_parts().tenant_id.to_string(), tenant);
    assert_eq!(parts.input.as_parts().sender_role.to_string(), sender);
    assert_eq!(parts.input.as_parts().recipient_role.to_string(), role);
    assert_eq!(parts.command_id, offer.command_id);
    assert_eq!(parts.authorization_id, offer.authz_ref);
    assert_eq!(parts.lease_epoch, epoch);
    assert_eq!(parts.policy_version.get(), 1);
    assert_eq!(parts.root.root_message_id.as_str(), input);
    assert_eq!(parts.root.input_depth, 0);
    assert_eq!(parts.root.limits.as_parts().per_root.calls, 5);
    let (root_issued_at, root_expires_at): (time::OffsetDateTime, time::OffsetDateTime) =
        sqlx::query_as(
            "SELECT issued_at, expires_at FROM mailbox_roots
             WHERE tenant_id = $1 AND root_message_id = $2",
        )
        .bind(tenant)
        .bind(&input)
        .fetch_one(&pool)
        .await
        .unwrap();
    let root_limits = parts.root.limits.as_parts();
    assert_eq!(
        root_limits.issued_at.unix_nanoseconds(),
        root_issued_at.unix_timestamp_nanos()
    );
    assert_eq!(
        root_limits.expires_at.unix_nanoseconds(),
        root_expires_at.unix_timestamp_nanos()
    );
    let encoded = serde_json::to_vec(&command).unwrap();
    assert_eq!(
        MailboxCommandData::from_json_slice(&encoded).unwrap(),
        command
    );
    type StoredDeliveryRow = (
        String,
        String,
        i64,
        time::OffsetDateTime,
        time::OffsetDateTime,
        time::OffsetDateTime,
        Option<time::OffsetDateTime>,
        Option<time::OffsetDateTime>,
        time::OffsetDateTime,
        time::OffsetDateTime,
    );
    let stored: StoredDeliveryRow = sqlx::query_as(
        "SELECT c.reservation_id,c.node_id,c.lease_epoch,c.issued_at,c.expires_at,b.bound_at, \
                a.received_at,m.acknowledged_at,m.created_at,m.expires_at \
         FROM mailbox_commands c JOIN mailbox_local_bindings b USING(tenant_id,command_id) \
         JOIN mailbox_command_accounting a USING(tenant_id,command_id) JOIN role_messages m \
         ON (m.tenant_id,m.message_id,m.recipient_role)=(c.tenant_id,c.input_message_id,c.recipient_role) \
         WHERE c.command_id=$1")
        .bind(offer.command_id.to_string()).fetch_one(&pool).await.unwrap();
    assert_eq!(parts.reservation.reservation_id.to_string(), stored.0);
    assert_eq!((stored.1.as_str(), stored.2), (role, epoch));
    assert_eq!(
        (
            parts.reservation.issued_at.unix_nanoseconds(),
            parts.reservation.expires_at.unix_nanoseconds()
        ),
        (
            stored.3.unix_timestamp_nanos(),
            stored.4.unix_timestamp_nanos()
        )
    );
    assert_eq!(
        stored.5.unix_timestamp_nanos(),
        offer.decided_at.unix_nanoseconds()
    );
    assert!(
        stored.6.is_none() && stored.7.is_none(),
        "BODY offer is neither transport receipt nor input ACK"
    );
    assert_eq!(
        (
            parts.input.as_parts().created_at.unix_nanoseconds(),
            parts.input.as_parts().expires_at.unix_nanoseconds()
        ),
        (
            stored.8.unix_timestamp_nanos(),
            stored.9.unix_timestamp_nanos()
        )
    );
    // New recipient policy does not reset the original root/depth/window caps.
    policy(&client, &base, tenant, role, owner, Some(1), until).await;
    let reply = send(
        &client,
        &base,
        sender,
        role,
        "inherited-original",
        "next exact body",
        Some(&input),
    )
    .await;
    let second = match deliver(&session, RequestId::new()).await.unwrap() {
        select::Outcome::Original { value, .. } => value,
        other => panic!("inherited actual BODY: {other:?}"),
    };
    let inherited = second.as_parts();
    assert_eq!(inherited.input.as_parts().message_id.as_str(), reply);
    assert_eq!(inherited.root.root_message_id.as_str(), input);
    assert_eq!(inherited.root.input_depth, 1);
    assert_eq!(inherited.policy_version.get(), 2);
    assert_eq!(inherited.reservation.held.calls, 2);
    assert_eq!(
        inherited.root.limits.as_parts().per_attempt.calls,
        2,
        "this recipient attempt cap"
    );
    assert_eq!(
        inherited.root.limits.as_parts().per_root.calls,
        5,
        "original aggregate cap, not new30"
    );
    assert_eq!(
        inherited.root.limits.as_parts().max_reply_depth,
        3,
        "original depth, not new7"
    );
    assert_eq!(
        inherited.root.limits.as_parts().expires_at,
        parts.root.limits.as_parts().expires_at
    );
    let waiting = send(
        &client,
        &base,
        sender,
        role,
        "must-not-be-picked-on-replay",
        "waiting",
        None,
    )
    .await;
    let before = unchanged(&pool, tenant).await;
    let held = ledger::tenant_total_in_tx(&pool, tenant).await.unwrap();
    let result = deliver(&session, key).await.unwrap();
    assert!(
        matches!(result,select::Outcome::OfferedReplay(ref receipt)if receipt==&offer),
        "replay has receipt DATA only: {result:?}"
    );
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(
        ledger::tenant_total_in_tx(&pool, tenant).await.unwrap(),
        held
    );
    // The existing database contract independently rejects an oversized source.
    // Do not bypass that constraint to manufacture unreachable projection data.
    let rejected =
        sqlx::query("UPDATE role_messages SET body=$2 WHERE tenant_id=$1 AND message_id=$3")
            .bind(tenant)
            .bind("x".repeat(MAX_MAILBOX_BODY_BYTES + 1))
            .bind(&waiting)
            .execute(&pool)
            .await
            .unwrap_err();
    let rejected = rejected.as_database_error().unwrap();
    assert_eq!(rejected.code().as_deref(), Some("23514"));
    assert_eq!(rejected.constraint(), Some("role_messages_body_check"));
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(
        ledger::tenant_total_in_tx(&pool, tenant).await.unwrap(),
        held
    );
    // A real SQL callback wait retains the provisional original. Its projected
    // value stays private until the factory's fresh final gates and commit.
    for window in [false, true] {
        let until: time::OffsetDateTime = if window {
            let until = sqlx::query_scalar("SELECT clock_timestamp()+interval '3 seconds'")
                .fetch_one(&pool)
                .await
                .unwrap();
            policy(&client, &base, tenant, role, owner, Some(2), until).await;
            until
        } else {
            sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
                .bind(&grant.grant_id).fetch_one(&pool).await.unwrap()
        };
        let before = unchanged(&pool, tenant).await;
        let held = ledger::tenant_total_in_tx(&pool, tenant).await.unwrap();
        let mut holder = crate::db::begin(&pool).await.unwrap();
        sqlx::query("SELECT pg_advisory_xact_lock(5063236,1)")
            .execute(&mut *holder)
            .await
            .unwrap();
        let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *holder)
            .await
            .unwrap();
        let worker = session.clone();
        let worker_key = RequestId::new();
        let job = tokio::spawn(async move {
            select::admit(
                &worker.state,
                &worker.node,
                &worker.token,
                worker.epoch,
                Request {
                    request_id: worker_key,
                },
                |mut original| {
                    Box::pin(async move {
                        sqlx::query("SELECT pg_advisory_xact_lock(5063236,1)")
                            .execute(&mut **original.transaction())
                            .await?;
                        original.into_command().await.map_err(Error::from)
                    })
                },
            )
            .await
        });
        let waiter=tokio::time::timeout(Duration::from_secs(4),async{loop{
            assert!(!job.is_finished(),"actual original callback must wait");
            let pid:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE 'SELECT pg_advisory_xact_lock(5063236,1)%' LIMIT 1")
                .bind(holder_pid).fetch_optional(&pool).await.unwrap();
            if let Some(pid)=pid{break pid;}tokio::time::sleep(Duration::from_millis(10)).await;
        }}).await.unwrap();
        expired(
            &pool,
            crate::db::decode_utc_timestamp(until, "expires_at").unwrap(),
        )
        .await;
        holder.commit().await.unwrap();
        let result = job.await.unwrap();
        if window {
            assert!(
                matches!(result, Err(Error::WindowClosed)),
                "original window expired: {result:?}"
            );
        } else {
            assert!(
                matches!(result, Err(Error::AuthorizationChanged)),
                "H expired: {result:?}"
            );
        }
        assert_eq!(
            unchanged(&pool, tenant).await,
            before,
            "whole original/cursor/binding/claim/root rollback"
        );
        assert_eq!(
            ledger::tenant_total_in_tx(&pool, tenant).await.unwrap(),
            held
        );
        let live:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM enrollment_boundaries b JOIN node_leases l ON l.node_id=$2 WHERE b.boundary_id=$1 AND b.status='active' AND b.expires_at>clock_timestamp() AND l.lease_expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM node_certificates c WHERE c.node_id=l.node_id AND c.revoked_at IS NULL AND c.expires_at>clock_timestamp()))")
            .bind(&grant.boundary_id).bind(role).fetch_one(&pool).await.unwrap();
        assert!(live);
        if !window {
            sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '20 minutes' WHERE grant_id=$1").bind(&grant.grant_id).execute(&pool).await.unwrap();
        }
        println!("original delivery callback window={window}: holder={holder_pid} waiter={waiter}, expired before return, whole rollback");
    }
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("original delivery witness: actual signed original-only full64KiB UTF-8 source/reservation/audit/epoch, strict encoded roundtrip, inherited immutable root with changed recipient attempt policy, no ACK/receipt, replay receipt-only before fresh mail, real callback H/window waits and whole original/cursor rollback; no host/provider/channel9 activation");
}
