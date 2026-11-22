//! Actual token redemption after an observed unchanged-row expiry wait.
use super::*;
use std::time::Duration;

struct OwnedServer(Option<TestServer>);

impl Drop for OwnedServer {
    fn drop(&mut self) {
        if let Some(server) = &self.0 {
            server._handle.abort();
        }
    }
}

impl OwnedServer {
    async fn finish(mut self) {
        let server = self.0.take().unwrap();
        server._handle.abort();
        assert!(server._handle.await.unwrap_err().is_cancelled());
    }
}

#[tokio::test]
async fn enrollment_refuses_a_token_that_expires_during_its_unchanged_row_wait() {
    let _guard = enroll_guard().await;
    let Some(pool) = pool().await else { return };
    let server = OwnedServer(Some(TestServer::start(&pool).await));
    let base = server.0.as_ref().unwrap().base();
    let client = reqwest::Client::new();
    let (tenant, admin) = bootstrap_admin(&client, &base).await;
    let node = reasonbraid_core::NodeId::new().to_string();
    let host = "enrollment-expiry-row-wait";
    // Use the product's legal TTL and actual issuer. No fixture UPDATE creates
    // expiry or a replacement tuple, before or during the contention.
    let token = issue_token(&client, &base, &admin, &tenant, &node, host, Some(5)).await;
    let token_id = token["token_id"].as_str().unwrap().to_owned();
    let nonce = token["nonce"].as_str().unwrap().to_owned();
    let mut holder = pool.begin().await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let xmin: String = sqlx::query_scalar(
        "SELECT xmin::text FROM node_enrollment_tokens WHERE token_id=$1 FOR UPDATE",
    )
    .bind(&token_id)
    .fetch_one(&mut *holder)
    .await
    .unwrap();
    let worker = {
        let base = base.clone();
        let client = client.clone();
        let node = node.clone();
        let token_id = token_id.clone();
        tokio::spawn(
            async move { enroll_node(&client, &base, &token_id, &node, host, &nonce).await },
        )
    };
    let waiter = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            assert!(
                !worker.is_finished(),
                "enrollment must wait on the actual token row"
            );
            let blocked: Vec<i32> = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE datname=current_database()
                 AND pid<>$1 AND $1=ANY(pg_blocking_pids(pid))
                 AND query LIKE '%FROM node_enrollment_tokens%FOR UPDATE%'",
            )
            .bind(holder_pid)
            .fetch_all(&pool)
            .await
            .unwrap();
            if let [waiter] = blocked.as_slice() {
                break *waiter;
            }
            assert!(
                blocked.len() < 2,
                "one original enrollment request required"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("observe the actual enrollment token-row wait");
    let live: bool = sqlx::query_scalar(
        "SELECT clock_timestamp()+interval '2 seconds'<expires_at
         FROM node_enrollment_tokens WHERE token_id=$1",
    )
    .bind(&token_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        live,
        "the actual request is already waiting while the token is live"
    );
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let expired: bool = sqlx::query_scalar(
                "SELECT clock_timestamp()>expires_at+interval '1 second'
                 FROM node_enrollment_tokens WHERE token_id=$1",
            )
            .bind(&token_id)
            .fetch_one(&pool)
            .await
            .unwrap();
            if expired {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the original issued token expires while the unchanged row is held");
    let held_xmin: String =
        sqlx::query_scalar("SELECT xmin::text FROM node_enrollment_tokens WHERE token_id=$1")
            .bind(&token_id)
            .fetch_one(&mut *holder)
            .await
            .unwrap();
    assert_eq!(held_xmin, xmin, "holder created no replacement tuple");
    assert!(!worker.is_finished());
    holder.commit().await.unwrap();
    let (status, reply) = tokio::time::timeout(Duration::from_secs(10), worker)
        .await
        .unwrap()
        .unwrap();
    let effects: Value = sqlx::query_scalar(
        "SELECT jsonb_build_object(
          'node',(SELECT count(*) FROM nodes WHERE node_id=$1),
          'host',(SELECT count(*) FROM hosts WHERE tenant_id=$2 AND name=$3),
          'key',(SELECT count(*) FROM node_keys WHERE node_id=$1),
          'certificate',(SELECT count(*) FROM node_certificates WHERE node_id=$1),
          'used',(SELECT used_at IS NOT NULL FROM node_enrollment_tokens WHERE token_id=$4),
          'enrolled',(SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND token_id=$4 AND decision='enrolled'),
          'refused',(SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND token_id=$4 AND decision='refused'))",
    )
    .bind(&node)
    .bind(&tenant)
    .bind(host)
    .bind(&token_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    server.finish().await;
    // Emit only status/counts, never the fresh token, nonce or returned key.
    println!("enrollment row wait witness: holder={holder_pid} waiter={waiter}, issued legal TTL5; no holder UPDATE/xmin unchanged, observed live wait then actual database expiry; HTTP{status}, effects={effects}; original HTTP/server tasks joined");
    assert_eq!(
        status, 401,
        "a token expired during its row wait must refuse"
    );
    assert_eq!(reply["code"], "unauthorized");
    assert!(reply["message"]
        .as_str()
        .unwrap()
        .contains("the token has expired"));
    assert_eq!(
        effects,
        json!({"node":0,"host":0,"key":0,"certificate":0,"used":false,"enrolled":0,"refused":1})
    );
    let reason: String = sqlx::query_scalar(
        "SELECT reason FROM node_enroll_audit WHERE node_id=$1 AND token_id=$2 AND decision='refused'",
    )
    .bind(&node)
    .bind(&token_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(reason, "the token has expired");
}
