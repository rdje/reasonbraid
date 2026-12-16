//! Delivery of a completed work result (`SIGNOFF-REPAIR.4.4.4.1`, made testable
//! in-crate by `SIGNOFF-REPAIR.4.4.4.2.1`): a schedulable node sends its result at
//! once; a node that is not schedulable keeps it pending, and the next reconcile
//! delivers it under its ORIGINAL id; and a node that is not schedulable never
//! dispatches at all (`SIGNOFF-REPAIR.4.4.4.2.2`). Both run against a stub control plane the
//! node really reconciles with; until it existed only the live server suites could
//! see a result leave the node.

mod support;

// Durable host terminal reports have a fixed wire version across session upgrades.
const HOST_TERMINAL_REPORT_VERSION: u32 = 8;

#[path = "worker_delivery/host_conservation.rs"]
mod host_conservation;

#[path = "worker_delivery/host_admission.rs"]
mod host_admission;

#[path = "worker_delivery/host_ownership.rs"]
mod host_ownership;

#[path = "worker_delivery/host_start.rs"]
mod host_start;

#[path = "worker_delivery/task_thread.rs"]
mod task_thread;

#[path = "worker_delivery/task_start.rs"]
mod task_start;

#[path = "worker_delivery/task_binding.rs"]
mod task_binding;

#[cfg(unix)]
#[path = "worker_delivery/task_control.rs"]
mod task_control;

#[cfg(unix)]
#[path = "worker_delivery/task_finish.rs"]
mod task_finish;
#[cfg(unix)]
#[path = "worker_delivery/task_producer.rs"]
mod task_producer;

#[cfg(unix)]
#[path = "worker_delivery/task_handshake.rs"]
mod task_handshake;

#[path = "worker_delivery/guest_attachment.rs"]
mod guest_attachment;

#[path = "worker_delivery/host_calls.rs"]
mod host_calls;

#[cfg(unix)]
#[path = "worker_delivery/host_control.rs"]
mod host_control;

#[cfg(unix)]
#[path = "worker_delivery/raw_control_native.rs"]
mod raw_control_native;

#[cfg(unix)]
#[path = "worker_delivery/host_offer.rs"]
mod host_offer;

#[cfg(unix)]
#[path = "worker_delivery/host_source.rs"]
mod host_source;

#[cfg(unix)]
#[path = "worker_delivery/host_process.rs"]
mod host_process;

#[path = "worker_delivery/host_finish.rs"]
mod host_finish;

#[path = "worker_delivery/host_uncertainty.rs"]
mod host_uncertainty;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "worker_delivery/host_complete.rs"]
mod host_complete;

#[cfg(unix)]
#[path = "worker_delivery/guest_control.rs"]
mod guest_control;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "worker_delivery/guest_native.rs"]
mod guest_native;

use std::time::Duration;

use reasonbraid_adapter::{AdapterCapabilities, FakeAdapter, ScriptStep, StatusLookupSpec};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::{BudgetDimensions, UtcTimestamp};
use reasonbraid_node::{
    CommandInput, EventDelivery, Journal, LocalBudget, Node, NodeError, ResultEvent, Worker,
    WorkerError,
};
use serde_json::{json, Value};
use support::control_plane::StubControlPlane;

const TENANT: &str = "ten_00000000-0000-7000-8000-000000000000";

/// A node pointed at the stub. The guard comes back FIRST: a tuple binding drops
/// right to left, so the node closes its journal before the fixture removes it.
async fn node_at(stub: &StubControlPlane, name: &str) -> (Fixture, Node) {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("keypair");
    let fixture = Fixture::create("worker-delivery-tests", name).expect("a new fixture");
    let node = Node::open(
        fixture.join("node.db"),
        stub.base_url(),
        "nod_00000000-0000-7000-8000-000000000001".to_string(),
        vec![0x00, 0x01, 0x02],
        key,
    )
    .await
    .expect("open node");
    (fixture, node)
}

/// A worker whose adapter completes with the content `delivered`.
fn worker(node: &Node) -> Worker<FakeAdapter> {
    worker_with(node, completing_adapter())
}

/// A worker driving `adapter` with an ample local budget.
fn worker_with(node: &Node, adapter: FakeAdapter) -> Worker<FakeAdapter> {
    Worker::new(
        node.clone(),
        adapter,
        LocalBudget::new(BudgetDimensions {
            calls: Some(100),
            input_tokens: Some(100_000),
            output_tokens: Some(100_000),
            wall_clock_seconds: Some(10_000),
        }),
        Duration::from_secs(1),
    )
}

/// An adapter that completes with the content `delivered`.
fn completing_adapter() -> FakeAdapter {
    FakeAdapter::new(
        vec![
            ScriptStep::EmitChunk {
                chunk: "delivered".to_string(),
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

/// Journal one contribute command with a fresh admission decision under epoch 7,
/// and the tenant's epoch at 7, so the gate allows it.
async fn seed_allowed_work(journal: &Journal, tag: &str) -> String {
    seed_with_reservation(
        journal,
        tag,
        json!({ "calls": 1, "wall_clock_seconds": 60 }),
    )
    .await
}

async fn seed_with_reservation(journal: &Journal, tag: &str, dimensions: Value) -> String {
    journal
        .set_revocation_epoch_for(TENANT, 7)
        .await
        .expect("set epoch");
    let command_id = format!("cmd_{tag}");
    let local_now = UtcTimestamp::now();
    let server_now = journal
        .clock_correction()
        .await
        .expect("read the fixture's reconciled clock")
        .server_time_at(local_now)
        .expect("convert the fixture decision to server time");
    let decided_at = server_now.to_rfc3339();
    let payload = json!({
        "kind": "contribute",
        "reservation": {
            "reservation_id": "res_00000000-0000-7000-8000-000000000001",
            "dimensions": dimensions,
            "issued_at": &decided_at,
            "expires_at": server_now.checked_add_millis(600_000).unwrap().to_rfc3339(),
        },
    });
    journal
        .record_command(
            &CommandInput {
                command_id: &command_id,
                tenant_id: TENANT,
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: Some(&decided_at),
                revocation_epoch: Some(7),
                server_cursor: "1",
            },
            local_now,
        )
        .await
        .expect("record command");
    command_id
}

#[tokio::test]
async fn seeded_admission_is_current_with_a_behind_server_clock() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "seeded-server-clock").await;
    node.reconcile().await.unwrap();
    let journal = node.journal();
    let sample = UtcTimestamp::now();
    journal
        .record_server_time(sample.checked_add_millis(-30_000).unwrap(), sample, sample)
        .await
        .unwrap();
    let correction = journal.clock_correction().await.unwrap();
    let before = correction.server_time_at(UtcTimestamp::now()).unwrap();
    let command = seed_allowed_work(journal, "seeded-server-clock").await;
    let after = correction.server_time_at(UtcTimestamp::now()).unwrap();
    let decision = journal.cached_decision(&command).await.unwrap().unwrap();
    assert!(
        (before..=after).contains(&decision.decided_at),
        "the seeded decision timestamp must fall within the corrected server interval"
    );
}

/// The one completed attempt of `command_id`'s operation, as `(operation, attempt)`.
async fn completed_attempt(journal: &Journal, command_id: &str) -> (String, String) {
    let operation_id = journal
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .find(|w| w.command_id == command_id)
        .and_then(|w| w.operation_id)
        .expect("an operation");
    let completed: Vec<String> = journal
        .attempts_for_operation(&operation_id)
        .await
        .expect("attempts")
        .into_iter()
        .filter(|a| a.status == "completed")
        .map(|a| a.attempt_id)
        .collect();
    assert_eq!(completed.len(), 1, "exactly one completed attempt");
    (operation_id, completed[0].clone())
}

/// Saved identity/version reaches the HTTP boundary; missing provenance stays
/// pending until the peer independently reports the original receipt known.
#[tokio::test]
async fn counted_worker_v9_saved_context_delivery_keeps_original_data_and_unknown_receipts_pending()
{
    let stub = StubControlPlane::start().await;
    let (fixture, node) = node_at(&stub, "saved-context").await;
    node.reconcile().await.unwrap();
    let command = seed_allowed_work(node.journal(), "saved-context").await;
    let operation = node
        .journal()
        .ensure_operation(&command, UtcTimestamp::now())
        .await
        .unwrap()
        .operation_id;
    let original = json!({"kind":"work_result","command_id":command,"content":"original"});
    node.journal()
        .record_outgoing_event("saved-context", &operation, &original, UtcTimestamp::now())
        .await
        .unwrap();
    let changed = json!({"kind":"note","content":"changed"});
    let result = node
        .deliver_journaled_event(&operation, "saved-context", &changed)
        .await;
    assert!(
        matches!(
            result,
            Err(NodeError::Journal(
                reasonbraid_node::JournalError::EventConflict { .. }
            ))
        ),
        "changed journaled-event data must refuse before send: {result:?}; observed {:?}",
        stub.events()
    );
    assert!(stub.events().is_empty());
    assert!(matches!(
        node.deliver_journaled_event("wrong-operation", "saved-context", &original)
            .await,
        Err(NodeError::Journal(
            reasonbraid_node::JournalError::EventConflict { .. }
        ))
    ));
    assert!(matches!(
        node.deliver_journaled_event(&operation, "missing", &original)
            .await,
        Err(NodeError::Journal(
            reasonbraid_node::JournalError::NotFound { .. }
        ))
    ));
    assert_eq!(
        node.deliver_journaled_event(&operation, "saved-context", &original)
            .await
            .unwrap(),
        EventDelivery::Delivered
    );
    assert_eq!(
        stub.events()[0].channel_version,
        reasonbraid_node::CHANNEL_VERSION
    );
    assert_eq!(stub.events()[0].payload, original);
    let saved = node
        .journal()
        .outgoing_event("saved-context")
        .await
        .unwrap();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(fixture.join("node.db")),
    )
    .await
    .unwrap();

    // Synthetic saved-context fixtures, not an old-binary migration claim.
    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at,channel_version) SELECT 'previous-context',operation_id,payload,emitted_at,8 FROM outgoing_events WHERE event_id='saved-context'")
        .execute(&pool).await.unwrap();
    assert_eq!(
        node.deliver_journaled_event(&operation, "previous-context", &original)
            .await
            .unwrap(),
        EventDelivery::Delivered
    );
    assert_eq!(
        stub.events()[1].channel_version,
        8,
        "saved version is not relabeled as current9"
    );
    assert_eq!(
        node.journal()
            .outgoing_event("previous-context")
            .await
            .unwrap()
            .channel_version,
        Some(8)
    );

    // Frozen8 parses and sends unchanged; retired7 cannot be silently relabeled.
    let _: reasonbraid_core::WorkReportV8 =
        serde_json::from_value(stub.events()[1].payload.clone()).unwrap();
    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at,channel_version) SELECT 'retired-context',operation_id,payload,emitted_at,7 FROM outgoing_events WHERE event_id='saved-context'")
        .execute(&pool).await.unwrap();
    assert!(matches!(
        node.deliver_journaled_event(&operation, "retired-context", &original)
            .await,
        Err(NodeError::Channel(
            reasonbraid_node::ChannelError::EventVersionUnavailable { version: 7 }
        ))
    ));
    assert_eq!(stub.events().len(), 2);
    assert!(node
        .journal()
        .pending_events()
        .await
        .unwrap()
        .iter()
        .any(|event| event.event_id == "retired-context"));
    stub.remember_event(&operation, "retired-context");
    node.reconcile().await.unwrap();
    assert_eq!(
        stub.events().len(),
        2,
        "known7 acks without resend or context rewriting"
    );

    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at,channel_version) SELECT 'future-context',operation_id,payload,emitted_at,99 FROM outgoing_events WHERE event_id='saved-context'")
        .execute(&pool).await.unwrap();
    assert!(matches!(
        node.deliver_journaled_event(&operation, "future-context", &original)
            .await,
        Err(NodeError::Channel(
            reasonbraid_node::ChannelError::EventVersionUnavailable { version: 99 }
        ))
    ));
    assert_eq!(stub.events().len(), 2);
    assert!(node
        .journal()
        .pending_events()
        .await
        .unwrap()
        .iter()
        .any(|event| event.event_id == "future-context"));
    stub.remember_event(&operation, "future-context");
    node.reconcile().await.unwrap();
    assert_eq!(
        stub.events().len(),
        2,
        "a known receipt acks without resending unsupported context"
    );

    stub.set_serves(Some(reasonbraid_node::ChannelVersionRange {
        min: 9,
        max: 9,
    }));
    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at,channel_version) SELECT 'peer-window-context',operation_id,payload,emitted_at,8 FROM outgoing_events WHERE event_id='saved-context'")
        .execute(&pool).await.unwrap();
    assert!(matches!(
        node.reconcile().await,
        Err(NodeError::Channel(
            reasonbraid_node::ChannelError::EventVersionUnavailable { version: 8 }
        ))
    ));
    assert!(!node.is_schedulable().await);
    assert_eq!(
        stub.events().len(),
        2,
        "peer window refuses before HTTP delivery"
    );
    stub.remember_event(&operation, "peer-window-context");
    node.reconcile().await.unwrap();

    stub.set_serves(None);
    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at,channel_version) SELECT 'no-range-context',operation_id,payload,emitted_at,8 FROM outgoing_events WHERE event_id='saved-context'")
        .execute(&pool).await.unwrap();
    assert!(matches!(
        node.reconcile().await,
        Err(NodeError::Channel(
            reasonbraid_node::ChannelError::EventVersionUnavailable { version: 8 }
        ))
    ));
    assert_eq!(
        stub.events().len(),
        2,
        "an unadvertised range does not prove previous-version support"
    );
    stub.remember_event(&operation, "no-range-context");
    node.reconcile().await.unwrap();
    node.emit_event(&operation, "current-no-range", &original)
        .await
        .unwrap();
    assert_eq!(stub.events().len(), 3);
    assert_eq!(
        stub.events()[2].channel_version,
        reasonbraid_node::CHANNEL_VERSION
    );

    // Exact older-writer INSERT shape leaves context unknown on expanded schema.
    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at) SELECT 'unknown-context',operation_id,payload,emitted_at FROM outgoing_events WHERE event_id='saved-context'")
        .execute(&pool).await.unwrap();
    let unknown = node
        .journal()
        .outgoing_event("unknown-context")
        .await
        .unwrap();
    assert!(
        matches!(node.reconcile().await, Err(NodeError::UnversionedEvent { event_id }) if event_id == "unknown-context")
    );
    assert!(!node.is_schedulable().await);
    assert_eq!(stub.events().len(), 3);
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    assert_eq!(
        node.journal()
            .outgoing_event("unknown-context")
            .await
            .unwrap(),
        unknown
    );
    assert!(
        matches!(
            node.deliver_journaled_event(&operation, "saved-context", &changed)
                .await,
            Err(NodeError::Journal(
                reasonbraid_node::JournalError::EventConflict { .. }
            ))
        ),
        "identity checks also apply while offline"
    );
    assert_eq!(
        node.deliver_journaled_event(&operation, "unknown-context", &original)
            .await
            .unwrap(),
        EventDelivery::Deferred
    );
    stub.remember_event(&operation, "unknown-context");
    node.reconcile().await.unwrap();
    assert!(node.is_schedulable().await);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(
        node.journal()
            .outgoing_event("unknown-context")
            .await
            .unwrap(),
        unknown,
        "known-server receipt does not manufacture missing context"
    );
    assert_eq!(
        node.journal()
            .outgoing_event("saved-context")
            .await
            .unwrap(),
        saved
    );
    assert!(node
        .emit_event(&operation, "saved-context", &changed)
        .await
        .is_err());
    assert_eq!(stub.events().len(), 3);
    pool.close().await;
}

/// Exercise the current typed report at the real worker/HTTP boundary. These
/// are SDK1 fixtures; host execution and a real control-plane fold stay separate.
#[tokio::test]
async fn counted_worker_v8_terminal_reports_preserve_measurements_and_historical_unknowns() {
    use reasonbraid_core::WorkReportV8;
    use std::sync::atomic::Ordering;

    assert_eq!(reasonbraid_node::CHANNEL_VERSION, 9);
    for proven in [false, true] {
        for failed in [false, true] {
            let stub = StubControlPlane::start().await;
            let (_fixture, node) = node_at(&stub, "counted-terminal").await;
            node.reconcile().await.unwrap();
            let command = seed_allowed_work(node.journal(), "counted-terminal").await;
            let reason = "known failure\0é";
            let raw_usage = Some(json!({"input_tokens":7,"output_tokens":0}));
            let lookup = if !proven {
                StatusLookupSpec::Unsupported
            } else if failed {
                StatusLookupSpec::FailedKnown {
                    reason: reason.into(),
                    usage: None,
                }
            } else {
                StatusLookupSpec::Completed {
                    usage: raw_usage.clone(),
                }
            };
            let script = if proven {
                vec![ScriptStep::LoseResponse]
            } else if failed {
                vec![ScriptStep::FailKnown {
                    reason: reason.into(),
                    usage: None,
                }]
            } else {
                vec![
                    ScriptStep::EmitChunk {
                        chunk: "answer\0é".into(),
                    },
                    ScriptStep::Complete { usage: raw_usage },
                ]
            };
            let adapter = FakeAdapter::new(
                script,
                lookup,
                AdapterCapabilities {
                    streaming: false,
                    cancellation: reasonbraid_adapter::CancellationStrength::BestEffort,
                    provider_idempotency: false,
                    status_lookup: proven,
                    tool_support: false,
                    policy_injection: reasonbraid_adapter::PolicyInjectionMode::None,
                },
            );
            let counter = adapter.invocation_counter();
            let worker = worker_with(&node, adapter);
            worker
                .process(&node.journal().work_items().await.unwrap()[0])
                .await
                .unwrap();
            assert_eq!(counter.load(Ordering::SeqCst), 1);
            let item = node.journal().work_items().await.unwrap().remove(0);
            let events = stub.events();
            assert_eq!(events.len(), 1);
            let received = &events[0];
            assert_eq!(received.channel_version, reasonbraid_node::CHANNEL_VERSION);
            assert_eq!(Some(&received.operation_id), item.operation_id.as_ref());
            let body: WorkReportV8 = serde_json::from_value(received.payload.clone()).unwrap();
            let usage = match body {
                WorkReportV8::WorkResult(result) if !failed => {
                    assert_eq!(result.command_id, command);
                    assert_eq!(result.attempt_id, item.latest_attempt_id);
                    if !proven {
                        assert_eq!(result.content, "answer\u{FFFD}é");
                        assert_eq!(result.nul_positions, Some(json!([[6, 1]])));
                    }
                    result.usage.unwrap()
                }
                WorkReportV8::WorkFailed(failure) if failed => {
                    assert_eq!(failure.command_id, command);
                    assert_eq!(Some(failure.attempt_id), item.latest_attempt_id);
                    assert_eq!(failure.reason, "known failure\u{FFFD}é");
                    failure.usage.unwrap()
                }
                other => panic!("wrong terminal report: {other:?}"),
            };
            assert_eq!(usage.calls, Some(json!(1)));
            assert_eq!(
                usage.input_tokens,
                if failed { None } else { Some(json!(7)) }
            );
            assert_eq!(
                usage.output_tokens,
                if failed { None } else { Some(json!(0)) }
            );
            assert!(
                usage
                    .wall_clock_seconds
                    .as_ref()
                    .and_then(Value::as_u64)
                    .unwrap()
                    >= 1
            );
            assert!(
                serde_json::from_value::<reasonbraid_core::WorkReportV7>(received.payload.clone())
                    .is_err(),
                "counted reports are never sent with a frozen7 vocabulary"
            );
            let saved = node
                .journal()
                .outgoing_event(&received.event_id)
                .await
                .unwrap();
            assert_eq!(
                saved.channel_version,
                Some(reasonbraid_node::CHANNEL_VERSION)
            );
            assert_eq!(
                serde_json::from_str::<Value>(&saved.payload).unwrap(),
                received.payload
            );
            assert!(node.journal().pending_events().await.unwrap().is_empty());
        }
    }

    // Historical reason/timestamps prove no measured calls/tokens/time. Recovery
    // creates one new8 receipt while preserving old attempt evidence/history.
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "counted-historical").await;
    node.reconcile().await.unwrap();
    let command = seed_allowed_work(node.journal(), "counted-historical").await;
    let past = UtcTimestamp::now()
        .checked_add_millis(-259_200_000)
        .unwrap();
    let operation = node
        .journal()
        .ensure_operation(&command, past)
        .await
        .unwrap()
        .operation_id;
    node.journal()
        .prepare_attempt("patt_historical8", &operation, past)
        .await
        .unwrap();
    node.journal()
        .record_dispatch("patt_historical8", None, past)
        .await
        .unwrap();
    node.journal()
        .record_failed_known(
            "patt_historical8",
            Some(&json!({"reason":"old known failure"})),
            past,
        )
        .await
        .unwrap();
    let original = node
        .journal()
        .attempt_summary("patt_historical8")
        .await
        .unwrap();
    let history = node
        .journal()
        .attempt_history("patt_historical8")
        .await
        .unwrap();
    let adapter = completing_adapter();
    let counter = adapter.invocation_counter();
    let worker = worker_with(&node, adapter);
    let item = node.journal().work_items().await.unwrap().remove(0);
    worker.process(&item).await.unwrap();
    worker.process(&item).await.unwrap();
    assert_eq!(counter.load(Ordering::SeqCst), 0);
    let events = stub.events();
    let failures: Vec<_> = events
        .iter()
        .filter(|event| event.payload["kind"] == "work_failed")
        .collect();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0].channel_version,
        reasonbraid_node::CHANNEL_VERSION
    );
    let WorkReportV8::WorkFailed(failure) =
        serde_json::from_value(failures[0].payload.clone()).unwrap()
    else {
        panic!("historical failure")
    };
    assert_eq!(failure.command_id, command);
    assert_eq!(failure.attempt_id, "patt_historical8");
    assert!(
        failure.usage.is_none(),
        "no invented calls=1 or zero for old evidence"
    );
    assert_eq!(
        node.journal()
            .attempt_summary("patt_historical8")
            .await
            .unwrap(),
        original
    );
    assert_eq!(
        node.journal()
            .attempt_history("patt_historical8")
            .await
            .unwrap(),
        history
    );
}

/// The harness itself: a node reconciles against the stub and becomes
/// schedulable — the state no other node-crate control can reach.
#[tokio::test]
async fn a_node_reconciles_against_the_stub_and_becomes_schedulable() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "reconciles").await;
    assert!(
        !node.is_schedulable().await,
        "a fresh node is not schedulable"
    );
    node.reconcile().await.expect("reconcile against the stub");
    assert!(
        node.is_schedulable().await,
        "the reconcile made it schedulable"
    );
    assert_eq!(stub.handshakes(), 1);
}

/// A schedulable node sends its result as soon as the attempt completes, and
/// nothing is left pending.
#[tokio::test]
async fn a_schedulable_nodes_result_is_delivered_at_once() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "at-once").await;
    node.reconcile().await.expect("reconcile");
    let command_id = seed_allowed_work(node.journal(), "at-once").await;
    let items = node.journal().work_items().await.expect("work items");
    worker(&node)
        .process(&items[0])
        .await
        .expect("the dispatch completes and delivers");

    let (operation_id, attempt_id) = completed_attempt(node.journal(), &command_id).await;
    let received = stub.events();
    assert_eq!(received.len(), 1, "one result reached the control plane");
    assert_eq!(received[0].operation_id, operation_id);
    assert_eq!(received[0].payload["kind"], "work_result");
    assert_eq!(received[0].payload["attempt_id"], attempt_id);
    assert_eq!(received[0].payload["content"], "delivered");
    assert!(
        node.journal()
            .pending_events()
            .await
            .expect("pending")
            .is_empty(),
        "a delivered result is acknowledged, not left pending"
    );
}

/// THE deferral, end to end. A completed attempt's result is journaled pending in
/// the same transaction as the completion (`SIGNOFF-REPAIR.4.4.4.1`); a node that
/// is not schedulable DEFERS it rather than erroring, sends nothing, and its next
/// reconcile delivers it exactly once under the id minted with the completion.
/// The same pending row is what a node that died just past the transaction
/// leaves behind, so this is also the crash path. (`process` can no longer reach
/// a deferral on its own: since `.4.4.4.2.2` an unschedulable node never
/// dispatches. The delivery API is driven directly.)
#[tokio::test]
async fn a_deferred_result_is_delivered_by_the_next_reconcile_under_its_id() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "deferred").await;
    let command_id = seed_allowed_work(node.journal(), "deferred").await;
    let operation_id = node
        .journal()
        .ensure_operation(&command_id, UtcTimestamp::now())
        .await
        .expect("operation")
        .operation_id;
    node.journal()
        .prepare_attempt("patt_deferred", &operation_id, UtcTimestamp::now())
        .await
        .expect("prepare");
    node.journal()
        .record_dispatch("patt_deferred", None, UtcTimestamp::now())
        .await
        .expect("dispatch");
    let event = ResultEvent {
        event_id: "evt_deferred".to_string(),
        payload: json!({
            "kind": "work_result",
            "attempt_id": "patt_deferred",
            "content": "delivered",
        }),
    };
    node.journal()
        .record_completed_with_event("patt_deferred", None, &event, UtcTimestamp::now())
        .await
        .expect("the completion and its result, together");

    let delivery = node
        .deliver_journaled_event(&operation_id, &event.event_id, &event.payload)
        .await
        .expect("a deferral is not an error");
    assert_eq!(delivery, EventDelivery::Deferred);
    assert!(
        stub.events().is_empty(),
        "nothing was sent while unschedulable"
    );
    assert_eq!(
        node.journal()
            .pending_events()
            .await
            .expect("pending")
            .len(),
        1,
        "the result waits in the journal"
    );

    node.reconcile().await.expect("reconcile");
    let received = stub.events();
    assert_eq!(received.len(), 1, "the reconcile delivered it exactly once");
    assert_eq!(
        received[0].event_id, "evt_deferred",
        "under its original id"
    );
    assert_eq!(received[0].operation_id, operation_id);
    assert_eq!(received[0].payload["content"], "delivered");
    assert!(
        node.journal()
            .pending_events()
            .await
            .expect("pending")
            .is_empty(),
        "delivered and acknowledged"
    );
}

/// The stub's one check: a delivery under a fencing token it never issued is
/// refused, so a control cannot reach it without a real handshake. (The issued
/// token's acceptance is what the two delivery controls above already show.)
#[tokio::test]
async fn the_stub_refuses_a_delivery_under_a_token_it_never_issued() {
    let stub = StubControlPlane::start().await;
    let client = reqwest::Client::new();
    let send = |token: &'static str| {
        client
            .post(format!("{}/v1/nodes/events", stub.base_url()))
            .json(&json!({
                "event_id": "evt_forged",
                "operation_id": "op_forged",
                "payload": {},
                "fencing_token": token,
            }))
            .send()
    };
    let forged = send("never-issued").await.expect("request");
    assert_eq!(
        forged.status().as_u16(),
        401,
        "an unissued token is refused"
    );
    assert!(stub.events().is_empty(), "and nothing is recorded");
}

/// THE refusal (`SIGNOFF-REPAIR.4.4.4.2.2`): a node that is not schedulable spends
/// NOTHING. Its local gates allow the work, and the dispatch is still refused
/// before the adapter is reached: no attempt is journaled, the item stays
/// untouched for after the reconcile, and the worker reports `NotSchedulable`
/// so the run loop reconciles. Before the repair this node invoked the provider,
/// paying for work it could not yet deliver.
#[tokio::test]
async fn an_unschedulable_node_spends_nothing() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "unschedulable").await;
    let command_id = seed_allowed_work(node.journal(), "unschedulable").await;
    let adapter = completing_adapter();
    let invocations = adapter.invocation_counter();
    let worker = worker_with(&node, adapter);
    let items = node.journal().work_items().await.expect("work items");

    let refused = worker.process(&items[0]).await;
    assert!(
        matches!(refused, Err(WorkerError::Node(NodeError::NotSchedulable))),
        "the worker reports the node unschedulable: {refused:?}"
    );
    assert_eq!(
        invocations.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the provider was never reached"
    );
    let item = node
        .journal()
        .work_items()
        .await
        .expect("work items")
        .into_iter()
        .find(|w| w.command_id == command_id)
        .expect("the item");
    assert_eq!(
        item.latest_attempt_status, None,
        "no attempt was journaled; the item waits intact"
    );

    // Once reconciled, the same item dispatches and its result is delivered.
    node.reconcile().await.expect("reconcile");
    node.journal()
        .set_revocation_epoch_for(TENANT, 7)
        .await
        .expect("the gate's epoch, after the reconcile replaced the map");
    worker
        .process(&items[0])
        .await
        .expect("a schedulable node dispatches");
    assert_eq!(invocations.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(stub.events().len(), 1, "and delivers");
}

/// A finished item is SETTLED (`SIGNOFF-REPAIR.4.4.8`): the ticks after its result
/// was delivered send nothing more. Before the repair the very next tick asked the
/// retry gate about the completed item, took its *the attempt is terminal*
/// refusal for a dead letter, and reported one, so every successful item was
/// quarantined one poll after it succeeded.
#[tokio::test]
async fn a_delivered_result_is_never_followed_by_a_dead_letter() {
    let stub = StubControlPlane::start_with_epochs(std::collections::BTreeMap::from([(
        TENANT.to_string(),
        7,
    )]))
    .await;
    let (_fixture, node) = node_at(&stub, "settled").await;
    node.reconcile().await.expect("reconcile");
    seed_allowed_work(node.journal(), "settled").await;
    let worker = worker(&node);

    for tick in 0..3 {
        worker
            .tick()
            .await
            .unwrap_or_else(|e| panic!("tick {tick}: {e}"));
    }
    let kinds: Vec<Value> = stub
        .events()
        .into_iter()
        .map(|e| e.payload["kind"].clone())
        .collect();
    assert_eq!(
        kinds,
        [json!("work_result")],
        "one result, and nothing after it"
    );
}
