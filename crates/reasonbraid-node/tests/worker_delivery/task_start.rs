//! Atomic original task marker and retained cancellation/error custody.
use super::*;
use reasonbraid_node::{prepare_guest_task, GuestTaskPhase, GuestTaskRun};

#[tokio::test]
async fn original_task_start_commits_once_and_retains_active_task_evidence() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, original, work, raw) =
        task_binding::prepared(&stub, "task-start", None).await;
    let scope = original.scope().clone();
    let parent = original.parent().clone();
    let request = GuestTaskRun::from_work(&work, scope.deadline.into())
        .unwrap()
        .request();
    let prepared = prepare_guest_task(
        original,
        &request,
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap();
    prepared.check_original().await.unwrap();
    let mut attachment = prepared.attach();
    assert!(attachment.start_elapsed().is_none());
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    assert!(attachment.prepared_turn().is_none());
    assert!(attachment.start_error().is_none());
    assert_eq!(attachment.active_turn().unwrap().parent(), &parent);
    let elapsed = attachment.start_elapsed().unwrap();
    let active = attachment.into_active().unwrap();
    assert!(active.run().matches_work_data(&work));
    assert_eq!(active.scope().binding, scope.binding);
    assert!(active.turn().elapsed() >= elapsed);
    active.check_original().await.unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("edited active goal");
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    assert!(active.check_original().await.is_err());
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    active.check_original().await.unwrap();
    let history = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].to_status, "dispatched");
    assert_eq!(local.consumed().await, parent.dimensions);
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
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    let original_turn = active.into_turn();
    assert_eq!(original_turn.scope().binding, scope.binding);
}

#[tokio::test]
async fn earlier_task_inspection_cannot_authorize_changed_work_or_revocation() {
    for case in ["payload", "epoch"] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, original, work, raw) =
            task_binding::prepared(&stub, case, None).await;
        let scope = original.scope().clone();
        let request = GuestTaskRun::from_work(&work, scope.deadline.into())
            .unwrap()
            .request();
        let prepared = prepare_guest_task(
            original,
            &request,
            scope.binding["operation_id"].as_str().unwrap(),
        )
        .unwrap();
        prepared.check_original().await.unwrap();
        let mut attachment = prepared.attach();
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        if case == "payload" {
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("replacement after inspection");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
        } else {
            node.journal()
                .set_revocation_epoch_for(TENANT, 8)
                .await
                .unwrap();
        }
        assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
        let cause = attachment.start_error().unwrap().to_string();
        assert!(cause.contains(if case == "payload" {
            "original task command payload changed"
        } else {
            "host cached allow is stale"
        }));
        let elapsed = attachment.start_elapsed().unwrap();
        // Repair the current inputs: the original failed start still cannot retry.
        sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
            .bind(&raw)
            .bind(scope.binding["command_id"].as_str().unwrap())
            .execute(&db)
            .await
            .unwrap();
        node.journal()
            .set_revocation_epoch_for(TENANT, 7)
            .await
            .unwrap();
        db.close().await;
        assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
        assert_eq!(attachment.start_error().unwrap().to_string(), cause);
        assert!(attachment.start_elapsed().unwrap() >= elapsed);
        assert!(attachment.active_turn().is_none());
        assert_eq!(
            attachment.prepared_turn().unwrap().scope().binding,
            scope.binding
        );
        let returned = attachment.into_active().unwrap_err();
        assert_eq!(returned.phase(), GuestTaskPhase::StartFailed);
        assert!(node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn canceled_task_begin_retains_first_clock_and_original_preparation_without_retry() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, original, work, _) =
        task_binding::prepared(&stub, "task-start-cancel", None).await;
    let scope = original.scope().clone();
    let request = GuestTaskRun::from_work(&work, scope.deadline.into())
        .unwrap()
        .request();
    let prepared = prepare_guest_task(
        original,
        &request,
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap();
    let mut attachment = prepared.attach();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(30), attachment.begin())
            .await
            .is_err()
    );
    assert_eq!(attachment.phase(), GuestTaskPhase::Starting);
    let elapsed = attachment.start_elapsed().unwrap();
    assert!(
        attachment.start_error().is_none(),
        "cancellation is not a fabricated storage result"
    );
    writer.rollback().await.unwrap();
    db.close().await;
    assert_eq!(attachment.begin().await, GuestTaskPhase::Starting);
    assert!(attachment.start_elapsed().unwrap() >= elapsed);
    let retained = attachment.into_active().unwrap_err();
    assert_eq!(
        retained.prepared_turn().unwrap().scope().binding,
        scope.binding
    );
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "prepared"
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());
}
