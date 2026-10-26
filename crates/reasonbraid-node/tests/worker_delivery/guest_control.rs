//! Actual original Node/local/journal custody, no worker or VM launch.
use super::*;
use reasonbraid_node::{HostBudgetLimits, HostGuestConfig};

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
