//! Integration tests for the WP2 atomic transaction (`.2.1`).
//!
//! These are the only place the acceptance is proven: they need a live PostgreSQL. Run
//! them with `scripts/run_pg_tests.sh` locally, or the `pg-tests` CI job. Without
//! `DATABASE_URL` they skip, so `make check` / `cargo test --all` stay green offline.

#[path = "support/mod.rs"]
mod pg_test_support;

use reasonbraid_server::{apply_command, ApplyError, Command};
use serde_json::Value;
use sqlx::PgPool;

async fn pool() -> Option<PgPool> {
    let pool = pg_test_support::pool().await?;
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("apply migrations");
    Some(pool)
}

fn cmd(tag: &str, hash: &str, event_id: &str) -> Command {
    Command {
        tenant_id: format!("ten_{tag}"),
        aggregate_type: "thread".to_string(),
        aggregate_id: format!("thr_{tag}"),
        idempotency_key: format!("key_{tag}"),
        request_hash: hash.to_string(),
        event_id: event_id.to_string(),
        event_type: "thread.created".to_string(),
        body: serde_json::json!({ "tag": tag }),
        next_state: serde_json::json!({ "status": "open", "tag": tag }),
        result: serde_json::json!({ "tag": tag, "event_id": event_id }),
    }
}

/// Acceptance 1: a successful response corresponds to committed durable state. Read back
/// all four tables from a *separate* connection after the commit.
#[tokio::test]
async fn successful_response_implies_committed_durable_state() {
    let Some(pool) = pool().await else { return };
    let c = cmd("ac1", "h1", "evt_ac1_1");
    let outcome = apply_command(&pool, &c).await.expect("apply succeeds");
    assert!(!outcome.replayed);

    let mut conn = pool.acquire().await.expect("second connection");

    let (n_events,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM event_log WHERE tenant_id = $1 AND aggregate_id = $2")
            .bind(&c.tenant_id)
            .bind(&c.aggregate_id)
            .fetch_one(&mut *conn)
            .await
            .expect("count events");
    assert_eq!(n_events, 1, "exactly one event committed");

    let (version,): (i64,) = sqlx::query_as(
        "SELECT aggregate_version FROM aggregate_state WHERE tenant_id = $1 AND aggregate_id = $2",
    )
    .bind(&c.tenant_id)
    .bind(&c.aggregate_id)
    .fetch_one(&mut *conn)
    .await
    .expect("read state");
    assert_eq!(version, 1);

    let (result,): (Value,) = sqlx::query_as(
        "SELECT response_result FROM idempotency WHERE tenant_id = $1 AND idempotency_key = $2",
    )
    .bind(&c.tenant_id)
    .bind(&c.idempotency_key)
    .fetch_one(&mut *conn)
    .await
    .expect("read idempotency");
    assert_eq!(result, c.result);

    let (n_outbox,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM outbox WHERE tenant_id = $1 AND event_id = $2")
            .bind(&c.tenant_id)
            .bind(&c.event_id)
            .fetch_one(&mut *conn)
            .await
            .expect("count outbox");
    assert_eq!(n_outbox, 1, "exactly one outbox item committed");
}

/// Acceptance 2: resubmission with the same key and hash returns the ORIGINAL result and
/// writes nothing new.
#[tokio::test]
async fn same_key_and_hash_returns_original_result() {
    let Some(pool) = pool().await else { return };
    let c = cmd("ac2", "h", "evt_ac2_1");
    let first = apply_command(&pool, &c).await.expect("first apply");
    assert!(!first.replayed);

    let replay = apply_command(&pool, &c).await.expect("replay");
    assert!(replay.replayed);
    assert_eq!(
        replay.result, first.result,
        "original result returned verbatim"
    );

    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM event_log WHERE tenant_id = $1")
        .bind(&c.tenant_id)
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(n, 1, "no second event");
}

/// Acceptance 3: resubmission with the same key but a DIFFERENT hash is a conflict.
#[tokio::test]
async fn different_hash_is_conflict() {
    let Some(pool) = pool().await else { return };
    let first = apply_command(&pool, &cmd("ac3", "h1", "evt_ac3_1"))
        .await
        .expect("first");
    assert!(!first.replayed);

    let conflict = apply_command(&pool, &cmd("ac3", "h2", "evt_ac3_2")).await;
    assert!(
        matches!(conflict, Err(ApplyError::IdempotencyConflict { .. })),
        "expected IdempotencyConflict, got {conflict:?}"
    );

    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM event_log WHERE tenant_id = 'ten_ac3'")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(n, 1, "conflict wrote no event");
}

/// Acceptance 4: transport redelivery produces exactly one domain effect. The first
/// response is "lost" (commit happened, outcome dropped); the redelivered command replays.
#[tokio::test]
async fn transport_redelivery_produces_one_domain_effect() {
    let Some(pool) = pool().await else { return };
    let c = cmd("ac4", "h", "evt_ac4_1");
    apply_command(&pool, &c)
        .await
        .expect("first (response 'lost')");

    let replay = apply_command(&pool, &c).await.expect("redelivery");
    assert!(replay.replayed);

    let (n_events,): (i64,) = sqlx::query_as("SELECT count(*) FROM event_log WHERE tenant_id = $1")
        .bind(&c.tenant_id)
        .fetch_one(&pool)
        .await
        .expect("count events");
    let (n_outbox,): (i64,) = sqlx::query_as("SELECT count(*) FROM outbox WHERE tenant_id = $1")
        .bind(&c.tenant_id)
        .fetch_one(&pool)
        .await
        .expect("count outbox");
    assert_eq!(n_events, 1, "redelivery produced exactly one event");
    assert_eq!(n_outbox, 1, "redelivery produced exactly one outbox item");
}

/// Kill point "before commit": a failure mid-transaction rolls back ALL four writes —
/// including the idempotency claim made in step 1.
#[tokio::test]
async fn failure_before_commit_rolls_back_all_four_writes() {
    let Some(pool) = pool().await else { return };
    apply_command(&pool, &cmd("ac5", "h1", "evt_X"))
        .await
        .expect("first");

    // A second command uses a fresh idempotency key but reuses event_id "evt_X", so the
    // event PK violates mid-transaction — after the idempotency claim was already inserted.
    let second = Command {
        tenant_id: "ten_ac5".to_string(),
        aggregate_type: "thread".to_string(),
        aggregate_id: "thr_ac5".to_string(),
        idempotency_key: "key_ac5_second".to_string(),
        request_hash: "h2".to_string(),
        event_id: "evt_X".to_string(), // reuse → PK violation
        event_type: "thread.created".to_string(),
        body: serde_json::json!({ "tag": "ac5_second" }),
        next_state: serde_json::json!({ "status": "open" }),
        result: serde_json::json!({ "tag": "ac5_second" }),
    };
    let r = apply_command(&pool, &second).await;
    assert!(
        matches!(r, Err(ApplyError::Sql(_))),
        "expected a DB error, got {r:?}"
    );

    // The idempotency claim for the second key must have rolled back too.
    let (n_idem,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM idempotency \
         WHERE tenant_id = 'ten_ac5' AND idempotency_key = 'key_ac5_second'",
    )
    .fetch_one(&pool)
    .await
    .expect("count idempotency");
    assert_eq!(
        n_idem, 0,
        "idempotency claim rolled back with the transaction"
    );

    // State still version 1, one event, one outbox — no partial effect.
    let (version,): (i64,) = sqlx::query_as(
        "SELECT aggregate_version FROM aggregate_state \
         WHERE tenant_id = 'ten_ac5' AND aggregate_id = 'thr_ac5'",
    )
    .fetch_one(&pool)
    .await
    .expect("read state");
    assert_eq!(version, 1);

    let (n_events,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM event_log WHERE tenant_id = 'ten_ac5'")
            .fetch_one(&pool)
            .await
            .expect("count events");
    assert_eq!(n_events, 1);

    let (n_outbox,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM outbox WHERE tenant_id = 'ten_ac5'")
            .fetch_one(&pool)
            .await
            .expect("count outbox");
    assert_eq!(n_outbox, 1);
}

/// Pause one PostgreSQL backend with `SIGSTOP`, and always resume it, even when
/// the test fails while it is paused: a stopped backend would hang the cluster's
/// shutdown.
struct PausedBackend(i32);

impl PausedBackend {
    fn pause(pid: i32) -> Self {
        let status = std::process::Command::new("kill")
            .args(["-STOP", &pid.to_string()])
            .status()
            .expect("run kill");
        assert!(status.success(), "the backend {pid} can be paused");
        PausedBackend(pid)
    }
}

impl Drop for PausedBackend {
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill")
            .args(["-CONT", &self.0.to_string()])
            .status();
    }
}

/// `SIGNOFF-REPAIR.11.2.12`: a request cancelled while its `BEGIN` waits for
/// the server's acknowledgment must not hand the next request a connection that
/// is still inside that transaction. SQLx 0.8.6 counts a transaction only once
/// `BEGIN` is acknowledged, so its rollback guard sees nothing to roll back, and
/// the pool's ping on return succeeds inside a transaction block. The window is
/// one round trip; pausing the connection's own backend holds it open with no
/// seam in product code. The harm is measured, not inferred: a write the pool
/// acknowledged must survive an unrelated request's rollback on that connection.
#[tokio::test]
async fn a_begin_cancelled_before_its_acknowledgement_leaves_no_transaction_behind() {
    let Some(shared) = pool().await else { return };
    sqlx::query("CREATE TABLE IF NOT EXISTS cancelled_begin_probe (id text PRIMARY KEY)")
        .execute(&shared)
        .await
        .unwrap();
    // One connection, so every later use of the pool meets the one the
    // cancelled BEGIN left behind.
    let url = std::env::var("DATABASE_URL").expect("the live pool above read it");
    let owner = pg_test_support::Ownership::read(
        &pg_test_support::repository_root().expect("the repository root"),
        &url,
        &std::env::var("RB_TEST_CLUSTER").expect("the runner names the cluster"),
        &std::env::var("RB_TEST_OWNER").expect("the runner names the owner"),
        &std::env::var("RB_TEST_DATABASE").expect("the runner names the database"),
    )
    .expect("the runner's ownership proof");
    // The default pool pings a connection before handing it out, so a backend
    // paused before `begin` stalls ACQUISITION and no BEGIN is ever sent (the
    // first run of this test passed for exactly that reason). The window under
    // test opens after that ping, so the pool here skips it and the pause lands
    // on BEGIN itself.
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .test_before_acquire(false)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .after_connect(move |connection, _| {
            let owner = owner.clone();
            Box::pin(async move { owner.verify(connection).await })
        })
        .connect(&url)
        .await
        .unwrap();
    let backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();

    // The connection goes back to the pool through an asynchronous ping. A pause
    // before that ping is answered holds the connection OUT of the pool, and the
    // BEGIN below would then stall in acquisition instead (the second run of this
    // test passed for exactly that reason).
    for _ in 0..500 {
        if pool.num_idle() == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(pool.num_idle(), 1, "the connection is back in the pool");
    let paused = PausedBackend::pause(backend);
    let abandoned = tokio::time::timeout(
        std::time::Duration::from_millis(300),
        reasonbraid_server::db::begin(&pool),
    )
    .await;
    assert!(
        abandoned.is_err(),
        "the BEGIN is still unacknowledged when the caller gives up"
    );
    drop(paused);

    let row = format!("acknowledged-{backend}");
    sqlx::query("INSERT INTO cancelled_begin_probe (id) VALUES ($1)")
        .bind(&row)
        .execute(&pool)
        .await
        .unwrap();
    let unrelated = pool.begin().await.unwrap();
    unrelated.rollback().await.unwrap();

    let same_backend: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let survived: i64 =
        sqlx::query_scalar("SELECT count(*) FROM cancelled_begin_probe WHERE id = $1")
            .bind(&row)
            .fetch_one(&shared)
            .await
            .unwrap();
    assert_eq!(
        survived, 1,
        "a write the pool acknowledged was undone by another request's rollback \
         (backend {backend}, then {same_backend})"
    );
}
