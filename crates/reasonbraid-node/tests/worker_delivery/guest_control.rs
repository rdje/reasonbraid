//! Actual original Node/local/journal custody, no worker or VM launch.
use super::*;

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
