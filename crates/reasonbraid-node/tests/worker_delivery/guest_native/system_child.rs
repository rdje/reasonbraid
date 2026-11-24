//! Original fixed system source startup/Ready/joins, never provider Dispatch.
use super::*;
use reasonbraid_node::{GuestSystemSerialEvent, HostGuestSystemCallPolicy};

#[tokio::test]
#[ignore = "actual original system source child/seven sources/public runtimes/synthetic key and pre-dispatch stop; explicit pinned Task artifacts required"]
async fn bound_native_system_source_child_keeps_original_ready_cut_and_cleanup() {
    for case in [
        "ready",
        "repeat-ready",
        "missing-key",
        "edited-task",
        "expired",
    ] {
        let stub = StubControlPlane::start().await;
        let task_input::TaskFixture {
            fixture,
            node,
            local,
            task,
            parent,
            maximum,
            raw,
        } = task_input::original_task(
            &stub,
            case,
            "Return the synthetic original system source response.".into(),
        )
        .await;
        let scope = task.scope().clone();
        let run = task.run().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture, None);
        let key = fixture.join("secrets/api-key.json");
        let key_bytes = std::fs::read(&key).unwrap();
        let synthetic: Value = serde_json::from_slice(&key_bytes).unwrap();
        assert!(synthetic["value"]
            .as_str()
            .unwrap()
            .starts_with("synthetic-node-"));
        let profile = fixture.join("provider.json");
        let mut settings: Value =
            serde_json::from_slice(&std::fs::read(&profile).unwrap()).unwrap();
        settings["model"] = json!("reasonbraid-probe-model");
        settings["endpoint"] = json!("https://api.example.com/v1/responses");
        std::fs::write(&profile, serde_json::to_vec(&settings).unwrap()).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let guest = native_config(&fixture, listener.local_addr().unwrap().port(), 18000);
        let worker = task
            .prepare_guest_control()
            .unwrap()
            .prepare_system_task_worker(guest.prepare_system_task_broker_sources().unwrap())
            .unwrap()
            .launch_system_task_broker(
                HostGuestSystemCallPolicy::new(&relative(&root, &profile), maximum, 5000).unwrap(),
                Instant::now() + Duration::from_secs(5),
            )
            .await
            .unwrap();
        worker.receive_ready().unwrap();
        worker.grant_execution().await.unwrap();
        let GuestSystemSerialEvent::Call(offer) = worker.receive_system_serial_event().unwrap()
        else {
            panic!("original system Call required")
        };
        let prepared = worker
            .reserve_system_producer_input()
            .await
            .unwrap()
            .prepare_system_source()
            .await
            .unwrap();
        let call_id = prepared.hold().call_id.clone();
        if case == "missing-key" {
            std::fs::remove_file(&key).unwrap();
        }
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("replacement before original system source child");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        }
        if case == "expired" {
            tokio::time::sleep(Duration::from_millis(prepared.config().lifetime_ms() + 2)).await;
        }
        let stopped = match prepared.launch_system_source().await {
            Ok(mut source) => {
                assert!(matches!(case, "ready" | "repeat-ready" | "missing-key"));
                assert!(source.readiness().is_none());
                assert_eq!(source.hold().call_id, call_id);
                if case == "missing-key" {
                    assert!(source.receive_ready().is_err());
                    assert!(source.readiness().is_none());
                } else {
                    let ready = source.receive_ready().unwrap();
                    assert_eq!(ready.scope_id(), scope.scope_id);
                    assert_eq!(ready.call_id(), call_id);
                    assert_eq!(ready.request_bytes(), offer.request_bytes());
                    assert_eq!(ready.output_tokens(), offer.output_tokens());
                    assert!((1..=maximum.response_bytes()).contains(&ready.response_bytes()));
                    if case == "repeat-ready" {
                        assert!(source.receive_ready().is_err());
                    }
                    assert!(source.readiness().is_some());
                }
                let stopped = source.finish().unwrap();
                assert!(stopped.was_started());
                let status = stopped.exit_status().unwrap();
                if case == "ready" {
                    assert!(status.success(), "original pre-dispatch cleanup: {status}");
                }
                if case == "missing-key" {
                    assert!(!status.success());
                }
                assert_eq!(stopped.readiness().is_some(), case != "missing-key");
                stopped
            }
            Err(error) => {
                assert!(matches!(case, "edited-task" | "expired"), "{case}: {error}");
                let (error, source) = error.into_parts();
                if case == "edited-task" {
                    assert!(error
                        .to_string()
                        .contains("original task command payload changed"));
                }
                let stopped = source.finish().unwrap();
                assert!(!stopped.was_started());
                assert!(stopped.exit_status().is_none());
                assert!(stopped.readiness().is_none());
                stopped
            }
        };
        assert_eq!(stopped.hold().call_id, call_id);
        assert_eq!(stopped.hold().maximum, maximum);
        let pending = stopped.into_input().into_pending().unwrap();
        assert!(std::ptr::eq(pending.turn(), worker.turn()));
        assert_eq!(pending.hold().call_id, call_id);
        drop(pending);
        let guest = worker.finish().unwrap();
        assert!(guest.was_started());
        assert!(guest.exit_status().is_some());
        assert_eq!(guest.task_run(), Some(&run));
        assert!(guest.task_answer().is_none());
        assert!(guest.execution_observation().is_none());
        let turn = guest.into_turn();
        assert_eq!(turn.scope().scope_id, scope.scope_id);
        assert_eq!(turn.scope().binding, scope.binding);
        assert_eq!(turn.scope().deadline, scope.deadline);
        assert_eq!(local.consumed().await, parent);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap(),
            maximum
        );
        assert!(node
            .journal()
            .host_call_facts(&call_id)
            .await
            .unwrap()
            .is_empty());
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
        if case != "missing-key" {
            assert_eq!(std::fs::read(&key).unwrap(), key_bytes);
        }
        println!("original system source child {case}: joined actual source/Task owners, exact retained hold/root/cut, no Dispatch/fact/event/terminal/refund");
    }
}
