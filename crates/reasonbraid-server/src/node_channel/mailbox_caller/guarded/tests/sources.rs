//! Source discovery uses signed sessions. H setup and invitation-shaped row
//! below are owned fixtures, not issuer/invitation/claim/body qualifications.
use super::*;
use crate::mailbox::{
    claim::{
        self,
        sources::{self, Cursor, Outcome},
    },
    pending, reservation,
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, MailboxCommandId, MailboxMessageRef,
    RiskClass, TargetSelector, UtcTimestamp,
};

async fn send(
    client: &reqwest::Client,
    base: &str,
    sender: &str,
    recipient: &str,
    kind: &str,
    key: &str,
    reply: Option<&MailboxMessageRef>,
) -> MailboxMessageRef {
    let response=client.post(format!("{base}/v1/messages")).header(crate::PRINCIPAL_HEADER,sender)
        .json(&json!({"recipient_role":recipient,"kind":kind,"body":format!("body-{key}"),"idempotency_key":key,"reply_to":reply}))
        .send().await.unwrap();
    assert_eq!(response.status(), 201);
    let value: Value = response.json().await.unwrap();
    MailboxMessageRef::new(value["message_id"].as_str().unwrap()).unwrap()
}
async fn capture(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    after: Option<Cursor>,
) -> Result<Outcome, claim::Error> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move { sources::capture_in_caller(&mut caller, after.as_ref()).await })
        })
        .await
}
fn page(outcome: Outcome) -> sources::Page {
    match outcome {
        Outcome::Captured { page, .. } => page,
        other => panic!("source capture: {other:?}"),
    }
}

async fn effect_counts(pool: &PgPool, tenant: &str) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1),
                (SELECT count(*) FROM mailbox_claim_receipts WHERE tenant_id=$1),
                (SELECT count(*) FROM role_messages WHERE tenant_id=$1 AND acknowledged_at IS NOT NULL)",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
    .unwrap()
}
async fn blocked(
    pool: &PgPool,
    pid: i32,
    job: &tokio::task::JoinHandle<Result<Outcome, claim::Error>>,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(4),async {
        loop {
            assert!(!job.is_finished(),"actual source SELECT must wait");
            let waiter:Option<i32>=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%role_messages m%' LIMIT 1")
                .bind(pid).fetch_optional(pool).await.unwrap();
            if let Some(waiter)=waiter {return waiter;}
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap()
}

#[tokio::test]
async fn potential_sources_are_scoped_bounded_and_recheck_h_after_actual_read_wait() {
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
    let owner = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"source-capture-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let principal = owner["principal_id"].as_str().unwrap();
    let recipient = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"source-capture-recipient","tenant_id":tenant}),
    )
    .await;
    let recipient = recipient["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"source-capture-sender","tenant_id":tenant}),
    )
    .await;
    let sender = sender["principal_id"].as_str().unwrap();
    let sibling = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"source-capture-sibling","tenant_id":tenant}),
    )
    .await;
    let sibling = sibling["principal_id"].as_str().unwrap();
    let (channel, token, epoch, _) = registered_session(&pool, &base, tenant, recipient).await;
    send(
        &client,
        &base,
        sender,
        sibling,
        "question",
        "foreign-recipient",
        None,
    )
    .await;
    send(
        &client,
        &base,
        principal,
        recipient,
        "question",
        "human-source",
        None,
    )
    .await;
    let acked = send(
        &client,
        &base,
        sender,
        recipient,
        "question",
        "acked-source",
        None,
    )
    .await;
    let response = client
        .post(format!("{base}/v1/messages/{}/ack", acked.as_str()))
        .header(crate::PRINCIPAL_HEADER, recipient)
        .query(&[("allow_unread", true)])
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let old = send(
        &client,
        &base,
        sender,
        recipient,
        "question",
        "expired-source",
        None,
    )
    .await;
    sqlx::query("UPDATE role_messages SET created_at=clock_timestamp()-interval '2 seconds',expires_at=clock_timestamp()-interval '1 second' WHERE message_id=$1")
        .bind(old.as_str()).execute(&pool).await.unwrap();
    let mut expected = vec![];
    for (kind, key) in [
        ("question", "eligible-question"),
        ("bug_report", "eligible-bug"),
        ("feature_request", "eligible-feature"),
        ("other", "eligible-other"),
    ] {
        expected.push(send(&client, &base, sender, recipient, kind, key, None).await);
    }
    // A deliberately invitation-shaped stored selector, no actual invitation
    // consent/ownership; the nullable thread text is not a thread permit.
    sqlx::query("INSERT INTO role_messages(message_id,tenant_id,sender_id,recipient_role,kind,body,idempotency_key,created_at,expires_at,thread_id) VALUES('msg_source_invitation_fixture',$1,$2,$3,'invitation','owned unsupported source','source-invitation-fixture',clock_timestamp(),clock_timestamp()+interval '5 minutes','owned-thread-reference')")
        .bind(tenant).bind(sender).bind(recipient).execute(&pool).await.unwrap();
    let retired = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"source-capture-retired","tenant_id":tenant}),
    )
    .await;
    let retired = retired["principal_id"].as_str().unwrap();
    send(
        &client,
        &base,
        retired,
        recipient,
        "question",
        "retired-source",
        None,
    )
    .await;
    let response = client
        .post(format!("{base}/v1/admin/roles/{retired}/retire"))
        .header(crate::PRINCIPAL_HEADER, principal)
        .json(&json!({"tenant_id":tenant,"reason":"source capture control"}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let refused = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"source-capture-refused","tenant_id":tenant}),
    )
    .await;
    let refused = refused["principal_id"].as_str().unwrap();
    send(
        &client,
        &base,
        refused,
        recipient,
        "question",
        "refused-source",
        None,
    )
    .await;
    let response = client
        .put(format!("{base}/v1/messages/refusals/{refused}"))
        .header(crate::PRINCIPAL_HEADER, recipient)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    let other = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"source-capture-other-tenant"}),
    )
    .await;
    let other_tenant = other["tenant_id"].as_str().unwrap();
    let other_sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"other-source-sender","tenant_id":other_tenant}),
    )
    .await;
    let other_recipient = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"other-source-recipient","tenant_id":other_tenant}),
    )
    .await;
    send(
        &client,
        &base,
        other_sender["principal_id"].as_str().unwrap(),
        other_recipient["principal_id"].as_str().unwrap(),
        "question",
        "foreign-tenant-source",
        None,
    )
    .await;
    assert!(matches!(
        capture(&state, recipient, &token, epoch, None)
            .await
            .unwrap(),
        Outcome::Denied { .. }
    ));

    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("source-capture-{recipient}"),
        boundary_id: boundary.clone(),
        tenant_id: tenant.parse().unwrap(),
        issuer: principal.parse().unwrap(),
        subject: GrantSubject::Role(recipient.parse().unwrap()),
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
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT date_trunc('second',clock_timestamp()+interval '20 minutes')")
            .fetch_one(&pool)
            .await
            .unwrap();
    let response=client.post(format!("{base}/v1/admin/mailbox/policies")).header(crate::PRINCIPAL_HEADER,principal)
        .json(&json!({"tenant_id":tenant,"recipient_role":recipient,"expected_version":null,"reason":"owned source filter fixture",
            "config":{"enabled":true,"total_dimensions":{"calls":100,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":100},
            "per_attempt":{"calls":1,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":1},
            "per_root":{"calls":10,"input_tokens":0,"output_tokens":0,"wall_clock_seconds":10},"max_reply_depth":4,"max_concurrent":4,
            "expires_at":policy_expiry_wire(until)}})).send().await.unwrap();
    assert_eq!(response.status(), 201);
    let admitted = send(
        &client,
        &base,
        sender,
        recipient,
        "question",
        "admitted-source",
        None,
    )
    .await;
    let admission_input = admitted.clone();
    state
        .with_mailbox_caller(recipient, &token, epoch, move |mut caller| {
            Box::pin(async move {
                let (_, not_after) = caller.revalidate_window().await?;
                let request = reservation::Request {
                    tenant: caller.route().tenant_id(),
                    recipient: caller.route().role_id(),
                    input: &admission_input,
                    command: MailboxCommandId::new(),
                    node: caller.route().role_id().into(),
                    lease_epoch: caller.lease_epoch(),
                    not_after,
                };
                let pending::PendingOutcome::New(original) =
                    pending::reserve_in_tx(caller.transaction()?, &request).await?
                else {
                    panic!("actual original fixture admission")
                };
                original.release_unexposed().await?;
                Ok::<(), claim::Error>(())
            })
        })
        .await
        .unwrap();
    let reply = send(
        &client,
        &base,
        recipient,
        sender,
        "reply",
        "lineage-out",
        Some(&admitted),
    )
    .await;
    let reply_back = send(
        &client,
        &base,
        sender,
        recipient,
        "reply",
        "lineage-back",
        Some(&reply),
    )
    .await;
    expected.push(reply_back.clone());
    let first = page(
        capture(&state, recipient, &token, epoch, None)
            .await
            .unwrap(),
    );
    assert_eq!(
        first
            .sources
            .iter()
            .map(|s| s.input.clone())
            .collect::<Vec<_>>(),
        expected,
        "only own potential role-origin sources in original order"
    );
    assert!(!first.has_more && first.next.is_none());
    assert!(first.checked_at >= first.read_at && first.lease_expires_at > first.checked_at);
    let actual_expiry: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT lease_expires_at FROM node_leases WHERE node_id=$1 AND lease_epoch=$2",
    )
    .bind(recipient)
    .bind(epoch)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        first.lease_expires_at.unix_nanoseconds(),
        actual_expiry.unix_timestamp_nanos()
    );
    let hint = first
        .sources
        .iter()
        .find(|s| s.input == reply_back)
        .unwrap()
        .root_hint
        .as_ref()
        .unwrap();
    assert_eq!(hint.root, admitted);
    assert_eq!(hint.depth, 2);
    assert!(first.sources.iter().all(|s| s.sender.to_string() == sender));
    for index in 0..65 {
        expected.push(
            send(
                &client,
                &base,
                sender,
                recipient,
                "question",
                &format!("page-{index}"),
                None,
            )
            .await,
        );
    }
    let tie = sources::PAGE_SIZE - 1;
    let tied_at: time::OffsetDateTime = sqlx::query_scalar(
        "WITH boundary AS MATERIALIZED (
             SELECT created_at FROM role_messages
             WHERE tenant_id=$1 AND recipient_role=$2 AND message_id=$3
         )
         UPDATE role_messages m SET created_at=boundary.created_at
         FROM boundary
         WHERE m.tenant_id=$1 AND m.recipient_role=$2 AND m.message_id=$4
         RETURNING m.created_at",
    )
    .bind(tenant)
    .bind(recipient)
    .bind(expected[tie].as_str())
    .bind(expected[tie + 1].as_str())
    .fetch_one(&pool)
    .await
    .unwrap();
    expected[tie..=tie + 1].sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let first = page(
        capture(&state, recipient, &token, epoch, None)
            .await
            .unwrap(),
    );
    assert_eq!(first.sources.len(), sources::PAGE_SIZE);
    assert!(first.has_more);
    let cursor = first.next.clone().unwrap();
    let second = page(
        capture(&state, recipient, &token, epoch, Some(cursor.clone()))
            .await
            .unwrap(),
    );
    assert!(!second.has_more && second.next.is_none());
    assert_eq!(
        first.sources.last().unwrap().created_at.unix_nanoseconds(),
        tied_at.unix_timestamp_nanos()
    );
    assert_eq!(
        second
            .sources
            .first()
            .unwrap()
            .created_at
            .unix_nanoseconds(),
        tied_at.unix_timestamp_nanos()
    );
    let mut all = first
        .sources
        .iter()
        .map(|s| s.input.clone())
        .collect::<Vec<_>>();
    all.extend(second.sources.iter().map(|s| s.input.clone()));
    assert_eq!(
        all, expected,
        "bounded cursor page must preserve exact opaque order/no duplicate or lost source"
    );
    let (_, sibling_token, sibling_epoch, _) =
        registered_session(&pool, &base, tenant, sibling).await;
    assert!(matches!(
        capture(&state, sibling, &sibling_token, sibling_epoch, Some(cursor)).await,
        Err(claim::Error::CursorScope)
    ));
    let response = client
        .put(format!("{base}/v1/messages/refusals/*"))
        .header(crate::PRINCIPAL_HEADER, recipient)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 201);
    assert!(page(
        capture(&state, recipient, &token, epoch, None)
            .await
            .unwrap()
    )
    .sources
    .is_empty());
    let response = client
        .delete(format!("{base}/v1/messages/refusals/*"))
        .header(crate::PRINCIPAL_HEADER, recipient)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let before = effect_counts(&pool, tenant).await;
    assert_eq!(before, (1, 0, 1));

    let fresh = channel.handshake(&handshake(recipient)).await.unwrap();
    let expiry:time::OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '3 seconds' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&grant.grant_id).fetch_one(&pool).await.unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    sqlx::query("LOCK TABLE role_messages IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *holder)
        .await
        .unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let job = {
        let (state, node, token) = (
            state.clone(),
            recipient.to_owned(),
            fresh.fencing_token.clone(),
        );
        let epoch = fresh.lease_epoch;
        tokio::spawn(async move { capture(&state, &node, &token, epoch, None).await })
    };
    let waiter = blocked(&pool, pid, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(expiry, "expires_at").unwrap(),
    )
    .await;
    let still_live:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM enrollment_boundaries b JOIN node_leases l ON l.node_id=$2 WHERE b.boundary_id=$1 AND b.status='active' AND b.permitted_actions ? 'message_handle' AND b.expires_at>clock_timestamp() AND l.lease_expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM node_certificates c WHERE c.node_id=l.node_id AND c.revoked_at IS NULL AND c.expires_at>clock_timestamp()))")
        .bind(boundary).bind(recipient).fetch_one(&pool).await.unwrap();
    assert!(still_live);
    holder.commit().await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(8), job)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let Outcome::Denied { record_id, .. } = result else {
        panic!("H expired across actual source query wait, no metadata may escape: {result:?}")
    };
    let at:time::OffsetDateTime=sqlx::query_scalar("SELECT decided_at FROM authorization_records WHERE tenant_id=$1 AND record_id=$2 AND decision='denied' AND action='message_handle'")
        .bind(tenant).bind(record_id).fetch_one(&pool).await.unwrap();
    assert!(at >= expiry);
    let after = effect_counts(&pool, tenant).await;
    assert_eq!(
        after, before,
        "metadata capture does not create command/receipt or ACK work"
    );
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    println!("mailbox source capture witness: actual signed own Role, no-H refusal, exact opaque ordered supported role-source metadata/root hints and lease window; human/invitation/admitted/ACK/expiry/retirement/refusal/foreign scope excluded;64+sentinel and scoped cursor complete, no lower row locks/claim/BODY/owner; actual source wait holder={pid} waiter={waiter} crosses H expiry, fresh denial/no data while parent/session/cert stay live; setup command/ACK counts unchanged");
}
