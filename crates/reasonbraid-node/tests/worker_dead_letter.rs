//! Worker dead-letter tests (`PHASE-2.2.4`): a terminal refusal reports the
//! dead letter ONCE (the outgoing-events dedup), and a replayed delivery's
//! FRESH admission decision resets the retry count — the re-dispatch runs
//! under the new decision, not the dead one. Every leg dispatches, so each runs
//! on a node reconciled against the stub control plane
//! (`SIGNOFF-REPAIR.4.4.4.2.2`: an unschedulable node spends nothing).

mod support;

use std::time::Duration;

use chrono::Utc;
use reasonbraid_adapter::{
    AdapterCapabilities, CancellationStrength, FakeAdapter, PolicyInjectionMode, ScriptStep,
    StatusLookupSpec,
};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::BudgetDimensions;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{CommandInput, Journal, LocalBudget, Node, Worker};
use serde_json::{json, Value};
use support::control_plane::{reconciled_node, StubControlPlane};

/// A fixture directory for one test, created exclusively on the repository's own
/// volume and REMOVED when the test passes (`SIGNOFF-REPAIR.11.2.1.3.2.4`). A
/// failing test keeps its fixture, and everything in it, as the diagnostic.
fn journal_fixture(name: &str) -> Fixture {
    Fixture::create("dead-letter-tests", name).expect("the fixture directory is new")
}

/// A node reconciled against a stub control plane, so it is `Schedulable` and may
/// dispatch. The bindings drop right to left: the node, its fixture, the stub.
async fn schedulable_node(name: &str) -> (StubControlPlane, Fixture, Node) {
    let stub = StubControlPlane::start().await;
    let fixture = journal_fixture(name);
    let node = reconciled_node(&stub, &fixture.join("node.db")).await;
    (stub, fixture, node)
}

fn refusing_adapter() -> FakeAdapter {
    FakeAdapter::new(
        vec![ScriptStep::FailBeforeDispatch {
            reason: "provider unavailable".to_string(),
        }],
        StatusLookupSpec::Unsupported,
        AdapterCapabilities {
            streaming: false,
            cancellation: CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: PolicyInjectionMode::None,
        },
    )
}

fn local() -> LocalBudget {
    LocalBudget::new(BudgetDimensions {
        calls: Some(100),
        input_tokens: Some(100_000),
        output_tokens: Some(100_000),
        wall_clock_seconds: Some(10_000),
    })
}

fn reserved_payload() -> Value {
    json!({
        "kind": "contribute",
        "reservation": {
            "reservation_id": "res_00000000-0000-7000-8000-000000000001",
            "dimensions": { "calls": 1, "wall_clock_seconds": 60 },
            "issued_at": Utc::now().to_rfc3339(),
            "expires_at": (Utc::now() + chrono::Duration::minutes(10)).to_rfc3339(),
        },
        "allow_possible_duplicate": false,
    })
}

/// Synthetic decision time consistent with this fixture's configured clock;
/// not an independent oracle for clock-estimation error.
async fn fixture_server_now(journal: &Journal) -> chrono::DateTime<Utc> {
    journal
        .clock_correction()
        .await
        .expect("the fixture's server clock")
        .server_time_at(Utc::now().into())
        .expect("the fixture instant fits the server clock")
        .into()
}

/// `decided_at` is expressed in the server's clock domain.
async fn seed_command(
    journal: &Journal,
    tag: &str,
    decided_at: chrono::DateTime<Utc>,
    epoch: i64,
) -> (String, String) {
    let command_id = format!("cmd_{tag}");
    let payload = reserved_payload();
    let decided_at_s = decided_at.to_rfc3339();
    journal
        .record_command(
            &CommandInput {
                command_id: &command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: Some(&decided_at_s),
                revocation_epoch: Some(epoch),
                server_cursor: "1",
            },
            UtcTimestamp::now(),
        )
        .await
        .expect("record command");
    journal
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", epoch)
        .await
        .expect("epoch");
    let operation_id = journal
        .ensure_operation(&command_id, UtcTimestamp::now())
        .await
        .expect("operation")
        .operation_id;
    (command_id, operation_id)
}

/// THE `.2.4` dedup leg: a terminal refusal reports the dead letter exactly
/// ONCE — repeated ticks keep refusing (the retry gate) without a second
/// report.
#[tokio::test]
async fn a_terminal_refusal_reports_the_dead_letter_once() {
    let (stub, _fixture, node) = schedulable_node("dead-letter-once").await;
    let decided_at = fixture_server_now(node.journal()).await;
    let (_command_id, operation_id) = seed_command(node.journal(), "x", decided_at, 7).await;

    let worker = Worker::new(
        node.clone(),
        refusing_adapter(),
        local(),
        Duration::from_secs(1),
    );
    let item = || async {
        node.journal()
            .work_items()
            .await
            .expect("work items")
            .into_iter()
            .find(|w| w.command_id == "cmd_x")
            .expect("seeded item")
    };

    // Tick 1: fresh → the adapter refuses BEFORE dispatch (attempt 1).
    worker.process(&item().await).await.expect("first refusal");
    // Tick 2: reserved pre-dispatch refusal → bounded retry (attempt 2).
    worker.process(&item().await).await.expect("second refusal");
    // Tick 3: attempt 3 — the bound is reached.
    worker.process(&item().await).await.expect("third refusal");
    // Tick 4: the retry gate refuses (budget exhausted) → the dead-letter
    // report fires.
    worker
        .process(&item().await)
        .await
        .expect("the terminal refusal reports");
    // Tick 5: still refused, but NO second report (the dedup).
    worker
        .process(&item().await)
        .await
        .expect("still refused, still silent");

    let dead_letters = node
        .journal()
        .emitted_events()
        .await
        .expect("outgoing events")
        .into_iter()
        .filter(|e| e.operation_id == operation_id)
        .filter(|e| e.payload.contains("work_dead_lettered"))
        .count();
    assert_eq!(dead_letters, 1, "the dead letter is reported exactly once");
    assert_eq!(
        stub.events()
            .iter()
            .filter(|e| e.payload["kind"] == "work_dead_lettered")
            .count(),
        1,
        "and reaches the control plane exactly once"
    );
    assert!(
        node.journal()
            .has_dead_letter(&operation_id)
            .await
            .expect("dedup"),
        "the dedup flag is set"
    );
}

/// THE `.2.4` replay leg: re-delivering the command with a FRESH admission
/// decision resets the retry count (the old refusals precede the new
/// decision) — the re-dispatch runs.
#[tokio::test]
async fn a_replayed_delivery_refreshes_the_decision_and_redispatches() {
    let (_stub, _fixture, node) = schedulable_node("dead-letter-replay").await;
    // Use an explicit positive simulated offset for this clock-domain control.
    // Estimation error against an independent server clock needs its own case.
    let local_now = Utc::now();
    node.journal()
        .record_server_time(
            (local_now + chrono::Duration::seconds(30)).into(),
            local_now.into(),
            local_now.into(),
        )
        .await
        .expect("record the controlled server clock");
    let decided_at = fixture_server_now(node.journal()).await - chrono::Duration::seconds(600);
    let (command_id, operation_id) = seed_command(node.journal(), "y", decided_at, 7).await;

    let worker = Worker::new(
        node.clone(),
        refusing_adapter(),
        local(),
        Duration::from_secs(1),
    );
    let item = || async {
        node.journal()
            .work_items()
            .await
            .expect("work items")
            .into_iter()
            .find(|w| w.command_id == command_id)
            .expect("seeded item")
    };
    // Three refusals under the OLD decision (the adapter refuses).
    for _ in 0..3 {
        worker.process(&item().await).await.expect("refusal");
    }
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation_id)
            .await
            .expect("attempts")
            .len(),
        3
    );

    // THE replay: the server re-delivers the command with a FRESH decision
    // (decided_at now, the current epoch). The journal refreshes the cached
    // decision (record_command's upsert) — and the old refusals no longer
    // count toward the retry bound.
    let fresh = fixture_server_now(node.journal()).await;
    let fresh_s = fresh.to_rfc3339();
    let payload = reserved_payload();
    node.journal()
        .record_command(
            &CommandInput {
                command_id: &command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: Some(&fresh_s),
                revocation_epoch: Some(7),
                server_cursor: "2",
            },
            UtcTimestamp::now(),
        )
        .await
        .expect("the replayed delivery");

    // The re-dispatch runs under the FRESH decision: the retry gate counts 0
    // refusals after it, the adapter refuses again (attempt 4).
    worker
        .process(&item().await)
        .await
        .expect("the replayed dispatch");
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation_id)
            .await
            .expect("attempts")
            .len(),
        4,
        "the fresh decision re-armed the dispatch (one new attempt)"
    );
}

async fn record_independent_at(
    journal: &Journal,
    payload: &Value,
    command_id: &str,
    decision: chrono::DateTime<Utc>,
    received: chrono::DateTime<Utc>,
    cursor: &str,
) {
    let decision = decision.to_rfc3339();
    journal
        .record_command(
            &CommandInput {
                command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: Some(&decision),
                revocation_epoch: Some(7),
                server_cursor: cursor,
            },
            received.into(),
        )
        .await
        .expect("record the independently dated delivery");
}

/// A plausible asymmetric RTT gives an imperfect offset even when both clocks
/// are UTC. Decision and attempt dates below are independent of that estimate.
#[tokio::test]
async fn a_fresh_replay_rearms_refusals_inside_clock_estimation_error() {
    let (_stub, _fixture, node) = schedulable_node("retry-estimate-error").await;
    let base = Utc::now() - chrono::Duration::seconds(5);
    let fresh = base + chrono::Duration::seconds(1);
    let received = base + chrono::Duration::milliseconds(20);
    let mut payload = reserved_payload();
    payload["reservation"]["issued_at"] = json!((base - chrono::Duration::seconds(1)).to_rfc3339());
    payload["reservation"]["expires_at"] =
        json!((base + chrono::Duration::minutes(10)).to_rfc3339());

    record_independent_at(
        node.journal(),
        &payload,
        "cmd_estimate",
        fresh - chrono::Duration::seconds(600),
        received,
        "1",
    )
    .await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .unwrap();
    let operation = node
        .journal()
        .ensure_operation("cmd_estimate", received.into())
        .await
        .unwrap()
        .operation_id;
    for milliseconds in [3, 2, 1] {
        let attempt = reasonbraid_core::ProviderAttemptId::new().to_string();
        let at = fresh - chrono::Duration::milliseconds(milliseconds);
        node.journal()
            .prepare_attempt(&attempt, &operation, at.into())
            .await
            .unwrap();
        node.journal()
            .record_failed_before_dispatch(
                &attempt,
                Some("cached admission decision is stale"),
                at.into(),
            )
            .await
            .unwrap();
    }
    let before = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();

    // Same-clock server time lies inside the ten-millisecond request bracket.
    // Nine milliseconds outbound, one inbound: the midpoint estimate is +4 ms.
    let sent = base + chrono::Duration::seconds(2);
    let received = sent + chrono::Duration::milliseconds(10);
    node.journal()
        .record_server_time(
            (sent + chrono::Duration::milliseconds(9)).into(),
            sent.into(),
            received.into(),
        )
        .await
        .unwrap();
    assert_eq!(node.journal().clock_offset_ms().await.unwrap(), Some(4));
    record_independent_at(
        node.journal(),
        &payload,
        "cmd_estimate",
        fresh,
        received,
        "2",
    )
    .await;
    let item = node
        .journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|item| item.command_id == "cmd_estimate")
        .unwrap();
    Worker::new(
        node.clone(),
        refusing_adapter(),
        local(),
        Duration::from_secs(1),
    )
    .process(&item)
    .await
    .unwrap();
    let after = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(
        after.len(),
        4,
        "a fresh replay re-arms the three earlier refusals despite offset error"
    );
    for old in before {
        let retained = after
            .iter()
            .find(|attempt| attempt.attempt_id == old.attempt_id)
            .unwrap();
        assert_eq!(
            retained.updated_at, old.updated_at,
            "history is not redated"
        );
        assert_eq!(
            retained.status, old.status,
            "old refusal facts remain intact"
        );
    }
}

/// A later poll can change the estimate after the admission was consumed.
/// Its three completed refusals must not disappear from the retry bound.
#[tokio::test]
async fn a_later_clock_estimate_cannot_renew_the_same_admissions_retry_bound() {
    let (_stub, _fixture, node) = schedulable_node("retry-estimate-bound").await;
    let base = Utc::now() - chrono::Duration::seconds(5);
    let decision = base + chrono::Duration::seconds(1);
    let received = decision + chrono::Duration::microseconds(100);
    let mut payload = reserved_payload();
    payload["reservation"]["issued_at"] = json!((base - chrono::Duration::seconds(1)).to_rfc3339());
    payload["reservation"]["expires_at"] =
        json!((base + chrono::Duration::minutes(10)).to_rfc3339());
    node.journal()
        .record_server_time(base.into(), base.into(), base.into())
        .await
        .unwrap();
    record_independent_at(
        node.journal(),
        &payload,
        "cmd_estimate_bound",
        decision,
        received,
        "1",
    )
    .await;
    node.journal()
        .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
        .await
        .unwrap();
    let operation = node
        .journal()
        .ensure_operation("cmd_estimate_bound", received.into())
        .await
        .unwrap()
        .operation_id;
    for milliseconds in [1, 2, 3] {
        let attempt = reasonbraid_core::ProviderAttemptId::new().to_string();
        let at = decision + chrono::Duration::milliseconds(milliseconds);
        node.journal()
            .prepare_attempt(&attempt, &operation, at.into())
            .await
            .unwrap();
        node.journal()
            .record_failed_before_dispatch(&attempt, Some("provider unavailable"), at.into())
            .await
            .unwrap();
    }
    // Another valid same-clock sample, now one millisecond outbound/nine inbound.
    let sent = base + chrono::Duration::seconds(2);
    node.journal()
        .record_server_time(
            (sent + chrono::Duration::milliseconds(1)).into(),
            sent.into(),
            (sent + chrono::Duration::milliseconds(10)).into(),
        )
        .await
        .unwrap();
    assert_eq!(node.journal().clock_offset_ms().await.unwrap(), Some(-4));
    let item = node
        .journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|item| item.command_id == "cmd_estimate_bound")
        .unwrap();
    Worker::new(
        node.clone(),
        refusing_adapter(),
        local(),
        Duration::from_secs(1),
    )
    .process(&item)
    .await
    .unwrap();
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        3,
        "changing a clock estimate cannot grant a fourth attempt under the same admission"
    );
}

/// Both public ingress paths bootstrap cached legacy commands even when the
/// response has an empty tail. Bootstrap itself cannot re-arm prior refusals.
#[tokio::test]
async fn handshake_and_poll_establish_legacy_floors_before_a_later_replay() {
    for ingress in ["handshake", "poll"] {
        let (_stub, fixture, node) = schedulable_node(ingress).await;
        let payload = reserved_payload();
        let before = Utc::now() - chrono::Duration::minutes(10);
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(fixture.join("node.db"))
            .foreign_keys(true);
        let writer = sqlx::SqlitePool::connect_with(options).await.unwrap();
        // These are precisely the old writer's columns, with no invented
        // modern observation or alteration of the migration history.
        sqlx::query(
            "INSERT INTO commands(command_id,tenant_id,thread_id,payload,authz_ref,policy_digest,\
             decided_at,revocation_epoch,server_cursor,received_at) VALUES(\
             'cmd_legacy','ten_00000000-0000-7000-8000-000000000000',\
             'thr_00000000-0000-7000-8000-000000000000',?,'admission','digest-a',?,7,'1',?)",
        )
        .bind(&payload)
        .bind(before.to_rfc3339())
        .bind(before.to_rfc3339())
        .execute(&writer)
        .await
        .unwrap();
        let operation = node
            .journal()
            .ensure_operation("cmd_legacy", before.into())
            .await
            .unwrap()
            .operation_id;
        for _ in 0..3 {
            let attempt = reasonbraid_core::ProviderAttemptId::new().to_string();
            node.journal()
                .prepare_attempt(&attempt, &operation, before.into())
                .await
                .unwrap();
            node.journal()
                .record_failed_before_dispatch(&attempt, Some("legacy refusal"), before.into())
                .await
                .unwrap();
        }
        let worker = Worker::new(
            node.clone(),
            refusing_adapter(),
            local(),
            Duration::from_secs(1),
        );
        if ingress == "handshake" {
            node.reconcile().await.unwrap();
        } else {
            worker.tick().await.unwrap();
        }
        let floor: (i64, Option<i64>, i64) = sqlx::query_as(
            "SELECT cursor_floor,cursor,server_high_water FROM retry_admission_observations \
             WHERE command_id='cmd_legacy' AND kind='legacy_floor'",
        )
        .fetch_one(&writer)
        .await
        .unwrap();
        assert_eq!(
            floor,
            (1, None, 0),
            "{ingress} must cover the durable source cursor"
        );
        assert_eq!(
            node.journal()
                .retry_context("cmd_legacy", Some(&operation))
                .await
                .unwrap()
                .1,
            3
        );
        node.journal()
            .set_revocation_epoch_for("ten_00000000-0000-7000-8000-000000000000", 7)
            .await
            .unwrap();
        // A genuinely later admitted cursor crosses the already established
        // floor; it is not inferred from old attempt/decision timestamps.
        record_independent_at(
            node.journal(),
            &payload,
            "cmd_legacy",
            Utc::now(),
            Utc::now(),
            "2",
        )
        .await;
        let item = node
            .journal()
            .work_items()
            .await
            .unwrap()
            .into_iter()
            .find(|item| item.command_id == "cmd_legacy")
            .unwrap();
        worker.process(&item).await.unwrap();
        assert_eq!(
            node.journal()
                .attempts_for_operation(&operation)
                .await
                .unwrap()
                .len(),
            4
        );
        writer.close().await;
    }
}

/// `SIGNOFF-REPAIR.3.4.3.1.2` — the retry gate is a THIRD cross-clock
/// comparison, and `.3.4.3.1`'s census did not find it.
///
/// The gate counts attempts made under the current decision by filtering
/// `updated_at >= decided_at`. `updated_at` is a LOCAL journal timestamp this
/// node wrote; `decided_at` is the SERVER's database clock. With this node's
/// clock BEHIND the server's, every genuine post-decision attempt reads as
/// older than the decision, is filtered out, and the count stays at zero — so
/// the retry bound never trips and the item re-dispatches without limit. That
/// is the fail-OPEN direction, which is why it is worth a control of its own.
#[tokio::test]
async fn the_retry_bound_still_trips_when_this_clock_runs_behind_the_server() {
    let (_stub, _fixture, node) = schedulable_node("retry-clock-behind").await;

    // This node is 600 s behind: the server's clock reads 600 s AFTER ours.
    let node_now = Utc::now();
    let server_time = node_now + chrono::Duration::seconds(600);
    node.journal()
        .record_server_time(server_time.into(), node_now.into(), node_now.into())
        .await
        .expect("record the server's clock");

    // Decided now, in the SERVER's terms — so every local attempt timestamp
    // below is numerically smaller than `decided_at`.
    let (_command_id, operation_id) = seed_command(node.journal(), "skew", server_time, 7).await;

    let worker = Worker::new(
        node.clone(),
        refusing_adapter(),
        local(),
        Duration::from_secs(1),
    );
    let item = || async {
        node.journal()
            .work_items()
            .await
            .expect("work items")
            .into_iter()
            .find(|w| w.command_id == "cmd_skew")
            .expect("seeded item")
    };
    // Three attempts, then the bound must be reached and the dead letter fire.
    for _ in 0..5 {
        worker.process(&item().await).await.expect("a tick");
    }

    let dead_letters = node
        .journal()
        .emitted_events()
        .await
        .expect("outgoing events")
        .into_iter()
        .filter(|e| e.operation_id == operation_id)
        .filter(|e| e.payload.contains("work_dead_lettered"))
        .count();
    assert_eq!(
        dead_letters, 1,
        "the retry bound must trip on a node whose clock runs behind the \
         server's — an uncorrected comparison filters every attempt out and \
         re-dispatches without limit"
    );
}
