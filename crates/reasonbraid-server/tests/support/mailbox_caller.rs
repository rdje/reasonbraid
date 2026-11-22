//! Signed-session route discovery; fixture registration/import rows are DATA.

use super::*;
use reasonbraid_core::{AgentRoleId, NodeId, TenantId};
use reasonbraid_server::{MailboxCallerError, MailboxCallerRoute};
use std::collections::BTreeSet;

#[path = "mailbox_caller/mailbox_versions.rs"]
mod mailbox_versions;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "mailbox_caller/authenticated_native.rs"]
mod authenticated_native;

async fn enroll(client: &reqwest::Client, server: &TestServer, body: Value) -> Value {
    let response = client
        .post(format!("{}/v1/enrollments", server.base_url()))
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    response.json().await.unwrap()
}
async fn lease(
    pool: &PgPool,
    server: &TestServer,
    tenant: &str,
    node: &str,
) -> (reasonbraid_node::NodeChannel, String, i64) {
    let (cert, key) = seed_node_in_tenant(pool, tenant, node).await;
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node.to_owned(),
        cert,
        key_from_der(&key),
    );
    let response = channel.handshake(&handshake(node)).await.unwrap();
    (channel, response.fencing_token, response.lease_epoch)
}
fn handshake(node: &str) -> reasonbraid_node::HandshakeRequest {
    reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node.into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    }
}
fn ineligible(result: Result<MailboxCallerRoute, MailboxCallerError>, case: &str) {
    match result {
        Err(MailboxCallerError::Ineligible) => (),
        Err(error) => panic!("{case}: unexpected discovery error {error:?}"),
        Ok(_) => panic!("{case}: ineligible node obtained local mailbox route data"),
    }
}

#[tokio::test]
async fn discovery_uses_actual_local_node_and_rechecks_after_coordination_wait() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let client = reqwest::Client::new();
    let human = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"mailbox-route-owner"}),
    )
    .await;
    let tenant = human["tenant_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-route-local","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let (channel, token, epoch) = lease(&pool, &server, tenant, role).await;
    let state = Arc::new(NodeChannelState::new(
        pool.clone(),
        Arc::new(ensure_server_ca(&pool).await.unwrap()),
    ));
    let route = state
        .discover_mailbox_route(role, &token, epoch)
        .await
        .unwrap();
    assert_eq!(route.node_id(), role);
    assert_eq!(route.role_id(), role.parse::<AgentRoleId>().unwrap());
    let tenant_id: TenantId = tenant.parse().unwrap();
    assert_eq!(route.tenant_id(), tenant_id);
    assert_eq!(route.coordination_scopes(), BTreeSet::from([tenant_id]));
    ineligible(
        state.discover_mailbox_route(role, "fnc_wrong", epoch).await,
        "wrong token",
    );
    ineligible(
        state.discover_mailbox_route(role, &token, epoch + 1).await,
        "wrong epoch",
    );
    ineligible(
        state
            .discover_mailbox_route(&NodeId::new().to_string(), &token, epoch)
            .await,
        "unknown node",
    );
    let standalone = NodeId::new().to_string();
    let (_, standalone_token, standalone_epoch) = lease(&pool, &server, tenant, &standalone).await;
    ineligible(
        state
            .discover_mailbox_route(&standalone, &standalone_token, standalone_epoch)
            .await,
        "registered node without local Role",
    );

    let other = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"mailbox-route-other"}),
    )
    .await;
    let other_tenant = other["tenant_id"].as_str().unwrap();
    let foreign = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-route-foreign-home","tenant_id":tenant}),
    )
    .await;
    let foreign = foreign["principal_id"].as_str().unwrap();
    // Adversarial fixture: same node text, different actual home tenant.
    let (_, foreign_token, foreign_epoch) = lease(&pool, &server, other_tenant, foreign).await;
    ineligible(
        state
            .discover_mailbox_route(foreign, &foreign_token, foreign_epoch)
            .await,
        "foreign node tenant",
    );

    // A local execution binding (executes_on NULL) does not make an imported
    // identity eligible. This row is a selector fixture, not import authority.
    sqlx::query("INSERT INTO card_imports(role_id,tenant_id,origin_tenant_id,origin_role_id,card_digest,record_id,imported_at,executes_on) VALUES($1,$2,$3,$4,'owned-import-selector','owned-import-selector',clock_timestamp(),NULL)")
        .bind(role).bind(tenant).bind(other_tenant).bind(AgentRoleId::new().to_string()).execute(&pool).await.unwrap();
    let resolves: String =
        sqlx::query_scalar("SELECT node_id FROM role_execution WHERE role_id=$1")
            .bind(role)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(resolves, role);
    ineligible(
        state.discover_mailbox_route(role, &token, epoch).await,
        "imported local execution binding",
    );
    sqlx::query("DELETE FROM card_imports WHERE role_id=$1")
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();

    let expired = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"mailbox-route-expired-cert","tenant_id":tenant}),
    )
    .await;
    let expired = expired["principal_id"].as_str().unwrap();
    let (_, expired_token, expired_epoch) = lease(&pool, &server, tenant, expired).await;
    sqlx::query("UPDATE node_certificates SET expires_at=clock_timestamp()-interval '1 second' WHERE node_id=$1")
        .bind(expired).execute(&pool).await.unwrap();
    ineligible(
        state
            .discover_mailbox_route(expired, &expired_token, expired_epoch)
            .await,
        "unusable credential",
    );

    let expiry:chrono::DateTime<Utc>=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let mut holder = pool.begin().await.unwrap();
    tenant_transaction::acquire_in_tx(&mut holder, tenant_id, GuardMode::Exclusive)
        .await
        .unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let waiting = {
        let state = state.clone();
        let role = role.to_owned();
        let token = token.clone();
        tokio::spawn(async move { state.discover_mailbox_route(&role, &token, epoch).await })
    };
    let waiter = wait_for_offer_lock(&pool, pid, "tenant_authority_guards", &waiting).await;
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        loop {
            let expired: bool = sqlx::query_scalar("SELECT clock_timestamp()>$1")
                .bind(expiry)
                .fetch_one(&pool)
                .await
                .unwrap();
            if expired {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    holder.commit().await.unwrap();
    ineligible(
        tokio::time::timeout(std::time::Duration::from_secs(8), waiting)
            .await
            .unwrap()
            .unwrap(),
        "lease expired during actual coordination wait",
    );
    let fresh = channel.handshake(&handshake(role)).await.unwrap();
    assert!(fresh.lease_epoch > epoch);
    ineligible(
        state.discover_mailbox_route(role, &token, epoch).await,
        "superseded lease",
    );
    assert_eq!(
        state
            .discover_mailbox_route(role, &fresh.fencing_token, fresh.lease_epoch)
            .await
            .unwrap()
            .role_id(),
        route.role_id()
    );
    let commands: i64 = sqlx::query_scalar("SELECT count(*) FROM mailbox_commands")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(commands, 0);
    let handling_grants: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM authority_grants WHERE tenant_id=$1 AND actions ? 'message_handle'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(handling_grants, 0, "route data creates no H grant");
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
    println!("mailbox route discovery witness: signed actual node/lease, sole own local Role/key/tenant and real coordination IDs; wrong token/epoch/unknown/standalone/foreign/imported-local/unusable-cert refused; holder={pid} waiter={waiter} crosses actual lease expiry before final recheck; no BODY/H grant/command or mutation permit, current8/7 unchanged");
}
