//! Actual original system Task startup and joined stop, without an execution grant.
use super::*;
use reasonbraid_node::HostGuestSystemCallPolicy;

#[tokio::test]
#[ignore = "actual fixed system Task child/runtime/image and original Node serial pipes; explicitly qualified Task artifacts required"]
async fn bound_native_system_task_original_ready_and_preparation_failure_cleanup() {
    for case in ["ready-stop", "missing-runtime"] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, task, _) = task_control::active(&stub, case).await;
        let scope = task.scope().clone();
        let run = task.run().clone();
        let expected = run.encoded_payload().to_vec();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture, None);
        let key = fixture.join("secrets/api-key.json");
        let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
        assert!(synthetic["value"]
            .as_str()
            .unwrap()
            .starts_with("synthetic-node-"));
        std::fs::remove_file(&key).unwrap();
        let profile = fixture.join("provider.json");
        let mut settings: Value =
            serde_json::from_slice(&std::fs::read(&profile).unwrap()).unwrap();
        // Controlled system-profile metadata only: no valid key or provider call.
        settings["endpoint"] = json!("https://api.example.com/v1/responses");
        std::fs::write(&profile, serde_json::to_vec(&settings).unwrap()).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut guest = native_config(&fixture, port, 15000);
        if case == "missing-runtime" {
            guest = HostGuestConfig::new(
                &relative(&root, &fixture.join("missing-system-task-runtime.json")),
                guest.artifacts(),
                port,
                15000,
            )
            .unwrap();
        }
        let prepared = task
            .prepare_guest_control()
            .unwrap()
            .prepare_system_task_worker(guest.prepare_system_task_broker_sources().unwrap())
            .unwrap();
        let policy =
            HostGuestSystemCallPolicy::new(&relative(&root, &profile), host_calls::one(), 2000)
                .unwrap();
        let worker = prepared
            .launch_system_task_broker(policy, Instant::now() + Duration::from_secs(5))
            .await
            .unwrap();
        let ready = worker.receive_ready();
        if case == "missing-runtime" {
            assert!(ready.is_err());
        } else {
            assert_eq!(ready.unwrap().scope_id(), scope.scope_id);
        }
        assert!(!worker.execution_grant_attempted());
        assert!(!worker.execution_grant_published());
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert_eq!(stopped.task_run(), Some(&run));
        assert!(stopped.task_answer().is_none());
        assert!(!stopped.execution_grant_published());
        assert!(stopped.broker_call().is_none());
        assert!(stopped.execution_observation().is_none());
        if case == "missing-runtime" {
            assert!(stopped.readiness().is_none());
            assert!(!stopped.exit_status().unwrap().success());
        } else {
            assert!(stopped.readiness().is_some());
            assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
            let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(attempts.len(), 1);
            assert_eq!(
                std::fs::read(attempts[0].join("task-input.json")).unwrap(),
                expected
            );
        }
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, scope.scope_id);
        assert_eq!(turn.scope().binding, scope.binding);
        assert_eq!(turn.scope().deadline, scope.deadline);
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
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!key.exists());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        println!("original system Task {case}: fixed child/causal clock/Task4/Ready5 or preparation refusal and actual joined cleanup; original scope/cut/full parent and one boundary retained, no execution grant/call/terminal");
    }
}

#[tokio::test]
#[ignore = "actual fixed system Task readiness/fresh original execution grant and joined cancellation; explicitly qualified Task artifacts required"]
async fn bound_native_system_task_fresh_execution_grant_and_refusals() {
    for case in [
        "published-once",
        "without-ready",
        "edited-task",
        "revoked",
        "closed-root",
        "expired-work",
    ] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, task, raw) = task_control::active(&stub, case).await;
        let scope = task.scope().clone();
        let run = task.run().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture, None);
        let key = fixture.join("secrets/api-key.json");
        let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
        assert!(synthetic["value"]
            .as_str()
            .unwrap()
            .starts_with("synthetic-node-"));
        std::fs::remove_file(&key).unwrap();
        let profile = fixture.join("provider.json");
        let mut settings: Value =
            serde_json::from_slice(&std::fs::read(&profile).unwrap()).unwrap();
        settings["endpoint"] = json!("https://api.example.com/v1/responses");
        std::fs::write(&profile, serde_json::to_vec(&settings).unwrap()).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let guest = native_config(&fixture, listener.local_addr().unwrap().port(), 5000);
        let prepared = task
            .prepare_guest_control()
            .unwrap()
            .prepare_system_task_worker(guest.prepare_system_task_broker_sources().unwrap())
            .unwrap();
        let policy =
            HostGuestSystemCallPolicy::new(&relative(&root, &profile), host_calls::one(), 2000)
                .unwrap();
        let worker = prepared
            .launch_system_task_broker(policy, Instant::now() + Duration::from_secs(5))
            .await
            .unwrap();
        if case != "without-ready" {
            assert_eq!(worker.receive_ready().unwrap().scope_id(), scope.scope_id);
        }
        match case {
            "edited-task" => {
                let db = sqlx::SqlitePool::connect_with(
                    sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
                )
                .await
                .unwrap();
                let mut changed: Value = serde_json::from_str(&raw).unwrap();
                changed["objective"] = json!("replacement after original system Ready5");
                sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                    .bind(changed.to_string())
                    .bind(scope.binding["command_id"].as_str().unwrap())
                    .execute(&db)
                    .await
                    .unwrap();
                db.close().await;
            }
            "revoked" => {
                node.journal()
                    .set_revocation_epoch_for(TENANT, 8)
                    .await
                    .unwrap();
            }
            "closed-root" => {
                node.journal()
                    .close_host_budget_scope(&scope.scope_id, UtcTimestamp::now())
                    .await
                    .unwrap();
            }
            "expired-work" => {
                // This starts after launch, so exceeds its original five-second
                // work cut without assuming or manufacturing that private cut.
                tokio::time::sleep(Duration::from_millis(5001)).await;
            }
            _ => {}
        }
        assert!(!worker.execution_grant_attempted());
        assert!(!worker.execution_grant_published());
        let result = worker.grant_execution().await;
        if case == "published-once" {
            result.unwrap();
        } else {
            let error = result.unwrap_err();
            if case == "edited-task" {
                assert!(error
                    .to_string()
                    .contains("original task command payload changed"));
            } else if case == "expired-work" {
                assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
            } else if matches!(case, "revoked" | "closed-root") {
                let expected = if case == "revoked" {
                    "host cached allow is stale, future-dated or refused"
                } else {
                    "host budget scope is closed"
                };
                assert!(matches!(error.get_ref().and_then(|inner|
                    inner.downcast_ref::<reasonbraid_node::HostBudgetError>()),
                    Some(reasonbraid_node::HostBudgetError::Refused(reason)) if *reason == expected));
            }
        }
        assert!(worker.execution_grant_attempted());
        assert_eq!(worker.execution_grant_published(), case == "published-once");
        // A second attempt closes control. Even after local full-send, this
        // supplies no peer-consumption or VM/provider outcome claim.
        assert!(worker.grant_execution().await.is_err());
        assert_eq!(worker.execution_grant_published(), case == "published-once");
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert!(stopped.exit_status().is_some());
        assert_eq!(stopped.task_run(), Some(&run));
        assert_eq!(stopped.readiness().is_some(), case != "without-ready");
        assert_eq!(
            stopped.execution_grant_published(),
            case == "published-once"
        );
        assert!(stopped.task_answer().is_none());
        assert!(stopped.broker_call().is_none());
        assert!(stopped.execution_observation().is_none());
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, scope.scope_id);
        assert_eq!(turn.scope().binding, scope.binding);
        assert_eq!(turn.scope().deadline, scope.deadline);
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
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!key.exists());
        println!("original system execution {case}: once attempt/local full-send or fresh refusal, original Task/root/cut and joined custody retained; no provider call/terminal, full parent retained");
    }
}
