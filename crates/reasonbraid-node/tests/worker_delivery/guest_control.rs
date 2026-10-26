//! Actual original Node/local/journal custody, no worker or VM launch.
use super::*;
use reasonbraid_node::{HostBudgetLimits, HostGuestConfig};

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
                .close_host_budget_scope(&original.scope_id, Utc::now())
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
    let recovery = node.journal().recover(Utc::now()).await.unwrap();
    assert!(recovery.safe_to_redeliver.is_empty());
    assert_eq!(recovery.now_ambiguous.len(), 1);
    assert_eq!(recovery.now_ambiguous[0].attempt_id, original.attempt_id);
    assert!(stub.events().is_empty());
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
    let recovery = node.journal().recover(Utc::now()).await.unwrap();
    assert!(recovery.safe_to_redeliver.is_empty());
    assert_eq!(recovery.now_ambiguous.len(), 1);
    assert_eq!(recovery.now_ambiguous[0].attempt_id, original.attempt_id);
    assert!(stub.events().is_empty());
}
