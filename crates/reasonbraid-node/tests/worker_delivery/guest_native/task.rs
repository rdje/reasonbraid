//! Actual original Node-to-task worker startup; execution stays ungranted.
use super::*;

#[tokio::test]
#[ignore = "actual fixed task worker/runtime/image preparation and original Node pipes; explicitly qualified task artifacts required"]
async fn bound_native_task_original_input_ready_and_edited_grant_refusal() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, task, raw) = task_control::active(&stub, "native-task-input").await;
    let scope = task.scope().clone();
    let expected = task.run().encoded_payload().to_vec();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(
        &fixture,
        Some(
            b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n",
        ),
    );
    let key = fixture.join("secrets/api-key.json");
    let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
    assert!(synthetic["value"]
        .as_str()
        .unwrap()
        .starts_with("synthetic-node-"));
    std::fs::remove_file(key).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let prepared = task
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(
            native_config(&fixture, port, 15000)
                .prepare_task_broker_sources()
                .unwrap(),
        )
        .unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        host_calls::one(),
        2000,
    )
    .unwrap();
    let worker = prepared
        .launch_serial_broker(
            policy,
            relative(&root, &fixture.join("attempts/worker/certificate.pem")),
            Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    assert_eq!(worker.receive_ready().unwrap().scope_id(), scope.scope_id);
    assert!(!worker.execution_grant_attempted());
    let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(attempts.len(), 1);
    assert_eq!(
        std::fs::read(attempts[0].join("task-input.json")).unwrap(),
        expected
    );
    assert!(matches!(listener.accept(),Err(error) if error.kind()==std::io::ErrorKind::WouldBlock));

    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["objective"] = json!("edited after actual task readiness");
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    let error = worker.grant_execution().await.unwrap_err();
    assert!(error
        .to_string()
        .contains("original task command payload changed"));
    assert!(worker.execution_grant_attempted());
    assert!(!worker.execution_grant_published());
    assert!(worker.grant_execution().await.is_err());
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
    assert!(stopped.readiness().is_some());
    assert!(!stopped.execution_grant_published());
    assert!(stopped.execution_observation().is_none());
    let turn = stopped.into_turn();
    assert_eq!(turn.scope().scope_id, scope.scope_id);
    assert_eq!(turn.scope().deadline, scope.deadline);
    assert_eq!(
        std::fs::read(attempts[0].join("task-input.json")).unwrap(),
        expected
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
    println!("original task input {} bytes staged before Ready4 across actual Node pipes/fixed worker; edited original work refuses once-only execution, no grant/VM/provider/call hold, exact original child cleanup and full parent charge retained",expected.len());
}
