//! Actual original Node task terminal association, not task execution proof.
use super::*;
use reasonbraid_node::HostTurnOutcome;

async fn database(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn original_task_terminal_refuses_edit_during_sql_wait_and_retries_same_owner() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, task, raw) =
        task_control::active(&stub, "task-terminal-edit").await;
    let scope = task.scope().clone();
    // This trusted caller supplies a synthetic known outcome to exercise storage.
    // Automatic joined-task completion is a separate contract/test owner.
    let mut finishing = task
        .into_turn()
        .prepare_finish(HostTurnOutcome::Completed {
            content: "original opaque task answer".into(),
        })
        .unwrap();
    let seconds = finishing.whole_turn_seconds();
    let db = database(&node).await;
    let closure = node
        .journal()
        .close_host_budget_scope(&scope.scope_id, UtcTimestamp::now())
        .await
        .unwrap();
    let command = scope.binding["command_id"].as_str().unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("replacement must not receive the earlier answer");
    let mut writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(command)
        .execute(&mut *writer)
        .await
        .unwrap();
    let mut finishing_call = Box::pin(finishing.finish());
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut finishing_call)
            .await
            .is_err()
    );
    writer.commit().await.unwrap();
    let refused = finishing_call.await;
    assert!(
        refused.is_err(),
        "a replaced task cannot receive the original terminal answer"
    );
    assert!(refused
        .unwrap_err()
        .to_string()
        .contains("original task command payload changed"));
    assert!(!finishing.locally_settled());
    assert!(finishing.receipt().is_none());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(
        node.journal()
            .host_budget_closure(&scope.scope_id)
            .await
            .unwrap(),
        Some(closure)
    );
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(command)
        .execute(&db)
        .await
        .unwrap();
    // New-spend eligibility is deliberately gone. Cleanup still uses the same
    // captured command and frozen outcome, without cached-admission renewal.
    sqlx::query("UPDATE tenant_epochs SET epoch=epoch+1")
        .execute(&db)
        .await
        .unwrap();
    let receipt = finishing.finish().await.unwrap().clone();
    assert_eq!(receipt.whole_turn_seconds(), seconds);
    assert_eq!(
        receipt.outcome(),
        &HostTurnOutcome::Completed {
            content: "original opaque task answer".into()
        }
    );
    assert_eq!(receipt.event().payload["command_id"], command);
    assert!(finishing.locally_settled());
    assert_eq!(local.consumed().await, receipt.charge());
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    assert_eq!(
        finishing.finish().await.unwrap().event().event_id,
        receipt.event().event_id
    );
    assert_eq!(local.consumed().await, receipt.charge());
    assert!(stub.events().is_empty());
    db.close().await;
}

#[tokio::test]
async fn canceled_task_terminal_keeps_frozen_intent_and_finishes_after_original_cut() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, work, _raw) = task_binding::prepared_with_lifetime(
        &stub,
        "task-terminal-cancel",
        None,
        std::time::Duration::from_millis(250),
    )
    .await;
    let scope = prepared.scope().clone();
    let run = reasonbraid_node::GuestTaskRun::from_work(&work, scope.deadline).unwrap();
    let mut attachment = reasonbraid_node::prepare_guest_task(
        prepared,
        &run.request(),
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap()
    .attach();
    assert_eq!(
        attachment.begin().await,
        reasonbraid_node::GuestTaskPhase::Active
    );
    let mut finishing = attachment
        .into_active()
        .unwrap()
        .into_turn()
        .prepare_finish(HostTurnOutcome::FailedKnown {
            reason: "synthetic trusted late cleanup".into(),
        })
        .unwrap();
    let seconds = finishing.whole_turn_seconds();
    node.journal()
        .close_host_budget_scope(&scope.scope_id, UtcTimestamp::now())
        .await
        .unwrap();
    let db = database(&node).await;
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(30), finishing.finish())
            .await
            .is_err()
    );
    writer.rollback().await.unwrap();
    assert!(finishing.receipt().is_none());
    assert!(!finishing.locally_settled());
    assert_eq!(local.consumed().await, host_calls::parent());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(UtcTimestamp::now() > scope.deadline);
    sqlx::query("UPDATE tenant_epochs SET epoch=epoch+1")
        .execute(&db)
        .await
        .unwrap();
    let first = finishing.finish().await.unwrap().clone();
    assert_eq!(first.whole_turn_seconds(), seconds);
    assert!(finishing.locally_settled());
    assert_eq!(local.consumed().await, first.charge());
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    let replay = finishing.finish().await.unwrap();
    assert_eq!(replay.event().event_id, first.event().event_id);
    assert_eq!(replay.recorded_at(), first.recorded_at());
    assert_eq!(replay.outcome(), first.outcome());
    assert_eq!(local.consumed().await, first.charge());
    assert!(stub.events().is_empty());
    db.close().await;
}
