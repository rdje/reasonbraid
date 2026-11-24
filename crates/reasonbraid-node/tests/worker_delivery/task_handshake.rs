//! Original task/source matching and startup refusal before a child.
use super::*;
use reasonbraid_node::{HostGuestCallPolicy, HostGuestConfig};

fn config() -> HostGuestConfig {
    HostGuestConfig::new(
        "target/no-task-profile",
        "target/no-task-artifacts",
        1,
        1000,
    )
    .unwrap()
}

#[tokio::test]
async fn system_task_preparation_keeps_original_task_and_legacy_launch_closed() {
    let stub = StubControlPlane::start().await;
    let (_generic_fixture, _generic_node, _generic_local, generic) =
        host_calls::active(&stub, "system-task-source-generic").await;
    let sources = config().prepare_system_task_broker_sources().unwrap();
    let (error, generic, sources) = generic
        .prepare_guest_control()
        .unwrap()
        .prepare_system_task_worker(sources)
        .unwrap_err()
        .into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(generic.task_run().is_none());
    sources.check().unwrap();

    let (_fixture, node, local, task, _) =
        task_control::active(&stub, "system-task-source-original").await;
    let scope = task.scope().clone();
    let run = task.run().clone();
    let control = task.prepare_guest_control().unwrap();
    let (error, control, sources) = control
        .prepare_guest_worker(sources)
        .unwrap_err()
        .into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(control.task_run(), Some(&run));
    sources.check().unwrap();

    let (error, control, fixture_source) = control
        .prepare_system_task_worker(config().prepare_task_broker_sources().unwrap())
        .unwrap_err()
        .into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    fixture_source.check().unwrap();
    let copied = sources.config().clone().prepare_sources().unwrap();
    let (error, control, copied_source) = control
        .prepare_system_task_worker(copied)
        .unwrap_err()
        .into_parts();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert_eq!(control.scope().scope_id, scope.scope_id);
    assert_eq!(control.task_run(), Some(&run));
    copied_source.check().unwrap();

    let prepared = control.prepare_system_task_worker(sources).unwrap();
    prepared.check().unwrap();
    prepared.check_startup_admission().await.unwrap();
    assert_eq!(prepared.scope().scope_id, scope.scope_id);
    assert_eq!(prepared.scope().binding, scope.binding);
    let policy =
        HostGuestCallPolicy::new("target/no-provider-profile", 2, host_calls::one(), 1000).unwrap();
    let (_, worker) = prepared
        .launch_serial_broker(
            policy,
            "target/no-certificate".into(),
            std::time::Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap_err()
        .into_parts();
    let stopped = worker.finish().unwrap();
    assert!(!stopped.was_started());
    assert_eq!(stopped.task_run(), Some(&run));
    assert_eq!(stopped.into_turn().scope().scope_id, scope.scope_id);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(0)
    );
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn task_sources_require_original_task_and_strict_task_readiness() {
    let stub = StubControlPlane::start().await;
    let (_fixture, _node, _local, generic) = host_calls::active(&stub, "task-source-generic").await;
    let sources = config().prepare_task_broker_sources().unwrap();
    let cloned = sources.config().clone();
    let (_, generic, sources) = generic
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap_err()
        .into_parts();
    assert!(generic.task_run().is_none());
    sources.check().unwrap();

    let (_fixture, _node, _local, task, _) =
        task_control::active(&stub, "task-source-original").await;
    let scope = task.scope().scope_id.clone();
    let control = task.prepare_guest_control().unwrap();
    // A copied task configuration cannot make a legacy held script a task source.
    let (_, control, _) = control
        .prepare_guest_worker(cloned.prepare_sources().unwrap())
        .unwrap_err()
        .into_parts();
    let prepared = control.prepare_guest_worker(sources).unwrap();
    prepared.check_startup_admission().await.unwrap();
    let policy =
        HostGuestCallPolicy::new("target/no-provider-profile", 2, host_calls::one(), 1000).unwrap();
    let frame = prepared
        .serial_broker_preparation_frame(&policy, "target/no-certificate")
        .unwrap();
    let value: Value = serde_json::from_slice(&frame[4..]).unwrap();
    assert_eq!(value["protocol"], 4);
    assert_eq!(value["kind"], "prepare_guest_task_broker");
    assert_eq!(value["scope_id"], scope);
    assert!(value.get("work").is_none());
    let ready = json!({"protocol":4,"kind":"guest_task_broker_ready","scope_id":scope});
    prepared
        .parse_serial_broker_readiness(&serde_json::to_vec(&ready).unwrap())
        .unwrap();
    for (key, value) in [
        ("protocol", json!(3)),
        ("protocol", json!(true)),
        ("kind", json!("guest_serial_broker_ready")),
        ("scope_id", json!("foreign")),
        ("permit", json!(true)),
    ] {
        let mut changed = ready.clone();
        changed[key] = value;
        assert!(prepared
            .parse_serial_broker_readiness(&serde_json::to_vec(&changed).unwrap())
            .is_err());
    }
    let duplicate = format!("{{\"protocol\":4,\"protocol\":4,\"kind\":\"guest_task_broker_ready\",\"scope_id\":\"{scope}\"}}");
    assert!(prepared
        .parse_serial_broker_readiness(duplicate.as_bytes())
        .is_err());
    // Even matching prepared task/source cannot launch through a legacy mode.
    let (_, worker) = prepared
        .launch(std::time::Instant::now() + Duration::from_secs(5))
        .await
        .unwrap_err()
        .into_parts();
    let stopped = worker.finish().unwrap();
    assert!(!stopped.was_started());
    assert_eq!(stopped.into_turn().scope().scope_id, scope);
}

#[tokio::test]
async fn edited_original_task_refuses_actual_startup_before_child() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, task, raw) = task_control::active(&stub, "task-startup-edit").await;
    let scope = task.scope().clone();
    let prepared = task
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(config().prepare_task_broker_sources().unwrap())
        .unwrap();
    prepared.check_startup_admission().await.unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("changed after preparation");
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    let policy =
        HostGuestCallPolicy::new("target/no-provider-profile", 2, host_calls::one(), 1000).unwrap();
    let (error, worker) = prepared
        .launch_serial_broker(
            policy,
            "target/no-certificate".into(),
            std::time::Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap_err()
        .into_parts();
    assert!(error
        .to_string()
        .contains("original task command payload changed"));
    let stopped = worker.finish().unwrap();
    assert!(!stopped.was_started());
    assert_eq!(stopped.into_turn().scope().scope_id, scope.scope_id);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(0)
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
}
