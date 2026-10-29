//! Actual original root binding/start/cancellation, no guest or source launch.
use super::*;
use reasonbraid_adapter::RunRequest;
use reasonbraid_node::{
    prepare_guest_fixture, GuestFixturePhase, PreparedHostTurn, GUEST_FIXTURE_PROFILE,
};

fn request(owner: &PreparedHostTurn) -> RunRequest {
    RunRequest {
        payload: json!({"kind":"guest_fixture","profile":GUEST_FIXTURE_PROFILE,"version":1}),
        deadline: Some(owner.scope().deadline),
        budget_hint: None,
    }
}

#[tokio::test]
async fn bound_guest_fixture_attachment_keeps_original_root_and_once_only_start() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, mut owner) = host_start::prepared(&stub, "guest-attachment").await;
    let scope = owner.scope().clone();
    let parent = owner.parent().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let history = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    for case in ["operation", "deadline", "intent"] {
        let mut changed = request(&owner);
        let supplied_operation = if case == "operation" {
            "foreign"
        } else {
            operation
        };
        if case == "deadline" {
            changed.deadline = Some(scope.deadline + chrono::Duration::milliseconds(1));
        }
        if case == "intent" {
            changed.payload = json!({"prompt":"arbitrary goal"});
        }
        let error = prepare_guest_fixture(owner, &changed, supplied_operation).unwrap_err();
        let (error, returned) = error.into_parts();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(returned.scope().scope_id, scope.scope_id);
        assert_eq!(returned.scope().binding, scope.binding);
        assert_eq!(returned.parent(), &parent);
        assert_eq!(local.consumed().await, parent.dimensions);
        assert_eq!(
            node.journal()
                .attempt_history(&scope.attempt_id)
                .await
                .unwrap(),
            history
        );
        owner = returned;
    }
    let mut original_request = request(&owner);
    let mut attached = prepare_guest_fixture(owner, &original_request, operation).unwrap();
    original_request.deadline = None;
    original_request.payload = json!({"prompt":"changed after binding"});
    assert_eq!(attached.run().deadline(), scope.deadline);
    assert_eq!(attached.phase(), GuestFixturePhase::Prepared);
    assert!(attached.prepared_turn().is_some());
    assert!(attached.active_turn().is_none());
    assert!(attached.start_elapsed().is_none());
    assert_eq!(attached.begin().await, GuestFixturePhase::Active);
    assert_eq!(attached.begin().await, GuestFixturePhase::Active);
    assert!(attached.start_error().is_none());
    assert!(attached.prepared_turn().is_none());
    assert_eq!(attached.active_turn().unwrap().parent(), &parent);
    assert_eq!(local.consumed().await, parent.dimensions);
    assert_eq!(
        node.journal()
            .attempts_for_operation(operation)
            .await
            .unwrap()
            .len(),
        1
    );
    let after = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    assert_eq!(after.len(), history.len() + 1);
    assert_eq!(after.last().unwrap().to_status, "dispatched");
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(0)
    );
    let active = attached.into_active().unwrap();
    assert_eq!(active.scope().binding, scope.binding);
    assert_eq!(active.parent(), &parent);
    assert!(!active.elapsed().is_zero());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn bound_guest_fixture_start_refusal_and_cancellation_retain_original_custody() {
    for case in ["revoked", "canceled"] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, owner) = host_start::prepared(&stub, case).await;
        let scope = owner.scope().clone();
        let parent = owner.parent().clone();
        let original_request = request(&owner);
        let mut attached = prepare_guest_fixture(
            owner,
            &original_request,
            scope.binding["operation_id"].as_str().unwrap(),
        )
        .unwrap();
        let expected;
        if case == "revoked" {
            node.journal()
                .set_revocation_epoch_for(TENANT, 8)
                .await
                .unwrap();
            assert_eq!(attached.begin().await, GuestFixturePhase::StartFailed);
            let first = attached.start_error().unwrap().to_string();
            assert_eq!(attached.begin().await, GuestFixturePhase::StartFailed);
            assert_eq!(attached.start_error().unwrap().to_string(), first);
            expected = GuestFixturePhase::StartFailed;
        } else {
            let pool = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let transaction = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
            // The actual write lock prevents the start transaction from completing.
            assert!(
                tokio::time::timeout(Duration::from_millis(20), attached.begin())
                    .await
                    .is_err()
            );
            assert_eq!(attached.phase(), GuestFixturePhase::Starting);
            assert!(
                attached.start_error().is_none(),
                "no invented consumed failure"
            );
            transaction.rollback().await.unwrap();
            assert_eq!(
                attached.begin().await,
                GuestFixturePhase::Starting,
                "canceled start is not retried"
            );
            pool.close().await;
            expected = GuestFixturePhase::Starting;
        }
        assert!(attached.start_elapsed().is_some());
        assert!(attached.active_turn().is_none());
        let retained = attached.into_active().unwrap_err();
        assert_eq!(retained.phase(), expected);
        assert_eq!(retained.prepared_turn().unwrap().parent(), &parent);
        assert_eq!(retained.scope().binding, scope.binding);
        assert_eq!(
            node.journal()
                .attempt_summary(&scope.attempt_id)
                .await
                .unwrap()
                .status,
            "prepared"
        );
        assert!(node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(local.consumed().await, parent.dimensions);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(0)
        );
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
    }
}
