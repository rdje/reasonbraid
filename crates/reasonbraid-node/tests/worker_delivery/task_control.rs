//! Original task/control data custody; no fixed task worker or VM starts.
use super::*;
use reasonbraid_node::{
    prepare_guest_task, ActiveGuestTask, GuestTaskPhase, GuestTaskRun, HostGuestConfig,
};
use std::sync::Arc;

fn assert_scope(
    actual: &reasonbraid_node::HostBudgetScope,
    expected: &reasonbraid_node::HostBudgetScope,
) {
    assert_eq!(actual.scope_id, expected.scope_id);
    assert_eq!(actual.attempt_id, expected.attempt_id);
    assert_eq!(actual.binding, expected.binding);
    assert_eq!(actual.limits, expected.limits);
    assert_eq!(actual.deadline, expected.deadline);
}

pub(super) async fn active(
    stub: &StubControlPlane,
    tag: &str,
) -> (Fixture, Node, Arc<LocalBudget>, ActiveGuestTask, String) {
    let (fixture, node, local, original, work, raw) = task_binding::prepared(stub, tag, None).await;
    let request = GuestTaskRun::from_work(&work, original.scope().deadline.into())
        .unwrap()
        .request();
    let operation = original.scope().binding["operation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut attachment = prepare_guest_task(original, &request, &operation)
        .unwrap()
        .attach();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    (fixture, node, local, attachment.into_active().unwrap(), raw)
}

#[tokio::test]
async fn original_task_control_retains_input_and_refuses_legacy_worker_fallback() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, task, raw) = active(&stub, "task-control").await;
    let scope = task.scope().clone();
    let run = task.run().clone();
    let control = task.prepare_guest_control().unwrap();
    assert_eq!(control.task_run(), Some(&run));
    control.check_original_task().await.unwrap();
    let frames = control.task_input_frames().unwrap();
    assert_eq!(frames.len(), 1);
    let row: Value = serde_json::from_slice(&frames[0][4..]).unwrap();
    assert_eq!(row["scope_id"], scope.scope_id);
    let decoded: Vec<u8> = row["data_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    assert_eq!(decoded, run.encoded_payload());
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("replacement goal cannot replace original");
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    assert!(control.check_original_task().await.is_err());
    assert_eq!(
        control.task_input_frames().unwrap(),
        frames,
        "frame data is no fresh permit"
    );
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(&raw)
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    node.journal()
        .set_revocation_epoch_for(TENANT, 8)
        .await
        .unwrap();
    assert!(control.check_original_task().await.is_err());
    node.journal()
        .set_revocation_epoch_for(TENANT, 7)
        .await
        .unwrap();
    control.check_original_task().await.unwrap();
    let sources = HostGuestConfig::new(
        "target/no-task-profile",
        "target/no-task-artifacts",
        1,
        1000,
    )
    .unwrap()
    .prepare_serial_broker_sources()
    .unwrap();
    let (error, control, _sources) = control
        .prepare_guest_worker(sources)
        .unwrap_err()
        .into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("fixed task worker"));
    let task = control.into_task().unwrap();
    assert_scope(task.scope(), &scope);
    assert_eq!(task.run(), &run);
    task.check_original().await.unwrap();
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn canceled_inspection_retains_task_control_and_generic_control_has_no_task_origin() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, task, _) = active(&stub, "task-control-cancel").await;
    let scope = task.scope().clone();
    let control = task.prepare_guest_control().unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(30), control.check_original_task())
            .await
            .is_err()
    );
    assert_scope(control.scope(), &scope);
    assert!(control.task_run().is_some());
    writer.rollback().await.unwrap();
    db.close().await;
    control.check_original_task().await.unwrap();
    control.into_task().unwrap().check_original().await.unwrap();
    assert_eq!(local.consumed().await, host_calls::parent());

    let (_fixture, _node, _local, generic) = host_calls::active(&stub, "generic-no-task").await;
    let generic = generic.prepare_guest_control().unwrap();
    assert!(generic.task_run().is_none());
    assert!(generic.task_input_frames().is_err());
    assert!(generic.check_original_task().await.is_err());
    let generic = generic.into_task().unwrap_err();
    let sources = HostGuestConfig::new(
        "target/no-generic-profile",
        "target/no-generic-artifacts",
        1,
        1000,
    )
    .unwrap()
    .prepare_serial_broker_sources()
    .unwrap();
    let prepared = generic.prepare_guest_worker(sources).unwrap();
    prepared.check_startup_admission().await.unwrap();
}
