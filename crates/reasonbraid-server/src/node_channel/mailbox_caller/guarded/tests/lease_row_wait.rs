//! The actual guarded caller, not a copied lease query or cached route permit.
use super::*;

struct Server(Option<tokio::task::JoinHandle<()>>);
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}
impl Server {
    async fn finish(mut self) {
        let task = self.0.take().unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
    }
}

async fn probe(
    state: &NodeChannelState,
    node: &str,
    token: &str,
    epoch: i64,
    host: String,
    called: Arc<AtomicBool>,
) -> Result<(), ControlError> {
    state
        .with_mailbox_caller(node, token, epoch, move |mut caller| {
            Box::pin(async move {
                called.store(true, Ordering::SeqCst);
                let tenant = caller.route().tenant_id();
                sqlx::query(
                    "UPDATE hosts SET name=name||'-lease-probe' WHERE host_id=$1 AND tenant_id=$2",
                )
                .bind(host)
                .bind(tenant.to_string())
                .execute(&mut **caller.transaction()?)
                .await?;
                Ok(())
            })
        })
        .await
}

#[tokio::test]
async fn actual_mailbox_caller_samples_time_after_unchanged_lease_row_wait() {
    let Some(pool) = pg_test_support::pool().await else {
        return;
    };
    sqlx::migrate!("../../migrations").run(&pool).await.unwrap();
    let ca = Arc::new(ensure_server_ca(&pool).await.unwrap());
    let state = Arc::new(NodeChannelState::new(pool.clone(), ca.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = crate::api_router(pool.clone()).merge(crate::node_router(pool.clone(), ca));
    let server = Server(Some(tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap()
    })));
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &base,
        json!({"kind":"human","name":"lease-wait-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &base,
        json!({"kind":"role","name":"lease-wait-role","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let (channel, token, epoch, host) = registered_session(&pool, &base, tenant, role).await;
    let called = Arc::new(AtomicBool::new(false));
    for (token, epoch) in [("wrong-token", epoch), (token.as_str(), epoch + 1)] {
        ineligible(
            probe(&state, role, token, epoch, host.clone(), called.clone()).await,
            "wrong credential",
        );
        assert!(!called.load(Ordering::SeqCst));
    }
    probe(&state, role, &token, epoch, host.clone(), called.clone())
        .await
        .unwrap();
    assert!(called.load(Ordering::SeqCst));
    called.store(false, Ordering::SeqCst);
    let baseline = name(&pool, &host).await;

    // Commit the fixture's shorter issued lease BEFORE either racer starts.
    // The holder below never updates it or creates a replacement tuple.
    // Expiry must cross inside the caller's existing five-second lock ceiling.
    let until: time::OffsetDateTime = sqlx::query_scalar("UPDATE node_leases SET lease_expires_at=clock_timestamp()+interval '3 seconds' WHERE node_id=$1 RETURNING lease_expires_at")
        .bind(role).fetch_one(&pool).await.unwrap();
    let mut holder = crate::db::begin(&pool).await.unwrap();
    let holder_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    let xmin: String =
        sqlx::query_scalar("SELECT xmin::text FROM node_leases WHERE node_id=$1 FOR UPDATE")
            .bind(role)
            .fetch_one(&mut *holder)
            .await
            .unwrap();
    let job = {
        let (state, role, token, host, called) = (
            state.clone(),
            role.to_owned(),
            token.clone(),
            host.clone(),
            called.clone(),
        );
        tokio::spawn(async move { probe(&state, &role, &token, epoch, host, called).await })
    };
    let waiter = tokio::time::timeout(Duration::from_secs(4), async {
        loop {
            if job.is_finished() { break None; }
            let blocked: Vec<i32> = sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND pid<>$1 AND $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%FROM node_leases%FOR UPDATE%'")
                .bind(holder_pid).fetch_all(&pool).await.unwrap();
            if let [pid] = blocked.as_slice() { break Some(*pid); }
            assert!(blocked.len() < 2, "one original guarded caller required");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("observe the actual mailbox caller lease-row wait");
    let waiter = match waiter {
        Some(waiter) => waiter,
        None => {
            holder.rollback().await.unwrap();
            let result = job.await.unwrap();
            panic!("caller finished before its lease-row wait: {result:?}");
        }
    };
    let live: bool = sqlx::query_scalar("SELECT clock_timestamp()+interval '1 second'<$1")
        .bind(until)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        live,
        "actual row wait begins while the issued lease is live"
    );
    assert!(!called.load(Ordering::SeqCst));
    expired(
        &pool,
        crate::db::decode_utc_timestamp(until, "lease_expires_at").unwrap(),
    )
    .await;
    let held_xmin: String =
        sqlx::query_scalar("SELECT xmin::text FROM node_leases WHERE node_id=$1")
            .bind(role)
            .fetch_one(&mut *holder)
            .await
            .unwrap();
    assert_eq!(held_xmin, xmin, "holder performed no UPDATE");
    let finished_while_held = job.is_finished();
    holder.commit().await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(5), job)
        .await
        .unwrap()
        .unwrap();
    assert!(
        !finished_while_held,
        "caller finished before row release: {result:?}"
    );
    ineligible(result, "lease expired during the actual unchanged-row wait");
    assert!(
        !called.load(Ordering::SeqCst),
        "expired caller never enters its callback"
    );
    assert_eq!(name(&pool, &host).await, baseline);
    let after_xmin: String =
        sqlx::query_scalar("SELECT xmin::text FROM node_leases WHERE node_id=$1")
            .bind(role)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        after_xmin, xmin,
        "refusal neither renewed nor rewrote the lease"
    );
    let commands: i64 =
        sqlx::query_scalar("SELECT count(*) FROM mailbox_commands WHERE tenant_id=$1")
            .bind(tenant)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(commands, 0);

    let fresh = channel.handshake(&handshake(role)).await.unwrap();
    assert!(fresh.lease_epoch > epoch);
    ineligible(
        probe(&state, role, &token, epoch, host.clone(), called.clone()).await,
        "superseded token",
    );
    assert!(!called.load(Ordering::SeqCst));
    probe(
        &state,
        role,
        &fresh.fencing_token,
        fresh.lease_epoch,
        host.clone(),
        called.clone(),
    )
    .await
    .unwrap();
    assert!(called.load(Ordering::SeqCst));
    assert_eq!(name(&pool, &host).await, format!("{baseline}-lease-probe"));
    drop(channel);
    server.finish().await;
    println!("mailbox caller lease witness: actual signed9 own Role/normal guarded runner, live callback commits; holder={holder_pid} waiter={waiter}, live observed lease-row wait crosses expiry without holder UPDATE/xmin change; expired actual caller refuses before callback, no host/command mutation or renewal; fresh signed handshake admits only new token/epoch; server and original caller joined. Explicit registration fixtures, no action permission or host/provider qualification");
}
