//! Worker dispatch-gate tests (`PHASE-2.1.5.2`; ADR-008): the cached ADMISSION
//! decision the delivery carries is evaluated at the dispatch boundary — a fresh,
//! epoch-current cached allow dispatches; an expired, epoch-stale, denied, or
//! MISSING decision refuses the irreversible write (fail-closed, journaled as
//! `failed_before_dispatch`). The REFUSAL legs never contact a channel: the
//! refusal happens before any adapter or transport use, so a dummy node works.
//! The legs that DISPATCH need a schedulable node (`SIGNOFF-REPAIR.4.4.4.2.2`: an
//! unschedulable one spends nothing), so they reconcile against the stub control
//! plane first and read the delivered result from it.

mod support;

use std::time::Duration;

use reasonbraid_adapter::{AdapterCapabilities, FakeAdapter, ScriptStep, StatusLookupSpec};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::{BudgetDimensions, UtcTimestamp, CACHED_ALLOW_TTL_SECONDS};
use reasonbraid_node::{Journal, LocalBudget, Node, Worker};
use serde_json::{json, Value};
use support::control_plane::{reconciled_node, StubControlPlane};

/// A fixture directory for one test, created exclusively on the repository's own
/// volume and REMOVED when the test passes (`SIGNOFF-REPAIR.11.2.1.3.2.4`). A
/// failing test keeps its fixture, and everything in it, as the diagnostic.
fn journal_fixture(name: &str) -> Fixture {
    Fixture::create("cached-decision-tests", name).expect("the fixture directory is new")
}

/// A node whose channel base points nowhere — the refusal legs never touch it.
///
/// 🔴 The guard comes back FIRST in the tuple and that is load-bearing: a `let`
/// statement drops its bindings in reverse declaration order, and a tuple
/// pattern's bindings count left to right, so `let (_fixture, node)` drops the
/// NODE first and the fixture last. The other order would remove the directory
/// while the node still held its SQLite file open.
async fn dummy_node(name: &str) -> (Fixture, Node) {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("keypair");
    let fixture = journal_fixture(name);
    let node = Node::open(
        fixture.join("node.db"),
        "http://127.0.0.1:1",
        "nod_00000000-0000-7000-8000-000000000001".to_string(),
        vec![0x00, 0x01, 0x02],
        key,
    )
    .await
    .expect("open node");
    (fixture, node)
}

/// A node reconciled against a stub control plane, so it is `Schedulable` and may
/// dispatch. The reconcile replaces the journal's epoch map with the stub's EMPTY
/// one, so a control sets its epochs and server time AFTER this returns. The
/// bindings drop right to left: the node, then its fixture, then the stub.
async fn schedulable_node(name: &str) -> (StubControlPlane, Fixture, Node) {
    let stub = StubControlPlane::start().await;
    let fixture = journal_fixture(name);
    let node = reconciled_node(&stub, &fixture.join("node.db")).await;
    (stub, fixture, node)
}

fn completing_adapter() -> FakeAdapter {
    FakeAdapter::new(
        vec![
            ScriptStep::EmitChunk {
                chunk: "done".to_string(),
            },
            ScriptStep::Complete { usage: None },
        ],
        StatusLookupSpec::Unsupported,
        AdapterCapabilities {
            streaming: false,
            cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
        },
    )
}

fn earliest_date() -> UtcTimestamp {
    "-262143-01-01T00:00:00Z".parse().unwrap()
}

fn latest_ordinary_date() -> UtcTimestamp {
    "+262142-12-31T23:59:59.999999999Z".parse().unwrap()
}

/// Journal one command with the given decision metadata; return its WorkItem id.
/// The receipt is NOW — the ordinary case, where the node takes the decision in
/// after the server made it.
async fn seed_command(
    journal: &Journal,
    tag: &str,
    decided_at: Option<UtcTimestamp>,
    revocation_epoch: Option<i64>,
) -> String {
    seed_command_at(
        journal,
        tag,
        decided_at,
        revocation_epoch,
        UtcTimestamp::now(),
        "1",
    )
    .await
}

/// Journal one command with an explicit RECEIPT instant (`.3.4.3`). The receipt
/// is the node's own clock. Freshness and reservation dates use the issuer's
/// clock, which skew controls set independently of the local receipt.
async fn seed_command_at(
    journal: &Journal,
    tag: &str,
    decided_at: Option<UtcTimestamp>,
    revocation_epoch: Option<i64>,
    received_at: UtcTimestamp,
    server_cursor: &str,
) -> String {
    let command_id = format!("cmd_{tag}");
    let server_now: UtcTimestamp = journal
        .clock_correction()
        .await
        .unwrap()
        .server_time_at(UtcTimestamp::now())
        .unwrap();
    let payload = json!({
        "kind": "contribute",
        "reservation": {
            "reservation_id": "res_00000000-0000-7000-8000-000000000001",
            "dimensions": { "calls": 1, "wall_clock_seconds": 60 },
            "issued_at": server_now.to_rfc3339(),
            "expires_at": server_now.checked_add_millis(600_000).unwrap().to_rfc3339(),
        },
    });
    let decided_at_s = decided_at.map(UtcTimestamp::to_rfc3339);
    journal
        .record_command(
            &reasonbraid_node::CommandInput {
                command_id: &command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: decided_at_s.as_deref(),
                revocation_epoch,
                server_cursor,
            },
            received_at,
        )
        .await
        .expect("record command");
    command_id
}

/// The latest attempt status for a command's operation, if any.
async fn latest_status(journal: &Journal, command_id: &str) -> Option<String> {
    let item = journal
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .find(|w| w.command_id == command_id)
        .expect("seeded work item");
    item.latest_attempt_status
}

/// The one work result a completed dispatch DELIVERED to the stub, naming the
/// attempt that produced it, with nothing left pending (`SIGNOFF-REPAIR.4.4.4.1`,
/// `.4.4.4.2.2`). Before `.4.4.4.1` the undeliverable result was dropped with an
/// error, and these controls accepted that loss as proof that the dispatch
/// happened; the delivered result is the proof now.
async fn delivered_result_for(
    stub: &StubControlPlane,
    journal: &Journal,
    command_id: &str,
) -> Value {
    let operation_id = journal
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .find(|w| w.command_id == command_id)
        .and_then(|w| w.operation_id)
        .expect("the dispatched item has an operation");
    let completed: Vec<String> = journal
        .attempts_for_operation(&operation_id)
        .await
        .expect("attempts")
        .into_iter()
        .filter(|a| a.status == "completed")
        .map(|a| a.attempt_id)
        .collect();
    assert_eq!(completed.len(), 1, "exactly one completed attempt");
    let delivered: Vec<Value> = stub
        .events()
        .into_iter()
        .filter(|e| e.operation_id == operation_id)
        .map(|e| e.payload)
        .collect();
    assert_eq!(
        delivered.len(),
        1,
        "the completed dispatch delivered exactly one result: {delivered:?}"
    );
    assert!(
        journal
            .pending_events()
            .await
            .expect("pending events")
            .iter()
            .all(|e| e.operation_id != operation_id),
        "a delivered result is not left pending"
    );
    let result = delivered.into_iter().next().unwrap();
    assert_eq!(result["kind"], "work_result");
    assert_eq!(result["command_id"], command_id);
    assert_eq!(
        result["attempt_id"], completed[0],
        "the result names the attempt that produced it"
    );
    result
}

#[tokio::test]
async fn an_expired_cached_allow_refuses_the_dispatch() {
    let (_fixture, node) = dummy_node("expired").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");
    let decided_at = UtcTimestamp::now()
        .checked_add_millis(-(CACHED_ALLOW_TTL_SECONDS + 10) * 1_000)
        .unwrap();
    let command_id = seed_command(node.journal(), "expired", Some(decided_at), Some(7)).await;
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );

    let items = node.journal().work_items().await.expect("work items");
    worker
        .process(&items[0])
        .await
        .expect("process refuses, no error");

    let status = latest_status(node.journal(), &command_id)
        .await
        .expect("a refusal journals an attempt");
    assert_eq!(
        status, "failed_before_dispatch",
        "an expired cached allow refuses the dispatch"
    );
}

#[tokio::test]
async fn an_epoch_bump_invalidates_a_fresh_cached_allow() {
    let (_fixture, node) = dummy_node("epoch-bump").await;
    // The cached decision was made under epoch 7; the node has since SEEN epoch 8
    // (a revocation happened after admission).
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 8)
        .await
        .expect("set epoch");
    let command_id =
        seed_command(node.journal(), "bumped", Some(UtcTimestamp::now()), Some(7)).await;
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );

    let items = node.journal().work_items().await.expect("work items");
    worker
        .process(&items[0])
        .await
        .expect("process refuses, no error");

    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("failed_before_dispatch"),
        "an epoch bump invalidates a fresh-looking cached allow"
    );
}

#[tokio::test]
async fn a_command_without_a_cached_decision_refuses_the_dispatch() {
    let (_fixture, node) = dummy_node("no-decision").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");
    // No decision metadata at all — a pre-0013 row or plain channel traffic.
    let command_id = seed_command(node.journal(), "plain", None, None).await;
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );

    let items = node.journal().work_items().await.expect("work items");
    worker
        .process(&items[0])
        .await
        .expect("process refuses, no error");

    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("failed_before_dispatch"),
        "no cached decision = no dispatch (fail-closed)"
    );
}

#[tokio::test]
async fn a_fresh_epoch_current_cached_allow_dispatches() {
    let (stub, _fixture, node) = schedulable_node("fresh").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");
    let command_id =
        seed_command(node.journal(), "fresh", Some(UtcTimestamp::now()), Some(7)).await;
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );

    let items = node.journal().work_items().await.expect("work items");
    // The dispatch proceeds through the gate; the supervisor runs the adapter,
    // the attempt COMPLETES, and its result is delivered: the completed attempt
    // and the delivered result are what prove the gate allowed the dispatch.
    worker
        .process(&items[0])
        .await
        .expect("the dispatch completes and delivers its result");
    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("completed"),
        "a fresh, epoch-current cached allow reaches the adapter and completes"
    );
    let result = delivered_result_for(&stub, node.journal(), &command_id).await;
    assert_eq!(result["content"], "done", "the result carries the content");
}

/// A work item with a reservation that the LOCAL budget refuses: the cached
/// decision allows, and the budget gate (unchanged) still refuses the dispatch.
#[tokio::test]
async fn the_budget_gate_still_runs_after_the_cached_decision_allows() {
    let (_stub, _fixture, node) = schedulable_node("budget").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");
    let command_id = "cmd_budget".to_string();
    let payload: Value = json!({
        "kind": "contribute",
        "reservation": {
            "reservation_id": "",
            "dimensions": {},
            "issued_at": UtcTimestamp::now().to_rfc3339(),
            "expires_at": UtcTimestamp::now().checked_add_millis(600_000).unwrap().to_rfc3339(),
        },
    });
    let decided_at = UtcTimestamp::now().to_rfc3339();
    node.journal()
        .record_command(
            &reasonbraid_node::CommandInput {
                command_id: &command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000002"),
                policy_digest: Some("digest-b"),
                decided_at: Some(&decided_at),
                revocation_epoch: Some(7),
                server_cursor: "1",
            },
            UtcTimestamp::now(),
        )
        .await
        .expect("record command");
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );

    let items = node.journal().work_items().await.expect("work items");
    worker
        .process(&items[0])
        .await
        .expect("budget refusal is a normal skip");

    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("failed_before_dispatch"),
        "the budget gate still refuses (the cached decision allowed, the reservation refused)"
    );
}

// ── `.3.4.3`: the two clocks ────────────────────────────────────────────────
//
// `decided_at` is the SERVER's database clock, sampled inside the authorizing
// transaction; the freshness comparison runs against the NODE's clock. The
// window therefore runs from `min(decided_at, received_at)`, so a node running
// behind the server gets one TTL of its OWN observed time rather than
// `skew + TTL`. These three legs pin the three moving parts: the clamp, the
// replay refresh that keeps it from breaking re-delivery, and the guard that
// keeps a plain redelivery from re-anchoring it.

/// A worker whose local budget never refuses — these legs measure the cached
/// decision gate, not the budget one.
fn worker_with_ample_budget(node: &Node) -> Worker<FakeAdapter> {
    Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    )
}

/// The `.2.4` replay contract, which outlived the mechanism it was written for:
/// an operator replays a command dead-lettered long ago, and the re-dispatch
/// MUST run on the strength of the FRESH decision, however old the first
/// delivery was.
///
/// ⛔ It was added by `.3.4.3` to prove its receipt-anchoring clamp had not
/// broken replay. `.3.4.3.1.2` removed that clamp, and the property this test
/// states is independent of it — so the test stays and its name changes to
/// describe what it actually proves.
#[tokio::test]
async fn a_replayed_decision_dispatches_however_old_the_first_delivery_was() {
    let (stub, _fixture, node) = schedulable_node("replay-anchor").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");
    // The original delivery: two days old, long expired on both clocks.
    let long_ago = UtcTimestamp::now()
        .checked_add_millis(-172_800_000)
        .unwrap();
    let command_id = seed_command_at(
        node.journal(),
        "replay-anchor",
        Some(long_ago),
        Some(7),
        long_ago,
        "1",
    )
    .await;

    // THE replay (`.2.4`): the same command id, a FRESH admission decision and
    // the higher cursor assigned by the server's administrative replay.
    let fresh = UtcTimestamp::now();
    seed_command_at(
        node.journal(),
        "replay-anchor",
        Some(fresh),
        Some(7),
        fresh,
        "2",
    )
    .await;

    let worker = worker_with_ample_budget(&node);
    let items = node.journal().work_items().await.expect("work items");
    // The dispatch proceeds and completes; the completed attempt and its
    // delivered result are what prove the gate ALLOWED it.
    worker
        .process(&items[0])
        .await
        .expect("the dispatch completes and delivers its result");
    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("completed"),
        "a replayed admission is fresh from ITS delivery, however old the first was"
    );
    delivered_result_for(&stub, node.journal(), &command_id).await;
}

// ── `.3.4.3.1.2`: the node evaluates server instants in the server's terms ──
//
// ⛔ Two of `.3.4.3`'s controls stood here and are SUPERSEDED, not dropped:
// `a_decision_dated_in_the_nodes_future_expires_one_ttl_after_receipt` and
// `a_plain_redelivery_does_not_re_anchor_the_freshness_window`. Both asserted
// the receipt-anchoring clamp, which is gone, and both drove a state that
// CANNOT occur in production — a known revocation epoch with no clock offset,
// when the two arrive in the same response. The property they protected (one
// TTL of real time whatever this node's clock says) is asserted below in BOTH
// skew directions, which the clamp could only do for one.

/// THE outage this leaf closes. The node's clock runs 10 minutes AHEAD of the
/// server, so every admission decision the server sends looks 10 minutes old.
/// Past `CACHED_ALLOW_TTL_SECONDS` of skew that refused EVERY dispatch — the
/// node did no work at all, fail-closed, with a reason line whose epochs match.
#[tokio::test]
async fn a_node_clock_ahead_of_the_server_still_dispatches() {
    let (stub, _fixture, node) = schedulable_node("clock-ahead").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");

    // This node is 600 s ahead: the server's clock reads 600 s BEFORE ours.
    let local = UtcTimestamp::now();
    let server_time = local.checked_add_millis(-600_000).unwrap();
    node.journal()
        .record_server_time(server_time, local, local)
        .await
        .expect("record the server's clock");

    // The server decided just now — in ITS terms. Received now, in ours.
    let command_id = seed_command_at(
        node.journal(),
        "clock-ahead",
        Some(server_time),
        Some(7),
        local,
        "1",
    )
    .await;

    let worker = worker_with_ample_budget(&node);
    let items = node.journal().work_items().await.expect("work items");
    // The dispatch proceeds and completes; the completed attempt and its
    // delivered result are what prove the gate ALLOWED it.
    worker
        .process(&items[0])
        .await
        .expect("the dispatch completes and delivers its result");
    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("completed"),
        "a node whose clock runs ahead must still do its work"
    );
    delivered_result_for(&stub, node.journal(), &command_id).await;
}

/// The other direction, which `.3.4.3` bounded and this leaf now corrects: the
/// node's clock is 10 minutes BEHIND, so decisions arrive dated in its future.
/// The window must still be one TTL of real time — not `skew + TTL`, and not
/// zero either.
#[tokio::test]
async fn a_node_clock_behind_the_server_gets_exactly_one_window() {
    let (_fixture, node) = dummy_node("clock-behind").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");

    let local = UtcTimestamp::now();
    let server_time = local.checked_add_millis(600_000).unwrap();
    node.journal()
        .record_server_time(server_time, local, local)
        .await
        .expect("record the server's clock");

    // Decided in the server's terms one full TTL ago: stale in real time.
    let command_id = seed_command_at(
        node.journal(),
        "clock-behind",
        Some(
            server_time
                .checked_add_millis(-(CACHED_ALLOW_TTL_SECONDS + 10) * 1_000)
                .unwrap(),
        ),
        Some(7),
        local,
        "1",
    )
    .await;

    let worker = worker_with_ample_budget(&node);
    let items = node.journal().work_items().await.expect("work items");
    worker
        .process(&items[0])
        .await
        .expect("the gate refuses; a refusal is Ok, never a channel error");
    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("failed_before_dispatch"),
        "a decision older than one TTL in the server's terms is stale, whatever \
         this node's clock says"
    );
}

/// And the same backward skew with a FRESH decision must dispatch — the pair
/// above and this one together pin that the correction is a shift, not a
/// blanket allow or a blanket refusal.
#[tokio::test]
async fn a_node_clock_behind_the_server_still_dispatches_a_fresh_decision() {
    let (stub, _fixture, node) = schedulable_node("clock-behind-fresh").await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .expect("set epoch");

    let local = UtcTimestamp::now();
    let server_time = local.checked_add_millis(600_000).unwrap();
    node.journal()
        .record_server_time(server_time, local, local)
        .await
        .expect("record the server's clock");

    let command_id = seed_command_at(
        node.journal(),
        "clock-behind-fresh",
        Some(server_time),
        Some(7),
        local,
        "1",
    )
    .await;

    let worker = worker_with_ample_budget(&node);
    let items = node.journal().work_items().await.expect("work items");
    worker
        .process(&items[0])
        .await
        .expect("the dispatch completes and delivers its result");
    assert_eq!(
        latest_status(node.journal(), &command_id).await.as_deref(),
        Some("completed"),
    );
    delivered_result_for(&stub, node.journal(), &command_id).await;
}

#[tokio::test]
async fn measured_clock_offset_preserves_midpoint_rounding_and_sqlite_spelling() {
    let (_fixture, node) = dummy_node("measured-clock-offset").await;
    let journal = node.journal();
    let epoch = UtcTimestamp::from_unix_parts(0, 0).unwrap();
    let one_nanosecond = epoch
        .checked_add_duration(std::time::Duration::from_nanos(1))
        .unwrap();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(journal.path()),
    )
    .await
    .unwrap();
    for (server, sent, received, expected) in [
        (
            epoch.checked_add_millis(1).unwrap(),
            one_nanosecond,
            epoch,
            1,
        ),
        (
            epoch.checked_add_millis(-1).unwrap(),
            epoch,
            one_nanosecond,
            -1,
        ),
        (one_nanosecond, epoch, epoch, 0),
    ] {
        journal
            .record_server_time(server, sent, received)
            .await
            .unwrap();
        assert_eq!(journal.clock_offset_ms().await.unwrap(), Some(expected));
        let stored: String =
            sqlx::query_scalar("SELECT value FROM channel_state WHERE key = 'clock_offset_ms'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(stored, expected.to_string());
    }
    pool.close().await;
}

/// The same snapshot converts both clock domains and refuses date overflow.
#[tokio::test]
async fn checked_clock_snapshot_round_trips_and_refuses_date_overflow() {
    let (_fixture, node) = dummy_node("checked-clock-snapshot").await;
    let journal = node.journal();
    let local = UtcTimestamp::from_unix_parts(1_800_000_000, 789).unwrap();
    let default = journal.clock_correction().await.unwrap();
    assert_eq!(default.milliseconds(), 0);
    assert_eq!(default.server_time_at(local).unwrap(), local);
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(journal.path()),
    )
    .await
    .unwrap();
    for offset in [-120_000, 0, 120_000] {
        sqlx::query(
            "INSERT INTO channel_state(key,value) VALUES('clock_offset_ms',?) \
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        )
        .bind(offset.to_string())
        .execute(&pool)
        .await
        .unwrap();
        let correction = journal.clock_correction().await.unwrap();
        assert_eq!(correction.milliseconds(), offset);
        let server = correction.server_time_at(local).unwrap();
        assert_eq!(
            server,
            UtcTimestamp::from_unix_parts(1_800_000_000 + offset / 1_000, 789).unwrap()
        );
        assert_eq!(correction.local_time_at(server).unwrap(), local);
        assert_eq!(default.milliseconds(), 0, "a snapshot is immutable");
        if offset != 0 {
            let (server_bound, local_bound) = if offset > 0 {
                (latest_ordinary_date(), earliest_date())
            } else {
                (earliest_date(), latest_ordinary_date())
            };
            for result in [
                correction.server_time_at(server_bound),
                correction.local_time_at(local_bound),
            ] {
                assert!(matches!(
                    result,
                    Err(reasonbraid_node::JournalError::CorruptState {
                        key: "clock_offset_ms",
                        ..
                    })
                ));
            }
        }
    }
    pool.close().await;
}

/// Corrupt offset storage must be a typed refusal before any adapter/channel,
/// not a panic in duration construction or decision-time arithmetic.
#[tokio::test]
async fn worker_clock_correction_refuses_corrupt_offsets_without_unwinding() {
    for offset in [i64::MIN, i64::MAX] {
        let (_fixture, node) = dummy_node("corrupt-clock-offset").await;
        seed_command(
            node.journal(),
            "corrupt-clock",
            Some(UtcTimestamp::now()),
            Some(7),
        )
        .await;
        let item = node.journal().work_items().await.unwrap().remove(0);
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms',?)")
            .bind(offset.to_string())
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        let adapter = completing_adapter();
        let calls = adapter.invocation_counter();
        let worker = Worker::new(
            node,
            adapter,
            LocalBudget::new(BudgetDimensions {
                calls: Some(10),
                input_tokens: Some(1000),
                output_tokens: Some(1000),
                wall_clock_seconds: Some(1000),
            }),
            Duration::from_secs(1),
        );
        let result = tokio::spawn(async move { worker.process(&item).await })
            .await
            .expect("a corrupt stored clock must not unwind the worker task");
        assert!(matches!(
            result,
            Err(reasonbraid_node::WorkerError::Journal(
                reasonbraid_node::JournalError::CorruptState {
                    key: "clock_offset_ms",
                    ..
                }
            ))
        ));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    }
}

/// Durable admission metadata is untrusted storage, including representable
/// timestamps the RFC3339 parser rejects and signed bad epochs.
#[tokio::test]
async fn cached_admission_range_refuses_corrupt_rows_without_unwinding_worker() {
    let (_fixture, node) = dummy_node("cached-admission-valid-boundary").await;
    let late = UtcTimestamp::parse_rfc3339("9999-12-31T23:59:59.999999999Z").unwrap();
    let command = seed_command(node.journal(), "late-cache", Some(late), Some(i64::MAX)).await;
    let decision = node
        .journal()
        .cached_decision(&command)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(decision.decided_at, late);
    assert_eq!(
        decision.expires_at,
        late.checked_add_millis(CACHED_ALLOW_TTL_SECONDS * 1_000)
            .unwrap()
    );
    assert_eq!(decision.revocation_epoch, i64::MAX as u64);
    assert!(node
        .journal()
        .cached_decision("missing")
        .await
        .unwrap()
        .is_none());
    let no_cache = seed_command(node.journal(), "no-cache", None, None).await;
    assert!(node
        .journal()
        .cached_decision(&no_cache)
        .await
        .unwrap()
        .is_none());

    for (decided, epoch, key) in [
        (latest_ordinary_date(), 7, "commands.decided_at"),
        (UtcTimestamp::now(), -1, "commands.revocation_epoch"),
    ] {
        let (_fixture, node) = dummy_node("cached-admission-corrupt").await;
        seed_command(
            node.journal(),
            "corrupt-admission",
            Some(decided),
            Some(epoch),
        )
        .await;
        let item = node.journal().work_items().await.unwrap().remove(0);
        let adapter = completing_adapter();
        let calls = adapter.invocation_counter();
        let worker = Worker::new(
            node.clone(),
            adapter,
            LocalBudget::new(BudgetDimensions {
                calls: Some(10),
                input_tokens: Some(1000),
                output_tokens: Some(1000),
                wall_clock_seconds: Some(1000),
            }),
            Duration::from_secs(1),
        );
        let result = tokio::spawn(async move { worker.process(&item).await })
            .await
            .expect("corrupt cached admission must not unwind the worker task");
        assert!(
            matches!(
                result,
                Err(reasonbraid_node::WorkerError::Journal(
                    reasonbraid_node::JournalError::CorruptState { key: actual, .. }
                )) if actual == key
            ),
            "expected typed {key} refusal, got {result:?}"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(node.journal().pending_attempts().await.unwrap().is_empty());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
    }
}

/// Journal one command of `tenant_id`, decided under `revocation_epoch`, now.
async fn seed_tenant_command(
    journal: &Journal,
    tag: &str,
    tenant_id: &str,
    revocation_epoch: i64,
) -> String {
    let command_id = format!("cmd_{tag}");
    let payload = json!({
        "kind": "contribute",
        "reservation": {
            "reservation_id": "res_00000000-0000-7000-8000-000000000001",
            "dimensions": { "calls": 1, "wall_clock_seconds": 60 },
            "issued_at": UtcTimestamp::now().to_rfc3339(),
            "expires_at": UtcTimestamp::now().checked_add_millis(600_000).unwrap().to_rfc3339(),
        },
    });
    let decided_at = UtcTimestamp::now().to_rfc3339();
    journal
        .record_command(
            &reasonbraid_node::CommandInput {
                command_id: &command_id,
                tenant_id,
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: Some(&decided_at),
                revocation_epoch: Some(revocation_epoch),
                server_cursor: "1",
            },
            UtcTimestamp::now(),
        )
        .await
        .expect("record command");
    command_id
}

/// `SIGNOFF-REPAIR.5.3.5.3.2` — a node holding several tenants' work judges
/// each command's cached admission by ITS OWN tenant's epoch. A's command,
/// decided under A's current epoch, dispatches while B's is stale under B's
/// bump; C's, whose epoch no response has carried, is refused rather than
/// judged by someone else's. As found the journal kept ONE epoch and the gate
/// compared every command against it, so A's allow would have been refused by
/// B's revocation — or B's stale allow admitted under A's epoch.
#[tokio::test]
async fn each_command_is_judged_by_its_own_tenants_epoch() {
    let (stub, _fixture, node) = schedulable_node("per-tenant-epoch").await;
    let (a, b, c) = (
        "ten_00000000-0000-7000-8000-00000000000a",
        "ten_00000000-0000-7000-8000-00000000000b",
        "ten_00000000-0000-7000-8000-00000000000c",
    );
    node.journal()
        .set_revocation_epochs(&std::collections::BTreeMap::from([
            (a.to_string(), 7),
            (b.to_string(), 9),
        ]))
        .await
        .expect("set epochs");
    let cmd_b = seed_tenant_command(node.journal(), "tenant-b", b, 8).await;
    let cmd_c = seed_tenant_command(node.journal(), "tenant-c", c, 7).await;
    let cmd_a = seed_tenant_command(node.journal(), "tenant-a", a, 7).await;
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );
    let item = |command_id: String| {
        let journal = node.journal().clone();
        async move {
            journal
                .work_items()
                .await
                .expect("work items")
                .into_iter()
                .find(|w| w.command_id == command_id)
                .expect("seeded work item")
        }
    };

    // B: decided under 8, B is at 9 — stale by B's own revocation.
    worker
        .process(&item(cmd_b.clone()).await)
        .await
        .expect("a refusal is not an error");
    assert_eq!(
        latest_status(node.journal(), &cmd_b).await.as_deref(),
        Some("failed_before_dispatch"),
        "B's command is stale under B's epoch"
    );
    // C: no response has carried C's epoch — refused, never judged by A's or B's.
    worker
        .process(&item(cmd_c.clone()).await)
        .await
        .expect("a refusal is not an error");
    assert_eq!(
        latest_status(node.journal(), &cmd_c).await.as_deref(),
        Some("failed_before_dispatch"),
        "a tenant with no epoch reference is refused"
    );
    // A: decided under 7, A is at 7 — dispatches despite B's bump; its
    // completed attempt and delivered result prove the gate let it through.
    worker
        .process(&item(cmd_a.clone()).await)
        .await
        .expect("the dispatch completes and delivers its result");
    assert_eq!(
        latest_status(node.journal(), &cmd_a).await.as_deref(),
        Some("completed"),
        "A's command is judged by A's epoch, not B's"
    );
    delivered_result_for(&stub, node.journal(), &cmd_a).await;
}

/// `SIGNOFF-REPAIR.5.3.6` — the epoch map a response carries is the COMPLETE
/// set of tenants the node may act for: a tenant left out of the next map
/// loses its reference, and a command of that tenant the node still holds is
/// refused at the gate instead of dispatching under the epoch it last saw.
#[tokio::test]
async fn a_tenant_left_out_of_the_map_loses_its_reference() {
    let (_fixture, node) = dummy_node("tenant-departs").await;
    let (a, b) = (
        "ten_00000000-0000-7000-8000-00000000000a",
        "ten_00000000-0000-7000-8000-00000000000b",
    );
    node.journal()
        .set_revocation_epochs(&std::collections::BTreeMap::from([
            (a.to_string(), 7),
            (b.to_string(), 9),
        ]))
        .await
        .expect("both served");
    let cmd_a = seed_tenant_command(node.journal(), "departed-a", a, 7).await;
    // The next response no longer names A (its binding ended).
    node.journal()
        .set_revocation_epochs(&std::collections::BTreeMap::from([(b.to_string(), 9)]))
        .await
        .expect("only B served");
    assert_eq!(
        node.journal().revocation_epoch_for(a).await.expect("read"),
        None
    );
    let worker = Worker::new(
        node.clone(),
        completing_adapter(),
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    );
    let item = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .find(|w| w.command_id == cmd_a)
        .expect("the held command");
    worker
        .process(&item)
        .await
        .expect("a refusal is not an error");
    assert_eq!(
        latest_status(node.journal(), &cmd_a).await.as_deref(),
        Some("failed_before_dispatch"),
        "a departed tenant's held command does not dispatch"
    );
}
