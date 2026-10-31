//! Actual lease-row contention with no concurrent row update.

use super::*;
use axum::http::StatusCode;

#[tokio::test]
async fn live_verification_samples_time_after_actual_lease_row_wait() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let node = reasonbraid_core::NodeId::new().to_string();
    let (cert, key) = seed_node(&pool, &node).await;
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let state = Arc::new(NodeChannelState::new(pool.clone(), ca));
    let server = TestServer::start(&pool).await;
    let channel = reasonbraid_node::NodeChannel::new(
        server.base_url(),
        node.clone(),
        cert,
        key_from_der(&key),
    );
    let request = reasonbraid_node::HandshakeRequest {
        channel_version: reasonbraid_node::CHANNEL_VERSION,
        node_id: node.clone(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    };
    let first = channel.handshake(&request).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    state
        .verify_fencing_in_tx(&mut tx, &node, &first.fencing_token, first.lease_epoch)
        .await
        .unwrap();
    for (token, epoch) in [
        ("fnc_wrong", first.lease_epoch),
        (first.fencing_token.as_str(), first.lease_epoch + 1),
    ] {
        let error = state
            .verify_fencing_in_tx(&mut tx, &node, token, epoch)
            .await
            .unwrap_err();
        assert_eq!(error.status, StatusCode::UNAUTHORIZED);
        assert!(error.message.contains("fencing token was refused"));
    }
    tx.rollback().await.unwrap();

    // Deliberately shorten this owned issued lease, committing BEFORE either
    // racer starts. The holder below does no UPDATE and creates no new tuple.
    let expiry:chrono::DateTime<Utc>=sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '8 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(&node).fetch_one(&pool).await.unwrap();
    let original_name: String = sqlx::query_scalar(
        "SELECT h.name FROM hosts h JOIN nodes n USING(host_id) WHERE n.node_id=$1",
    )
    .bind(&node)
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut holder = pool.begin().await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let xmin: String =
        sqlx::query_scalar("SELECT xmin::text FROM node_leases WHERE node_id=$1 FOR UPDATE")
            .bind(&node)
            .fetch_one(&mut *holder)
            .await
            .unwrap();
    let worker = {
        let state = state.clone();
        let pool = pool.clone();
        let node = node.clone();
        let token = first.fencing_token.clone();
        let epoch = first.lease_epoch;
        tokio::spawn(async move {
            let mut tx = pool.begin().await.unwrap();
            sqlx::query("UPDATE hosts SET name=name||'-provisional' WHERE host_id=(SELECT host_id FROM nodes WHERE node_id=$1)")
                .bind(&node).execute(&mut *tx).await.unwrap();
            let result = state
                .verify_fencing_in_tx(&mut tx, &node, &token, epoch)
                .await;
            // Even a failing baseline keeps the fixture and earlier write safe.
            tx.rollback().await.unwrap();
            result
        })
    };
    let waiter = wait_for_offer_lock(&pool, holder_pid, "FROM node_leases", &worker).await;
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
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
    .expect("issued lease expires while the real row wait is held");
    assert!(!worker.is_finished());
    holder.commit().await.unwrap();
    let result = tokio::time::timeout(std::time::Duration::from_secs(10), worker)
        .await
        .unwrap()
        .unwrap();
    let (unchanged_xmin, still_expired): (String, bool) = sqlx::query_as(
        "SELECT xmin::text,lease_expires_at<clock_timestamp() FROM node_leases WHERE node_id=$1",
    )
    .bind(&node)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        unchanged_xmin, xmin,
        "holder did not create an updated row version"
    );
    assert!(still_expired);
    let after: String = sqlx::query_scalar(
        "SELECT h.name FROM hosts h JOIN nodes n USING(host_id) WHERE n.node_id=$1",
    )
    .bind(&node)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        after, original_name,
        "whole caller rollback removes its earlier write"
    );
    let mut tx = pool.begin().await.unwrap();
    let expired = state
        .verify_fencing_in_tx(&mut tx, &node, &first.fencing_token, first.lease_epoch)
        .await
        .unwrap_err();
    assert_eq!(expired.status, StatusCode::UNAUTHORIZED);
    assert!(expired.message.contains("lease has expired"));
    tx.rollback().await.unwrap();

    let fresh = channel.handshake(&request).await.unwrap();
    assert!(fresh.lease_epoch > first.lease_epoch);
    let mut tx = pool.begin().await.unwrap();
    assert!(state
        .verify_fencing_in_tx(&mut tx, &node, &first.fencing_token, first.lease_epoch)
        .await
        .is_err());
    state
        .verify_fencing_in_tx(&mut tx, &node, &fresh.fencing_token, fresh.lease_epoch)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
    println!("lease row wait witness: holder={holder_pid} waiter={waiter}; no row UPDATE/xmin unchanged, actual issued lease expired across lock wait; allowed={}; earlier caller write rolled back; old/new token/epoch and immediate expiry checked",result.is_ok());
    let error = result.expect_err("a lease that expired during its row wait must not be admitted");
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    assert!(error.message.contains("lease has expired"));
}
