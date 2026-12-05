//! Signed current-caller checks; no provider or production channel9 is enabled.
use super::factory_replay::unchanged;
use super::offer_reader::Session;
use super::transport_receipt::{block_accounting, held, offer, policy, wait_accounting};
use super::*;
use crate::mailbox::{
    claim::Error,
    settlement::preproducer::{self, Outcome},
};
use reasonbraid_core::{
    AuthorityGrant, GrantAction, GrantStatus, GrantSubject, MailboxCommandId, MailboxNoReplyReason,
    RiskClass, TargetSelector, UtcTimestamp,
};

async fn check(session: &Session, command: MailboxCommandId) -> Result<Outcome, Error> {
    preproducer::check(
        &session.state,
        &session.node,
        &session.token,
        session.epoch,
        command,
    )
    .await
}

async fn status(pool: &PgPool, grant: &str, status: &str) {
    assert_eq!(
        sqlx::query("UPDATE authority_grants SET status=$2 WHERE grant_id=$1")
            .bind(grant)
            .bind(status)
            .execute(pool)
            .await
            .unwrap()
            .rows_affected(),
        1
    );
}

#[tokio::test]
async fn current_preproducer_check_requires_both_own_actions_after_original_waits() {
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
        json!({"kind":"human","name":"preproducer-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let owner = human["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"preproducer-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let sender = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"preproducer-sender","tenant_id":tenant}),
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
    sqlx::query("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '15 minutes' WHERE node_id=$1")
        .bind(role).execute(&pool).await.unwrap();
    // Enrollment may already grant Send. Remove ALL role grants here, then add
    // exact independent H and S grants so missing-action controls are real.
    sqlx::query("UPDATE authority_grants SET status='revoked' WHERE tenant_id=$1 AND subject_kind='role' AND subject_id=$2")
        .bind(tenant).bind(role).execute(&pool).await.unwrap();
    let boundary:String=sqlx::query_scalar("UPDATE enrollment_boundaries SET permitted_actions=permitted_actions || jsonb_build_array('message_handle') WHERE tenant_id=$1 AND status='active' RETURNING boundary_id")
        .bind(tenant).fetch_one(&pool).await.unwrap();
    let grant = AuthorityGrant {
        grant_id: format!("preproducer-h-{role}"),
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
    let until: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '15 minutes'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let until = crate::db::decode_utc_timestamp(until, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, None, until).await;
    // Existing claim H-only semantics remain DATA; this does not start work.
    let first = offer(&session, &client, &base, sender, "preproducer-original").await;
    let before = unchanged(&pool, tenant).await;
    let hold = held(&pool, tenant).await;
    assert!(matches!(
        check(&session, first.command_id).await.unwrap(),
        Outcome::Denied {
            action: GrantAction::MessageSend,
            ..
        }
    ));
    let mut send_grant = grant.clone();
    send_grant.grant_id = format!("preproducer-s-{role}");
    send_grant.actions = vec![GrantAction::MessageSend];
    crate::authority::create_grant(&pool, &send_grant)
        .await
        .unwrap();
    let Outcome::Checked(checked) = check(&session, first.command_id).await.unwrap() else {
        panic!("current H+S must pass");
    };
    assert_eq!(checked.command_id, first.command_id);
    assert_eq!(checked.tenant_id.to_string(), tenant);
    assert_eq!(checked.recipient_role.to_string(), role);
    assert_eq!(checked.node_id, role);
    assert_eq!(checked.lease_epoch, epoch);
    assert!(checked.checked_at >= first.decided_at);
    assert_ne!(checked.handle_authz_ref, checked.send_authz_ref);
    let stamps: Vec<(String, time::OffsetDateTime)> = sqlx::query_as(
        "SELECT action, decided_at FROM authorization_records
         WHERE tenant_id = $1 AND record_id IN ($2, $3) ORDER BY action",
    )
    .bind(tenant)
    .bind(checked.handle_authz_ref.to_string())
    .bind(checked.send_authz_ref.to_string())
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(stamps.len(), 2);
    assert_eq!(stamps[0].0, "message_handle");
    assert_eq!(stamps[1].0, "message_send");
    for (_, decided_at) in stamps {
        assert_eq!(
            decided_at.unix_timestamp_nanos(),
            checked.checked_at.unix_nanoseconds()
        );
    }
    assert!(
        matches!(
            check(&session, first.command_id).await.unwrap(),
            Outcome::Checked(_)
        ),
        "recheck is a new observation, no extra attempt"
    );
    for (selected, action) in [
        (&grant, GrantAction::MessageHandle),
        (&send_grant, GrantAction::MessageSend),
    ] {
        status(&pool, &selected.grant_id, "revoked").await;
        assert!(
            matches!(check(&session, first.command_id).await.unwrap(), Outcome::Denied { action: denied, .. } if denied==action)
        );
        status(&pool, &selected.grant_id, "active").await;
    }
    assert!(matches!(
        check(&session, MailboxCommandId::new()).await.unwrap(),
        Outcome::NotFound
    ));
    assert!(matches!(
        preproducer::check(
            &session.state,
            role,
            "wrong-credential",
            epoch,
            first.command_id
        )
        .await,
        Err(Error::Caller(_))
    ));
    assert_eq!(unchanged(&pool, tenant).await, before);
    assert_eq!(held(&pool, tenant).await, hold);

    // An unchanged actual accounting lock forces the post-wait authorization
    // instant to cross Send expiry. The shared tenant guard prevents revocation
    // writes during this transaction; time-based expiry still must be observed.
    let send_until:time::OffsetDateTime=sqlx::query_scalar("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '1 second' WHERE grant_id=$1 RETURNING expires_at")
        .bind(&send_grant.grant_id).fetch_one(&pool).await.unwrap();
    let (blocker, holder) = block_accounting(&pool, tenant, first.command_id).await;
    let waiting = session.clone();
    let command = first.command_id;
    let job = tokio::spawn(async move { check(&waiting, command).await });
    let send_waiter = wait_accounting(&pool, holder, &job).await;
    let send_holder = holder;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(send_until, "expires_at").unwrap(),
    )
    .await;
    blocker.commit().await.unwrap();
    assert!(matches!(
        job.await.unwrap().unwrap(),
        Outcome::Denied {
            action: GrantAction::MessageSend,
            ..
        }
    ));
    sqlx::query("UPDATE authority_grants SET expires_at=clock_timestamp()+interval '20 minutes' WHERE grant_id=$1")
        .bind(&send_grant.grant_id).execute(&pool).await.unwrap();
    assert_eq!(unchanged(&pool, tenant).await, before);

    // Freeze an actual new original's short immutable window using its policy.
    let short: time::OffsetDateTime =
        sqlx::query_scalar("SELECT clock_timestamp()+interval '2 seconds'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let short = crate::db::decode_utc_timestamp(short, "expires_at").unwrap();
    policy(&client, &base, tenant, role, owner, Some(1), short).await;
    let short_offer = offer(&session, &client, &base, sender, "preproducer-short").await;
    let snapshot = unchanged(&pool, tenant).await;
    let (blocker, holder) = block_accounting(&pool, tenant, short_offer.command_id).await;
    let waiting = session.clone();
    let job = tokio::spawn(async move { check(&waiting, short_offer.command_id).await });
    let _ = wait_accounting(&pool, holder, &job).await;
    expired(&pool, short).await;
    blocker.commit().await.unwrap();
    assert_eq!(job.await.unwrap().unwrap(), Outcome::WindowClosed);
    assert_eq!(unchanged(&pool, tenant).await, snapshot);
    // Wider current policy never renews the original captured version/window.
    policy(&client, &base, tenant, role, owner, Some(2), until).await;
    assert_eq!(
        check(&session, short_offer.command_id).await.unwrap(),
        Outcome::WindowClosed
    );
    assert_eq!(
        check(&session, first.command_id).await.unwrap(),
        Outcome::Ineligible(MailboxNoReplyReason::PolicyChanged)
    );

    let last = offer(&session, &client, &base, sender, "preproducer-lease").await;
    let lease_until:time::OffsetDateTime=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '1 second' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let snapshot = unchanged(&pool, tenant).await;
    let (blocker, holder) = block_accounting(&pool, tenant, last.command_id).await;
    let waiting = session.clone();
    let job = tokio::spawn(async move { check(&waiting, last.command_id).await });
    let _ = wait_accounting(&pool, holder, &job).await;
    expired(
        &pool,
        crate::db::decode_utc_timestamp(lease_until, "lease_expires_at").unwrap(),
    )
    .await;
    blocker.commit().await.unwrap();
    assert!(matches!(job.await.unwrap(), Err(Error::Caller(_))));
    assert_eq!(unchanged(&pool, tenant).await, snapshot);
    println!("preproducer witness: exact signed caller H+S metadata; missing/revoked actions and wrong credential refuse; actual accounting wait {send_holder}->{send_waiter} crosses Send expiry; immutable window and lease expiry after unchanged waits refuse; no domain, quota, reservation or ACK mutation; no provider/owner/channel9 qualification");
    drop(channel);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    pool.close().await;
}
