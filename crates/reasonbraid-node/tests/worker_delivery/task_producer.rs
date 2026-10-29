//! Original task evidence stays on the actual root at spend boundaries.
use super::*;

async fn database(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}

async fn replace(conn: &mut sqlx::SqliteConnection, command: &str, payload: &str) {
    assert_eq!(
        sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
            .bind(payload)
            .bind(command)
            .execute(conn)
            .await
            .unwrap()
            .rows_affected(),
        1
    );
}

#[tokio::test]
async fn original_task_is_checked_inside_actual_hold_and_dispatch_transactions() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, task, raw) =
        task_control::active(&stub, "task-producer-lock").await;
    let turn = task.turn();
    let command = turn.scope().binding["command_id"].as_str().unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("replacement goal");
    let changed = changed.to_string();
    let db = database(&node).await;

    // The write is invisible until commit. Keep this exact reserve future
    // alive while it waits; it must inspect the command after acquiring SQL.
    let mut writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    replace(&mut writer, command, &changed).await;
    let mut reserve = Box::pin(turn.reserve_call(host_calls::one()));
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut reserve)
            .await
            .is_err()
    );
    writer.commit().await.unwrap();
    let error = reserve.await.unwrap_err();
    assert!(error
        .to_string()
        .contains("original task command payload changed"));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_holds")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 0);

    replace(&mut *db.acquire().await.unwrap(), command, &raw).await;
    let pending = turn.reserve_call(host_calls::one()).await.unwrap();
    let hold = pending.hold().clone();
    let mut writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    replace(&mut writer, command, &changed).await;
    let mut dispatch = Box::pin(pending.record_dispatch());
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut dispatch)
            .await
            .is_err()
    );
    writer.commit().await.unwrap();
    let (error, pending) = dispatch.await.unwrap_err().into_parts();
    assert!(error
        .to_string()
        .contains("original task command payload changed"));
    assert_eq!(pending.hold().call_id, hold.call_id);
    assert_eq!(pending.hold().scope_id, hold.scope_id);
    assert_eq!(pending.hold().maximum, hold.maximum);
    assert!(std::ptr::eq(pending.turn(), turn));
    assert!(node
        .journal()
        .host_call_facts(&hold.call_id)
        .await
        .unwrap()
        .is_empty());
    assert!(turn.reserve_call(host_calls::one()).await.is_err());
    assert_eq!(
        node.journal()
            .attempt_history(&turn.scope().attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    db.close().await;
}

#[tokio::test]
async fn discarding_task_wrapper_keeps_original_gates_and_generic_calls_stay_generic() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, task, raw) =
        task_control::active(&stub, "task-root-retained").await;
    let scope = task.scope().clone();
    let turn = task.into_turn();
    let (error, turn) = turn.prepare_guest_control().unwrap_err().into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("original task control required"));
    assert_eq!(turn.scope().scope_id, scope.scope_id);
    assert_eq!(turn.scope().deadline, scope.deadline);
    let db = database(&node).await;
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("edited after dropping typed task wrapper");
    replace(
        &mut *db.acquire().await.unwrap(),
        scope.binding["command_id"].as_str().unwrap(),
        &changed.to_string(),
    )
    .await;
    assert!(turn.reserve_call(host_calls::one()).await.is_err());
    assert_eq!(local.consumed().await, host_calls::parent());
    db.close().await;

    let (_fixture, node, local, generic) = host_calls::active(&stub, "generic-producer").await;
    let command = generic.scope().binding["command_id"].as_str().unwrap();
    let db = database(&node).await;
    let raw: String = sqlx::query_scalar("SELECT payload FROM commands WHERE command_id=?")
        .bind(command)
        .fetch_one(&db)
        .await
        .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("generic host work has no task input binding");
    replace(
        &mut *db.acquire().await.unwrap(),
        command,
        &changed.to_string(),
    )
    .await;
    let dispatched = generic
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .record_dispatch()
        .await
        .unwrap();
    assert!(std::ptr::eq(dispatched.turn(), &generic));
    assert_eq!(
        node.journal()
            .host_call_facts(&dispatched.hold().call_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    db.close().await;
}
