//! Actual original Node/local/journal custody and fixed-child refusal; no VM.
use super::*;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{HostBudgetLimits, HostGuestCallPolicy, HostGuestConfig};
use std::os::unix::fs::{MetadataExt, PermissionsExt};

#[tokio::test]
async fn guest_source_call_controller_retains_original_reservation_failure_without_retry() {
    use reasonbraid_node::{GuestSourceCallCustody, GuestSourceCallPhase};
    for source in [false, true] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, active) = host_calls::active(&stub, "source-controller").await;
        let original = active.scope().clone();
        let config = missing_guest_config(&fixture);
        let sources = if source {
            config.prepare_source_broker_sources().unwrap()
        } else {
            config.prepare_broker_sources().unwrap()
        };
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let profile = fixture.join("missing-controller-provider.json");
        assert!(!profile.exists());
        let policy = HostGuestCallPolicy::new(
            profile.strip_prefix(&root).unwrap().to_str().unwrap(),
            23456,
            host_calls::one(),
            1000,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let worker = if source {
            prepared
                .launch_source_broker(policy, "target/private/certificate.pem".into(), deadline)
                .await
        } else {
            prepared
                .launch_broker(policy, "target/private/certificate.pem".into(), deadline)
                .await
        }
        .unwrap();
        let pending = worker.turn().reserve_call(host_calls::one()).await.unwrap();
        let held = node
            .journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap();
        let mut attempt = worker.prepare_source_call();
        assert_eq!(attempt.phase(), GuestSourceCallPhase::NotStarted);
        assert_eq!(attempt.prepare(), GuestSourceCallPhase::NotStarted);
        assert_eq!(attempt.launch(), GuestSourceCallPhase::NotStarted);
        assert_eq!(attempt.receive_ready(), GuestSourceCallPhase::NotStarted);
        assert_eq!(attempt.grant().await, GuestSourceCallPhase::NotStarted);
        assert_eq!(
            attempt.receive_completion(),
            GuestSourceCallPhase::NotStarted
        );
        assert_eq!(attempt.finish(), GuestSourceCallPhase::NotStarted);
        assert!(attempt.completion().is_none());
        assert_eq!(
            attempt.record_fact().await,
            GuestSourceCallPhase::NotStarted
        );
        assert!(attempt.recorded_fact().is_none());
        assert!(attempt.readiness().is_none());
        assert_eq!(
            attempt.publish_source_consumed(),
            GuestSourceCallPhase::NotStarted
        );
        assert!(attempt.source_consumption_error().is_none());
        assert!(
            matches!(attempt.custody(),GuestSourceCallCustody::NotStarted(owner) if std::ptr::eq(*owner,&worker))
        );
        let unpolled = attempt.reserve();
        drop(unpolled);
        assert_eq!(attempt.phase(), GuestSourceCallPhase::NotStarted);
        assert_eq!(
            attempt.reserve().await,
            GuestSourceCallPhase::ReservationFailed
        );
        let error = attempt.reservation_error().unwrap();
        assert!(std::ptr::eq(error.worker(), &worker));
        assert!(matches!(
            error,
            reasonbraid_node::GuestProducerReserveError::BeforeReserve(..)
        ));
        let original_error = error as *const _;
        for _ in 0..2 {
            assert_eq!(attempt.prepare(), GuestSourceCallPhase::ReservationFailed);
            assert_eq!(attempt.launch(), GuestSourceCallPhase::ReservationFailed);
            assert_eq!(
                attempt.receive_ready(),
                GuestSourceCallPhase::ReservationFailed
            );
            assert_eq!(
                attempt.grant().await,
                GuestSourceCallPhase::ReservationFailed
            );
            assert_eq!(
                attempt.receive_completion(),
                GuestSourceCallPhase::ReservationFailed
            );
            assert_eq!(attempt.finish(), GuestSourceCallPhase::ReservationFailed);
            assert!(attempt.completion().is_none());
            assert_eq!(
                attempt.record_fact().await,
                GuestSourceCallPhase::ReservationFailed
            );
            assert!(attempt.recorded_fact().is_none());
            assert!(attempt.readiness().is_none());
            assert_eq!(
                attempt.publish_source_consumed(),
                GuestSourceCallPhase::ReservationFailed
            );
            assert!(attempt.source_consumption_error().is_none());
            assert_eq!(
                attempt.reservation_error().unwrap() as *const _,
                original_error
            );
        }
        assert_eq!(
            attempt.reserve().await,
            GuestSourceCallPhase::ReservationFailed
        );
        assert_eq!(
            attempt.reservation_error().unwrap() as *const _,
            original_error
        );
        assert_eq!(
            node.journal()
                .host_budget_held(&original.scope_id)
                .await
                .unwrap(),
            held
        );
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node
            .journal()
            .host_call_facts(&pending.hold().call_id)
            .await
            .unwrap()
            .is_empty());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert_eq!(
            format!("{attempt:?}"),
            "GuestSourceCall { private original attempt custody }"
        );
        let GuestSourceCallCustody::ReservationFailed(error) = attempt.into_custody() else {
            panic!("actual failure owner required")
        };
        assert!(std::ptr::eq(error.worker(), &worker));
        drop(error);
        assert!(!worker.execution_grant_attempted());
        assert!(!worker.execution_grant_published());
        let unpolled = worker.grant_execution();
        drop(unpolled);
        assert!(!worker.execution_grant_attempted());
        for _ in 0..2 {
            assert!(worker.grant_execution().await.is_err());
            assert!(worker.execution_grant_attempted());
            assert!(!worker.execution_grant_published());
        }
        assert_eq!(
            node.journal()
                .host_budget_held(&original.scope_id)
                .await
                .unwrap(),
            held
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        drop(pending);
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert!(stopped.exit_status().is_some());
        let returned = stopped.into_turn();
        assert_eq!(returned.scope().scope_id, original.scope_id);
        drop(returned);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert_eq!(
            node.journal()
                .host_budget_held(&original.scope_id)
                .await
                .unwrap(),
            held
        );
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn guest_turn_uncertainty_records_original_root_while_pending_and_child_loans_remain() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, active) =
        host_calls::active(&stub, "guest-loaned-uncertainty").await;
    let original = active.scope().clone();
    let root = reasonbraid_core::repository_root().unwrap();
    let profile = fixture.join("missing-uncertainty-provider.json");
    assert!(!profile.exists());
    let worker = active
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(
            missing_guest_config(&fixture)
                .prepare_source_broker_sources()
                .unwrap(),
        )
        .unwrap()
        .launch_source_broker(
            HostGuestCallPolicy::new(
                profile.strip_prefix(&root).unwrap().to_str().unwrap(),
                23456,
                host_calls::one(),
                1000,
            )
            .unwrap(),
            "target/private/certificate.pem".into(),
            std::time::Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    let pending = worker.turn().reserve_call(host_calls::one()).await.unwrap();
    let call = pending.hold().call_id.clone();
    let held = node
        .journal()
        .host_budget_held(&original.scope_id)
        .await
        .unwrap();
    for reason in [String::new(), "x".repeat(256 * 1024 + 1)] {
        assert!(worker.prepare_uncertainty(reason).is_err());
        assert!(worker.uncertainty().is_none());
    }
    assert!(node
        .journal()
        .host_budget_closure(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    let first = worker
        .prepare_uncertainty("original guest cleanup remains unresolved".into())
        .unwrap();
    assert!(!first.recorded());
    assert!(worker
        .prepare_uncertainty("replacement reason refused".into())
        .is_err());
    drop(first);
    let recorder = worker.uncertainty().unwrap();
    let other_view = worker.uncertainty().unwrap();
    // Both views reference the worker's one actual frozen intent. Concurrent
    // idempotent writes create neither a second transition nor a new Root.
    let (a, b) = tokio::join!(recorder.record(), other_view.record());
    a.unwrap();
    b.unwrap();
    assert!(recorder.recorded());
    assert!(other_view.recorded());
    let first = node
        .journal()
        .attempt_summary(&original.attempt_id)
        .await
        .unwrap();
    assert_eq!(first.status, "outcome_unknown");
    let evidence: Value = serde_json::from_str(first.evidence.as_ref().unwrap()).unwrap();
    assert_eq!(
        evidence["reason"],
        "original guest cleanup remains unresolved"
    );
    assert_eq!(evidence["host_scope_id"], original.scope_id);
    let history = node
        .journal()
        .attempt_history(&original.attempt_id)
        .await
        .unwrap();
    assert_eq!(
        history
            .iter()
            .filter(|entry| entry.to_status == "outcome_unknown")
            .count(),
        1
    );
    recorder.record().await.unwrap();
    assert!(worker.turn().reserve_call(host_calls::one()).await.is_err());
    assert_eq!(pending.hold().call_id, call);
    assert!(node
        .journal()
        .host_call_facts(&call)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        node.journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap(),
        held
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    drop(recorder);
    drop(other_view);
    drop(pending);
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    assert!(stopped.exit_status().is_some());
    let active = stopped.into_turn();
    assert_eq!(active.scope().scope_id, original.scope_id);
    assert_eq!(active.scope().attempt_id, original.attempt_id);
    assert_eq!(active.scope().binding, original.binding);
    assert_eq!(active.scope().deadline, original.deadline);
    let mut owned = active
        .prepare_uncertainty("later original owner after reaping".into())
        .unwrap();
    owned.record().await.unwrap();
    let after = node
        .journal()
        .attempt_summary(&original.attempt_id)
        .await
        .unwrap();
    assert_eq!(after.evidence, first.evidence);
    assert_eq!(after.updated_at, first.updated_at);
    assert_eq!(
        node.journal()
            .attempt_history(&original.attempt_id)
            .await
            .unwrap()
            .len(),
        history.len()
    );
    drop(owned);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn guest_producer_input_reservation_refuses_before_original_call_without_added_hold() {
    for source in [false, true] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, active) = host_calls::active(&stub, "producer-reserve").await;
        let original = active.scope().clone();
        let config = missing_guest_config(&fixture);
        let sources = if source {
            config.prepare_source_broker_sources().unwrap()
        } else {
            config.prepare_broker_sources().unwrap()
        };
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let profile = fixture.join("missing-reserve-provider.json");
        assert!(!profile.exists());
        let policy = HostGuestCallPolicy::new(
            profile.strip_prefix(&root).unwrap().to_str().unwrap(),
            23456,
            host_calls::one(),
            1000,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let worker = if source {
            prepared
                .launch_source_broker(policy, "target/private/certificate.pem".into(), deadline)
                .await
        } else {
            prepared
                .launch_broker(policy, "target/private/certificate.pem".into(), deadline)
                .await
        }
        .unwrap();
        let pending = worker.turn().reserve_call(host_calls::one()).await.unwrap();
        let before = node
            .journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap();
        assert_eq!(before, host_calls::one());
        for _ in 0..2 {
            let error = worker.reserve_producer_input().await.unwrap_err();
            assert!(matches!(
                &error,
                reasonbraid_node::GuestProducerReserveError::BeforeReserve(..)
            ));
            assert!(std::ptr::eq(error.worker(), &worker));
            assert_eq!(
                node.journal()
                    .host_budget_held(&original.scope_id)
                    .await
                    .unwrap(),
                before
            );
            worker.cancel_guest(); // compatible with existing original pending loan
        }
        assert!(node
            .journal()
            .host_call_facts(&pending.hold().call_id)
            .await
            .unwrap()
            .is_empty());
        drop(pending);
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
        let returned = stopped.into_turn();
        assert_eq!(returned.scope().scope_id, original.scope_id);
        assert_eq!(returned.scope().attempt_id, original.attempt_id);
        assert_eq!(returned.scope().binding, original.binding);
        assert_eq!(returned.scope().deadline, original.deadline);
        drop(returned);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert_eq!(
            node.journal()
                .host_budget_held(&original.scope_id)
                .await
                .unwrap(),
            before
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn guest_producer_input_refusal_retains_exact_pending_under_original_worker_loan() {
    for foreign in [false, true] {
        let stub = StubControlPlane::start().await;
        // Build unrelated ownership before starting the original running cut.
        // A foreign pending call must likewise be reserved before later setup;
        // retaining that actual owner never renews either turn's deadline.
        let (_other_fixture, other_node, other_local, other) =
            host_calls::active(&stub, "producer-input-foreign").await;
        let foreign_pending = if foreign {
            Some(other.reserve_call(host_calls::one()).await.unwrap())
        } else {
            None
        };
        let (fixture, node, local, active) = host_calls::active(&stub, "producer-input").await;
        let original = active.scope().clone();
        let sources = missing_guest_config(&fixture)
            .prepare_source_broker_sources()
            .unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let profile = fixture.join("missing-input-provider.json");
        assert!(!profile.exists());
        let worker = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap()
            .launch_source_broker(
                HostGuestCallPolicy::new(
                    profile.strip_prefix(&root).unwrap().to_str().unwrap(),
                    23456,
                    host_calls::one(),
                    1000,
                )
                .unwrap(),
                "target/private/certificate.pem".into(),
                std::time::Instant::now() + Duration::from_secs(5),
            )
            .await
            .unwrap();
        let pending = match foreign_pending {
            Some(pending) => pending,
            None => worker.turn().reserve_call(host_calls::one()).await.unwrap(),
        };
        let held = pending.hold().clone();
        // The real source broker is preparation-only. No original ready/call
        // has arrived, so this must retain custody on refusal, not fake a token.
        let (_, owner) = worker
            .prepare_producer_input(pending)
            .unwrap_err()
            .into_parts();
        worker.cancel_guest(); // shared operations remain legal during this loan
        assert_eq!(owner.hold().call_id, held.call_id);
        assert_eq!(owner.hold().scope_id, held.scope_id);
        assert_eq!(owner.hold().maximum, held.maximum);
        assert!(owner.offer().is_none());
        assert!(owner.check().is_err());
        // Preparation accepts no caller configuration and must not manufacture
        // readiness/call authority from this retained refusal owner.
        let (_, owner) = owner.prepare_fixture().unwrap_err().into_parts();
        assert_eq!(owner.hold().call_id, held.call_id);
        assert_eq!(owner.hold().scope_id, held.scope_id);
        assert_eq!(owner.hold().maximum, held.maximum);
        let (_, owner) = owner.prepare_fixture().unwrap_err().into_parts();
        assert_eq!(owner.hold().call_id, held.call_id);
        let pending = owner.into_pending();
        assert!(std::ptr::eq(
            pending.turn(),
            if foreign { &other } else { worker.turn() }
        ));
        let (_, repeated) = worker
            .prepare_producer_input(pending)
            .unwrap_err()
            .into_parts();
        assert_eq!(repeated.hold().call_id, held.call_id);
        assert_eq!(repeated.hold().scope_id, held.scope_id);
        assert_eq!(repeated.hold().maximum, held.maximum);
        let pending = repeated.into_pending();
        let journal = if foreign {
            other_node.journal()
        } else {
            node.journal()
        };
        assert!(journal
            .host_call_facts(&pending.hold().call_id)
            .await
            .unwrap()
            .is_empty());
        drop(pending);
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
        let returned = stopped.into_turn();
        assert_eq!(returned.scope().scope_id, original.scope_id);
        assert_eq!(returned.scope().attempt_id, original.attempt_id);
        assert_eq!(returned.scope().binding, original.binding);
        assert_eq!(returned.scope().deadline, original.deadline);
        drop(returned);
        drop(other);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert_eq!(other_local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(other_node
            .journal()
            .pending_events()
            .await
            .unwrap()
            .is_empty());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn bound_guest_source_broker_keeps_original_root_and_refuses_foreign_families() {
    for case in [
        "source",
        "broker-as-source",
        "source-as-broker",
        "source-as-legacy",
    ] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, active) = host_calls::active(&stub, case).await;
        let original = active.scope().clone();
        let config = missing_guest_config(&fixture);
        let sources = if case == "broker-as-source" {
            config.prepare_broker_sources().unwrap()
        } else {
            config.prepare_source_broker_sources().unwrap()
        };
        sources.check().unwrap();
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let root = reasonbraid_core::repository_root().unwrap();
        let profile = fixture.join("missing-source-provider.json");
        assert!(!profile.exists());
        let policy = HostGuestCallPolicy::new(
            profile.strip_prefix(&root).unwrap().to_str().unwrap(),
            23456,
            host_calls::one(),
            1000,
        )
        .unwrap();
        let result = match case {
            "source-as-legacy" => prepared.launch(deadline).await,
            "source-as-broker" => {
                prepared
                    .launch_broker(policy, "target/private/certificate.pem".into(), deadline)
                    .await
            }
            _ => {
                prepared
                    .launch_source_broker(policy, "target/private/certificate.pem".into(), deadline)
                    .await
            }
        };
        let (launched, owner) = match result {
            Ok(owner) => (true, owner),
            Err(error) => (false, error.into_parts().1),
        };
        if launched {
            // Keep the original pending turn loan while source-mode control
            // refuses missing inputs. No new producer or source lease is minted.
            let pending = owner.turn().reserve_call(host_calls::one()).await.unwrap();
            assert!(owner.receive_ready().is_err());
            owner.cancel_guest();
            assert_eq!(pending.hold().scope_id, original.scope_id);
            assert!(node
                .journal()
                .host_call_facts(&pending.hold().call_id)
                .await
                .unwrap()
                .is_empty());
            drop(pending);
        }
        assert!(owner.receive_execution_observation().is_err());
        assert!(owner.receive_execution_observation().is_err());
        assert!(owner.received_execution_observation().is_none());
        let stopped = owner.finish().unwrap();
        assert_eq!(launched, case == "source", "{case}");
        assert_eq!(stopped.was_started(), launched);
        if launched {
            assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
        } else {
            assert!(stopped.exit_status().is_none());
        }
        assert!(stopped.readiness().is_none());
        assert!(stopped.execution_observation().is_none());
        assert!(stopped.broker_call().is_none());
        assert!(stopped.broker_notice().is_none());
        assert!(!stopped.execution_grant_published());
        assert!(!stopped.uncertainty_recorded());
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, original.scope_id);
        assert_eq!(turn.scope().attempt_id, original.attempt_id);
        assert_eq!(turn.scope().binding, original.binding);
        assert_eq!(turn.scope().deadline, original.deadline);
        drop(turn);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn guest_control_remains_usable_during_original_pending_call_loan() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, active) = host_calls::active(&stub, "guest-control-loan").await;
    let original = active.scope().clone();
    let sources = missing_guest_config(&fixture)
        .prepare_broker_sources()
        .unwrap();
    let prepared = active
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap();
    let worker = prepared
        .launch_broker(
            HostGuestCallPolicy::new(
                "target/private/provider.json",
                23456,
                host_calls::one(),
                1000,
            )
            .unwrap(),
            "target/private/certificate.pem".into(),
            std::time::Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    let pending = worker.turn().reserve_call(host_calls::one()).await.unwrap();
    // The original provider call keeps its actual turn loan through control
    // cancellation/refusal; no copied scope can replace that custody.
    assert!(worker.receive_ready().is_err());
    assert!(worker
        .send_broker_notice(reasonbraid_node::GuestCallNoticeKind::Unknown)
        .is_err());
    worker.cancel_guest();
    assert_eq!(pending.hold().scope_id, original.scope_id);
    assert!(node
        .journal()
        .host_call_facts(&pending.hold().call_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    drop(pending);
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    assert!(!stopped.exit_status().unwrap().success());
    assert!(stopped.readiness().is_none());
    let turn = stopped.into_turn();
    assert_eq!(turn.scope().scope_id, original.scope_id);
    assert_eq!(turn.scope().attempt_id, original.attempt_id);
    assert_eq!(turn.scope().binding, original.binding);
    assert_eq!(turn.scope().deadline, original.deadline);
    drop(turn);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
}

fn decode_broker_in_python(frame: &[u8]) -> Value {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-I",
            "-B",
            "-S",
            "-c",
            r#"
import dataclasses,json,sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_guest_broker as broker
import harness_guest_worker as legacy
import harness_private_store as store
frame=sys.stdin.buffer.read(4101)
assert len(frame)>=4 and int.from_bytes(frame[:4],'big')==len(frame)-4
offer=broker.parse_offer(frame[4:])
try: legacy.parse_offer(frame[4:])
except store.Refused: pass
else: raise AssertionError('legacy worker accepted broker preparation')
print(json.dumps({'scope':offer.guest.scope_id,'profile':offer.provider.profile,
 'certificate':offer.provider.certificate,'port':offer.provider.port,
 'lifetime_ms':offer.provider.lifetime_ms,'maximum':dataclasses.asdict(offer.provider.maximum)}))
"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child.stdin.take().unwrap().write_all(frame);
    // Always consume the exact child before checking either result.
    let output = child.wait_with_output().unwrap();
    sent.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn missing_guest_config(fixture: &Fixture) -> HostGuestConfig {
    let root = reasonbraid_core::repository_root().unwrap();
    let profile = fixture.join("missing-runtime.json");
    assert!(!profile.exists());
    HostGuestConfig::new(
        profile.strip_prefix(&root).unwrap().to_str().unwrap(),
        fixture
            .join("no-artifacts")
            .strip_prefix(&root)
            .unwrap()
            .to_str()
            .unwrap(),
        1,
        // Ownership/refusal cases allow the same five-second startup window as
        // their caller. One second raced interpreter startup under concurrency;
        // explicit expiry controls and production cuts remain independent.
        5000,
    )
    .unwrap()
}

#[tokio::test]
async fn bound_guest_broker_startup_retains_original_custody_and_refuses_foreign_modes() {
    for case in [
        "broker",
        "legacy",
        "wrong-broker",
        "wrong-legacy",
        "closed",
        "bad-certificate",
    ] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, active) = host_calls::active(&stub, case).await;
        let original = active.scope().clone();
        let parent = active.parent().clone();
        let config = missing_guest_config(&fixture);
        let sources = if matches!(case, "legacy" | "wrong-broker") {
            config.prepare_sources().unwrap()
        } else {
            config.prepare_broker_sources().unwrap()
        };
        sources.check().unwrap();
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        if case == "broker" {
            let ready = serde_json::json!({
                "protocol":2,"kind":"guest_broker_ready","scope_id":original.scope_id,
            });
            let encoded = serde_json::to_vec(&ready).unwrap();
            assert_eq!(
                prepared
                    .parse_broker_readiness(&encoded)
                    .unwrap()
                    .scope_id(),
                original.scope_id
            );
            assert!(prepared.parse_readiness(&encoded).is_err());
            for (field, value) in [
                ("protocol", serde_json::json!(1)),
                ("protocol", serde_json::json!(2.0)),
                ("protocol", serde_json::json!(true)),
                ("kind", serde_json::json!("guest_ready")),
                ("scope_id", serde_json::json!("foreign")),
                ("grant", serde_json::json!(true)),
            ] {
                let mut invalid = ready.clone();
                invalid[field] = value;
                assert!(prepared
                    .parse_broker_readiness(&serde_json::to_vec(&invalid).unwrap())
                    .is_err());
            }
            for field in ["protocol", "kind", "scope_id"] {
                let mut invalid = ready.clone();
                invalid.as_object_mut().unwrap().remove(field);
                assert!(prepared
                    .parse_broker_readiness(&serde_json::to_vec(&invalid).unwrap())
                    .is_err());
            }
            let mut duplicate = encoded[..encoded.len() - 1].to_vec();
            duplicate.extend_from_slice(b",\"protocol\":2}");
            for invalid in [Vec::new(), vec![b' '; 4097], duplicate] {
                assert!(prepared.parse_broker_readiness(&invalid).is_err());
            }
        }
        if case == "closed" {
            node.journal()
                .close_host_budget_scope(&original.scope_id, UtcTimestamp::now())
                .await
                .unwrap();
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let result = if matches!(case, "legacy" | "wrong-legacy") {
            prepared.launch(deadline).await
        } else {
            let root = reasonbraid_core::repository_root().unwrap();
            let profile = fixture.join("missing-provider.json");
            let policy = HostGuestCallPolicy::new(
                profile.strip_prefix(&root).unwrap().to_str().unwrap(),
                23456,
                host_calls::one(),
                1000,
            )
            .unwrap();
            let certificate = if case == "bad-certificate" {
                "../foreign".to_string()
            } else {
                fixture
                    .join("certificate.pem")
                    .strip_prefix(&root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_string()
            };
            prepared.launch_broker(policy, certificate, deadline).await
        };
        let expected_start = matches!(case, "broker" | "legacy");
        let (launched, owner, launch_error) = match result {
            Ok(owner) => (true, owner, None),
            Err(error) => {
                let (cause, owner) = error.into_parts();
                (false, owner, Some(cause))
            }
        };
        let original_scope = owner.turn().scope().clone();
        let original_parent = owner.turn().parent().clone();
        if launched {
            // Actual fixed isolated child refuses absent protected inputs;
            // neither readiness attempt grants work or changes root custody.
            assert!(owner.receive_ready().is_err());
            assert!(owner.receive_ready().is_err());
        }
        let stopped = owner.finish().unwrap();
        assert_eq!(
            launched,
            expected_start,
            "{case}; launch error: {launch_error:?}; actual started: {}",
            stopped.was_started()
        );
        assert_eq!(stopped.was_started(), expected_start, "{case}");
        assert_eq!(original_scope.scope_id, original.scope_id);
        assert_eq!(original_scope.attempt_id, original.attempt_id);
        assert_eq!(original_scope.binding, original.binding);
        assert_eq!(original_scope.deadline, original.deadline);
        assert_eq!(original_parent, parent);
        assert!(stopped.readiness().is_none());
        if expected_start {
            assert!(!stopped.exit_status().unwrap().success());
        } else {
            assert!(stopped.exit_status().is_none());
        }
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, original.scope_id);
        assert_eq!(turn.scope().attempt_id, original.attempt_id);
        assert_eq!(turn.scope().binding, original.binding);
        assert_eq!(turn.scope().deadline, original.deadline);
        assert_eq!(turn.parent(), &parent);
        drop(turn);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&original.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn bound_guest_process_actual_fixed_refusal_reaps_and_returns_original_turn() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, active) = host_calls::active(&stub, "guest-fixed-process").await;
    let original = active.scope().clone();
    let parent = active.parent().clone();
    let sources = missing_guest_config(&fixture).prepare_sources().unwrap();
    let prepared = active
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap();
    let worker = prepared
        .launch(std::time::Instant::now() + Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(worker.turn().scope().scope_id, original.scope_id);
    let relative = worker.environment().unwrap().to_string();
    assert!(relative.starts_with("target/guest-workers/worker-"));
    let root = reasonbraid_core::repository_root().unwrap();
    let environment = root.join(&relative);
    let metadata = std::fs::metadata(&environment).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
    assert_eq!(metadata.dev(), std::fs::metadata(&root).unwrap().dev());
    // Actual isolated child refuses missing original profile before any VM/query.
    assert!(worker.receive_ready().is_err());
    assert!(worker.receive_ready().is_err());
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    assert!(!stopped.exit_status().unwrap().success());
    assert!(stopped.readiness().is_none());
    assert_eq!(stopped.environment(), Some(relative.as_str()));
    assert_eq!(stopped.scope().scope_id, original.scope_id);
    let turn = stopped.into_turn();
    assert_eq!(turn.scope().scope_id, original.scope_id);
    assert_eq!(turn.scope().attempt_id, original.attempt_id);
    assert_eq!(turn.scope().binding, original.binding);
    assert_eq!(turn.scope().deadline, original.deadline);
    assert_eq!(turn.parent(), &parent);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    drop(turn);
    assert!(environment.is_dir()); // retained, never deleted/rebound by cleanup
    super::host_process::assert_private_empty_cache(&environment);
    assert_eq!(local.consumed().await, host_calls::parent());
    let recovery = node.journal().recover(UtcTimestamp::now()).await.unwrap();
    assert!(recovery.safe_to_redeliver.is_empty());
    assert_eq!(recovery.now_ambiguous.len(), 1);
}

#[tokio::test]
async fn bound_guest_process_prestart_refusal_keeps_original_without_child_or_refund() {
    for case in ["expired", "closed"] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, active) = host_calls::active(&stub, case).await;
        let original = active.scope().clone();
        let sources = missing_guest_config(&fixture).prepare_sources().unwrap();
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        if case == "closed" {
            node.journal()
                .close_host_budget_scope(&original.scope_id, UtcTimestamp::now())
                .await
                .unwrap();
        }
        let deadline = if case == "expired" {
            std::time::Instant::now() - Duration::from_secs(1)
        } else {
            std::time::Instant::now() + Duration::from_secs(5)
        };
        let (_error, owner) = prepared.launch(deadline).await.unwrap_err().into_parts();
        assert_eq!(owner.turn().scope().scope_id, original.scope_id);
        if case == "expired" {
            assert!(owner.environment().is_none());
        }
        let stopped = owner.finish().unwrap();
        assert!(!stopped.was_started());
        assert!(stopped.exit_status().is_none());
        assert!(stopped.readiness().is_none());
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, original.scope_id);
        assert_eq!(turn.scope().attempt_id, original.attempt_id);
        assert_eq!(turn.scope().binding, original.binding);
        assert_eq!(turn.scope().deadline, original.deadline);
        drop(turn);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&original.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn bound_guest_startup_admission_rechecks_original_closure_and_revocation_without_new_facts()
{
    for case in ["closed", "revoked"] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, active) = host_calls::active(&stub, case).await;
        let original = active.scope().clone();
        let sources = HostGuestConfig::new(
            "target/private/runtime.json",
            "target/private/assets",
            1,
            1000,
        )
        .unwrap()
        .prepare_sources()
        .unwrap();
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        prepared.check_startup_admission().await.unwrap();
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&original.scope_id)
            .await
            .unwrap()
            .is_none());
        if case == "closed" {
            node.journal()
                .close_host_budget_scope(&original.scope_id, UtcTimestamp::now())
                .await
                .unwrap();
        } else {
            node.journal()
                .set_revocation_epoch_for(TENANT, 8)
                .await
                .unwrap();
        }
        // Metadata remains valid: admission, rather than source churn, refuses.
        prepared.check().unwrap();
        assert!(prepared.check_startup_admission().await.is_err(), "{case}");
        assert_eq!(prepared.scope().scope_id, original.scope_id);
        assert_eq!(prepared.scope().attempt_id, original.attempt_id);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&original.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        drop(prepared);
        assert_eq!(local.consumed().await, host_calls::parent());
    }
}

#[tokio::test]
async fn bound_guest_preparation_retains_original_turn_sources_and_fixed_program() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) =
        host_calls::active(&stub, "guest-prepared-original").await;
    let original = active.scope().clone();
    let parent = active.parent().clone();
    let elapsed = active.elapsed();
    let sources = HostGuestConfig::new(
        "target/private/runtime.json",
        "target/private/assets",
        1,
        1000,
    )
    .unwrap()
    .prepare_sources()
    .unwrap();
    let prepared = active
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap();
    prepared.check().unwrap();
    let frame = prepared.preparation_frame().unwrap();
    let size = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
    assert_eq!(size, frame.len() - 4);
    assert!(size <= 4096);
    assert_eq!(
        serde_json::from_slice::<Value>(&frame[4..]).unwrap(),
        serde_json::json!({
            "protocol": 1, "kind": "prepare_guest", "scope_id": original.scope_id,
            "runtime_profile": "target/private/runtime.json", "artifacts": "target/private/assets",
            "port": 1, "lifetime_ms": 1000,
        })
    );
    let policy = HostGuestCallPolicy::new(
        "target/private/provider.json",
        23456,
        host_calls::one(),
        1000,
    )
    .unwrap();
    let broker_frame = prepared
        .broker_preparation_frame(&policy, "target/private/certificate.pem")
        .unwrap();
    assert_eq!(
        u32::from_be_bytes(broker_frame[..4].try_into().unwrap()) as usize,
        broker_frame.len() - 4
    );
    assert_eq!(
        decode_broker_in_python(&broker_frame),
        serde_json::json!({
            "scope": original.scope_id, "profile": policy.provider_profile(),
            "certificate": "target/private/certificate.pem", "port": 23456, "lifetime_ms": 1000,
            "maximum": {"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":10,"request_bytes":32,"response_bytes":32},
        })
    );
    for certificate in ["/absolute", "../foreign", "target/private/provider.json"] {
        assert!(prepared
            .broker_preparation_frame(&policy, certificate)
            .is_err());
    }
    let too_long = HostGuestCallPolicy::new(
        "target/private/provider.json",
        23456,
        host_calls::one(),
        2000,
    )
    .unwrap();
    assert!(prepared
        .broker_preparation_frame(&too_long, "target/private/certificate.pem")
        .is_err());
    assert_eq!(prepared.preparation_frame().unwrap(), frame);
    // Same fixed lifecycle payload qualified from the Python preparation sender.
    let ready =
        serde_json::json!({"protocol": 1, "kind": "guest_ready", "scope_id": original.scope_id});
    let encoded = serde_json::to_vec(&ready).unwrap();
    let parsed = prepared.parse_readiness(&encoded).unwrap();
    assert_eq!(parsed.scope_id(), original.scope_id);
    assert!(!format!("{parsed:?}").contains(&original.scope_id));
    for (key, value) in [
        ("protocol", serde_json::json!(true)),
        ("protocol", serde_json::json!(1.0)),
        ("protocol", serde_json::json!(2)),
        ("protocol", serde_json::json!(256)),
        ("kind", serde_json::json!("ready")),
        ("kind", serde_json::json!(false)),
        ("scope_id", serde_json::json!("foreign")),
        ("scope_id", serde_json::json!(true)),
        ("scope_id", serde_json::json!(null)),
        ("command", serde_json::json!("untrusted")),
        ("calls", serde_json::json!(0)),
        ("authorized", serde_json::json!(true)),
    ] {
        let mut invalid = ready.clone();
        invalid[key] = value;
        assert!(prepared
            .parse_readiness(&serde_json::to_vec(&invalid).unwrap())
            .is_err());
    }
    for key in ["protocol", "kind", "scope_id"] {
        let mut invalid = ready.clone();
        invalid.as_object_mut().unwrap().remove(key);
        assert!(prepared
            .parse_readiness(&serde_json::to_vec(&invalid).unwrap())
            .is_err());
    }
    let mut duplicate = encoded[..encoded.len() - 1].to_vec();
    duplicate.extend_from_slice(b",\"protocol\":1}");
    for invalid in [
        Vec::new(),
        b"{}".to_vec(),
        b"null".to_vec(),
        b"\xff".to_vec(),
        vec![b' '; 4097],
        duplicate,
        [encoded.clone(), b"{}".to_vec()].concat(),
    ] {
        assert!(prepared.parse_readiness(&invalid).is_err());
    }
    assert_eq!(prepared.turn().node_id(), node.node_id());
    assert_eq!(prepared.scope().scope_id, original.scope_id);
    assert_eq!(prepared.scope().attempt_id, original.attempt_id);
    assert_eq!(prepared.scope().binding, original.binding);
    assert_eq!(prepared.scope().deadline, original.deadline);
    assert_eq!(prepared.turn().parent(), &parent);
    assert!(prepared.turn().elapsed() >= elapsed);
    assert!(!format!("{prepared:?}").contains(prepared.config().runtime_profile()));
    let pending = prepared
        .turn()
        .reserve_call(host_calls::one())
        .await
        .unwrap();
    assert!(std::ptr::eq(pending.turn(), prepared.turn()));
    assert_eq!(pending.hold().scope_id, original.scope_id);
    assert!(node
        .journal()
        .host_call_facts(&pending.hold().call_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    drop(pending);
    drop(prepared);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    let recovery = node.journal().recover(UtcTimestamp::now()).await.unwrap();
    assert!(recovery.safe_to_redeliver.is_empty());
    assert_eq!(recovery.now_ambiguous.len(), 1);
    assert_eq!(recovery.now_ambiguous[0].attempt_id, original.attempt_id);
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn original_serial_preparation_launch_retains_root_and_refuses_unqualified_inputs() {
    for case in ["missing", "mismatch", "zero", "closed"] {
        let stub = StubControlPlane::start().await;
        let limits = HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(if case == "zero" { 0 } else { 2 }),
                input_tokens: Some(20),
                output_tokens: Some(20),
                wall_clock_seconds: Some(30),
            },
            64,
            64,
        )
        .unwrap();
        let (fixture, node, local, active) =
            host_calls::active_with_limits(&stub, "serial-launch-refusal", limits).await;
        let original = active.scope().clone();
        let held = node
            .journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap();
        let config = missing_guest_config(&fixture);
        let sources = if case == "mismatch" {
            config.prepare_broker_sources().unwrap()
        } else {
            config.prepare_serial_broker_sources().unwrap()
        };
        let prepared = active
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        prepared.check_startup_admission().await.unwrap();
        if case == "closed" {
            node.journal()
                .close_host_budget_scope(&original.scope_id, UtcTimestamp::now())
                .await
                .unwrap();
            prepared.check().unwrap(); // Fresh admission, not source churn, refuses.
        }
        let policy = HostGuestCallPolicy::new(
            "target/private/provider.json",
            23456,
            host_calls::one(),
            1000,
        )
        .unwrap();
        let launched = prepared
            .launch_serial_broker(
                policy,
                "target/private/certificate.pem".into(),
                std::time::Instant::now() + Duration::from_secs(5),
            )
            .await;
        let worker = if case == "missing" {
            // Returning from launch consumed this actual fixed main's causal
            // preface and published strict preparation on original data pipes.
            let worker = launched.unwrap();
            assert!(worker.environment().is_some());
            assert!(worker.receive_ready().is_err());
            assert!(worker.grant_execution().await.is_err());
            assert!(worker.execution_grant_attempted());
            assert!(!worker.execution_grant_published());
            let error = worker.reserve_producer_input().await.unwrap_err();
            assert!(std::ptr::eq(error.worker(), &worker));
            assert!(matches!(
                error,
                reasonbraid_node::GuestProducerReserveError::BeforeReserve(..)
            ));
            drop(error);
            worker
        } else {
            let (error, worker) = launched.unwrap_err().into_parts();
            if case == "closed" {
                assert_eq!(error.kind(), std::io::ErrorKind::Other);
                let cause = error
                    .get_ref()
                    .and_then(|cause| cause.downcast_ref::<reasonbraid_node::HostBudgetError>());
                assert!(matches!(
                    cause,
                    Some(reasonbraid_node::HostBudgetError::Refused(
                        "host budget scope is closed"
                    ))
                ));
            } else {
                assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
            }
            if case == "mismatch" {
                assert!(worker.environment().is_none());
            }
            assert!(!worker.execution_grant_attempted());
            worker
        };
        assert_eq!(worker.turn().scope().scope_id, original.scope_id);
        assert_eq!(worker.turn().scope().attempt_id, original.attempt_id);
        assert_eq!(worker.turn().scope().binding, original.binding);
        assert_eq!(worker.turn().scope().deadline, original.deadline);
        assert!(!worker.execution_grant_published());
        assert!(worker.received_broker_call().is_none());
        let stopped = worker.finish().unwrap();
        assert_eq!(stopped.was_started(), case == "missing");
        if case == "missing" {
            assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
        } else {
            assert!(stopped.exit_status().is_none());
        }
        assert!(stopped.readiness().is_none());
        let returned = stopped.into_turn();
        assert_eq!(returned.scope().scope_id, original.scope_id);
        drop(returned);
        assert_eq!(
            node.journal()
                .host_budget_held(&original.scope_id)
                .await
                .unwrap(),
            held
        );
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&original.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn bound_serial_guest_preparation_keeps_original_root_and_strict_family() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) =
        host_calls::active(&stub, "serial-guest-prepared-original").await;
    let original = active.scope().clone();
    let parent = active.parent().clone();
    let sources = HostGuestConfig::new(
        "target/private/runtime.json",
        "target/private/assets",
        1,
        1000,
    )
    .unwrap()
    .prepare_serial_broker_sources()
    .unwrap();
    sources.check().unwrap();
    let prepared = active
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap();
    let held = node
        .journal()
        .host_budget_held(&original.scope_id)
        .await
        .unwrap();
    let policy = HostGuestCallPolicy::new(
        "target/private/provider.json",
        23456,
        host_calls::one(),
        1000,
    )
    .unwrap();
    let frame = prepared
        .serial_broker_preparation_frame(&policy, "target/private/certificate.pem")
        .unwrap();
    assert_eq!(
        u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
        frame.len() - 4
    );
    let value: Value = serde_json::from_slice(&frame[4..]).unwrap();
    assert_eq!(value["protocol"], 3);
    assert_eq!(value["kind"], "prepare_guest_serial_broker");
    assert_eq!(value["scope_id"], original.scope_id);
    assert_eq!(value["lifetime_ms"], 1000);
    assert_eq!(value["provider"]["maximum"]["calls"], 1);
    assert!(value.get("capacity").is_none());
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args([
            "-I",
            "-B",
            "-S",
            "-c",
            r#"
import sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
import harness_serial_broker as serial
import harness_guest_broker as broker
import harness_guest_worker as guest
import harness_private_store as store
frame=sys.stdin.buffer.read(4101)
assert int.from_bytes(frame[:4],'big')==len(frame)-4
offer=serial.parse_offer(frame[4:])
assert offer.guest.lifetime_ms==1000 and offer.provider.lifetime_ms==1000
assert offer.provider.profile=='target/private/provider.json'
assert offer.provider.maximum.calls==1 and offer.provider.maximum.request_bytes==32
for parse in (broker.parse_offer,guest.parse_offer):
 try: parse(frame[4:])
 except store.Refused: pass
 else: raise AssertionError('foreign family accepted serial preparation')
sys.stdout.buffer.write(serial.ready_frame(offer.guest.scope_id))
"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child.stdin.take().unwrap().write_all(&frame);
    let output = child.wait_with_output().unwrap();
    sent.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        u32::from_be_bytes(output.stdout[..4].try_into().unwrap()) as usize,
        output.stdout.len() - 4
    );
    let encoded = &output.stdout[4..];
    let ready = prepared.parse_serial_broker_readiness(encoded).unwrap();
    assert_eq!(ready.scope_id(), original.scope_id);
    assert!(!format!("{ready:?}").contains(&original.scope_id));
    assert!(prepared.parse_readiness(encoded).is_err());
    assert!(prepared.parse_broker_readiness(encoded).is_err());
    for (protocol, kind) in [(1, "guest_ready"), (2, "guest_broker_ready")] {
        let data = serde_json::to_vec(&serde_json::json!({
            "protocol":protocol,"kind":kind,"scope_id":original.scope_id,
        }))
        .unwrap();
        assert!(prepared.parse_serial_broker_readiness(&data).is_err());
        if protocol == 1 {
            prepared.parse_readiness(&data).unwrap();
        } else {
            prepared.parse_broker_readiness(&data).unwrap();
        }
    }
    let value: Value = serde_json::from_slice(encoded).unwrap();
    for (key, bad) in [
        ("protocol", json!(true)),
        ("protocol", json!(3.0)),
        ("protocol", json!(2)),
        ("kind", json!("guest_broker_ready")),
        ("scope_id", json!("foreign")),
        ("capacity", json!(8)),
        ("authorized", json!(true)),
    ] {
        let mut invalid = value.clone();
        invalid[key] = bad;
        assert!(prepared
            .parse_serial_broker_readiness(&serde_json::to_vec(&invalid).unwrap())
            .is_err());
    }
    for key in ["protocol", "kind", "scope_id"] {
        let mut invalid = value.clone();
        invalid.as_object_mut().unwrap().remove(key);
        assert!(prepared
            .parse_serial_broker_readiness(&serde_json::to_vec(&invalid).unwrap())
            .is_err());
    }
    let mut duplicate = encoded[..encoded.len() - 1].to_vec();
    duplicate.extend_from_slice(b",\"protocol\":3}");
    for invalid in [
        Vec::new(),
        b"null".to_vec(),
        b"\xff".to_vec(),
        vec![b' '; 4097],
        duplicate,
    ] {
        assert!(prepared.parse_serial_broker_readiness(&invalid).is_err());
    }
    for certificate in ["/absolute", "../foreign", "target/private/provider.json"] {
        assert!(prepared
            .serial_broker_preparation_frame(&policy, certificate)
            .is_err());
    }
    let too_long = HostGuestCallPolicy::new(
        "target/private/provider.json",
        23456,
        host_calls::one(),
        2000,
    )
    .unwrap();
    assert!(prepared
        .serial_broker_preparation_frame(&too_long, "target/private/certificate.pem")
        .is_err());
    prepared.check().unwrap();
    assert_eq!(prepared.scope().scope_id, original.scope_id);
    assert_eq!(prepared.scope().attempt_id, original.attempt_id);
    assert_eq!(prepared.scope().binding, original.binding);
    assert_eq!(prepared.scope().deadline, original.deadline);
    assert_eq!(prepared.turn().parent(), &parent);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert_eq!(
        node.journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap(),
        held
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    drop(prepared);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert_eq!(
        node.journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap(),
        held
    );
}

#[tokio::test]
async fn bound_guest_preparation_refusal_returns_original_owners_and_retains_root() {
    let stub = StubControlPlane::start().await;
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(25),
        },
        64,
        64,
    )
    .unwrap();
    let (_fixture, node, local, active) =
        host_calls::active_with_limits(&stub, "guest-prepared-over-wall", limits).await;
    let original = active.scope().clone();
    let parent = active.parent().clone();
    let elapsed = active.elapsed();
    let sources = HostGuestConfig::new(
        "target/private/runtime.json",
        "target/private/assets",
        1,
        30000,
    )
    .unwrap()
    .prepare_sources()
    .unwrap();
    let error = active
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap_err();
    let (error, control, sources) = error.into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(control.scope().scope_id, original.scope_id);
    assert_eq!(control.scope().attempt_id, original.attempt_id);
    assert_eq!(control.scope().binding, original.binding);
    assert_eq!(control.scope().deadline, original.deadline);
    assert_eq!(control.turn().parent(), &parent);
    assert!(control.turn().elapsed() >= elapsed);
    assert_eq!(sources.config().lifetime_ms(), 30000);
    sources.check().unwrap();
    assert_eq!(local.consumed().await, host_calls::parent());
    drop(sources);
    drop(control);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn bound_guest_turn_control_retains_original_root_and_fresh_call_binding() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) = host_calls::active(&stub, "guest-original-control").await;
    let original = active.scope().clone();
    let parent = active.parent().clone();
    let control = active.prepare_guest_control().unwrap();
    assert_eq!(control.node_id(), node.node_id());
    assert_eq!(control.scope().scope_id, original.scope_id);
    assert_eq!(control.scope().attempt_id, original.attempt_id);
    assert_eq!(control.scope().binding, original.binding);
    assert_eq!(control.scope().deadline, original.deadline);
    assert_eq!(control.turn().parent(), &parent);
    assert_eq!(local.consumed().await, host_calls::parent());
    let pending = control
        .turn()
        .reserve_call(host_calls::one())
        .await
        .unwrap();
    assert!(std::ptr::eq(pending.turn(), control.turn()));
    assert_eq!(pending.hold().scope_id, original.scope_id);
    let call = pending.hold().call_id.clone();
    assert!(node
        .journal()
        .host_call_facts(&call)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    drop(pending);
    drop(control);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    let recovery = node.journal().recover(UtcTimestamp::now()).await.unwrap();
    assert!(recovery.safe_to_redeliver.is_empty());
    assert_eq!(recovery.now_ambiguous.len(), 1);
    assert_eq!(recovery.now_ambiguous[0].attempt_id, original.attempt_id);
    assert!(stub.events().is_empty());
}
