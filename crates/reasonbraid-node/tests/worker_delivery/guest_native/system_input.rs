//! Actual original system pending hold/slot/endpoint, without producer/provider work.
use super::*;
use reasonbraid_node::{
    GuestSerialEvent, GuestSystemProducerReserveError, GuestSystemSerialEvent,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual original system Call/Node reservation and retained endpoint; explicitly qualified Task artifacts/native runtime required"]
async fn bound_native_system_input_reserves_original_hold_once_and_retains_refusals() {
    for case in [
        "reserved",
        "without-call",
        "fixture-call",
        "fixture-factory",
        "edited-task",
        "after-hold",
        "budget-exhausted",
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
            "Return the synthetic response for original system input.".into(),
        )
        .await;
        let scope = task.scope().clone();
        let run = task.run().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture,
            (case=="fixture-call").then_some(b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n".as_slice()));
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
        settings["model"] = json!("reasonbraid-probe-model");
        if case != "fixture-call" {
            settings["endpoint"] = json!("https://api.example.com/v1/responses");
        }
        std::fs::write(&profile, serde_json::to_vec(&settings).unwrap()).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let guest = native_config(&fixture, port, 18000);
        let control = task.prepare_guest_control().unwrap();
        let worker = if case == "fixture-call" {
            control
                .prepare_guest_worker(guest.prepare_task_broker_sources().unwrap())
                .unwrap()
                .launch_serial_broker(
                    HostGuestCallPolicy::new(&relative(&root, &profile), port, maximum, 5000)
                        .unwrap(),
                    relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                    Instant::now() + Duration::from_secs(5),
                )
                .await
                .unwrap()
        } else {
            control
                .prepare_system_task_worker(guest.prepare_system_task_broker_sources().unwrap())
                .unwrap()
                .launch_system_task_broker(
                    HostGuestSystemCallPolicy::new(&relative(&root, &profile), maximum, 5000)
                        .unwrap(),
                    Instant::now() + Duration::from_secs(5),
                )
                .await
                .unwrap()
        };
        worker.receive_ready().unwrap();
        if case != "without-call" {
            worker.grant_execution().await.unwrap();
            if case == "fixture-call" {
                assert!(matches!(
                    worker.receive_serial_event().unwrap(),
                    GuestSerialEvent::Call(_)
                ));
            } else {
                assert!(matches!(
                    worker.receive_system_serial_event().unwrap(),
                    GuestSystemSerialEvent::Call(_)
                ));
            }
        }
        let mut previous = Vec::new();
        if case == "budget-exhausted" {
            previous.push(worker.turn().reserve_call(maximum).await.unwrap());
            previous.push(worker.turn().reserve_call(maximum).await.unwrap());
        }
        if matches!(case, "edited-task" | "after-hold") {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            if case == "edited-task" {
                let mut changed: Value = serde_json::from_str(&raw).unwrap();
                changed["objective"] = json!("replacement after original system Call");
                sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                    .bind(changed.to_string())
                    .bind(scope.binding["command_id"].as_str().unwrap())
                    .execute(&db)
                    .await
                    .unwrap();
            } else {
                // Actual fixture-local transaction changes the canonical Task
                // after hold insertion. No product injection hook is involved.
                sqlx::query("CREATE TRIGGER change_task_after_system_hold AFTER INSERT ON host_call_holds BEGIN UPDATE commands SET payload=json_set(payload,'$.objective','replacement during original reservation'); END")
                    .execute(&db).await.unwrap();
            }
            db.close().await;
        }
        let mut retained = None;
        if case == "fixture-factory" {
            let error = worker.reserve_producer_input().await.unwrap_err();
            assert!(matches!(
                error,
                reasonbraid_node::GuestProducerReserveError::BeforeReserve(..)
            ));
        } else {
            match worker.reserve_system_producer_input().await {
                Ok(input) => {
                    assert_eq!(case, "reserved");
                    input.check().unwrap();
                    assert!(std::ptr::eq(
                        input.offer(),
                        worker.received_system_call().unwrap()
                    ));
                    assert_eq!(input.hold().scope_id, scope.scope_id);
                    assert_eq!(input.hold().maximum, maximum);
                    assert_eq!(input.offer().sequence(), 1);
                    assert!(worker.received_broker_call().is_none());
                    let repeated = worker.reserve_system_producer_input().await.unwrap_err();
                    assert!(matches!(
                        &repeated,
                        GuestSystemProducerReserveError::BeforeReserve(..)
                    ));
                    assert!(std::ptr::eq(repeated.worker(), &worker));
                    assert!(input.check().is_err()); // repeated claim cancels control
                    retained = Some(input.into_pending().unwrap());
                }
                Err(error) => {
                    assert!(std::ptr::eq(error.worker(), &worker));
                    match error {
                        GuestSystemProducerReserveError::BeforeReserve(error, _) => {
                            assert!(matches!(
                                case,
                                "without-call" | "fixture-call" | "edited-task"
                            ));
                            if case == "edited-task" {
                                assert!(error
                                    .to_string()
                                    .contains("original task command payload changed"));
                            }
                        }
                        GuestSystemProducerReserveError::Reservation(error, _) => {
                            assert_eq!(case, "budget-exhausted");
                            assert!(error.to_string().contains("aggregate host limit exhausted"));
                        }
                        GuestSystemProducerReserveError::AfterReserve(error) => {
                            assert_eq!(case, "after-hold");
                            let (error, input) = error.into_parts();
                            assert!(error
                                .to_string()
                                .contains("original task command payload changed"));
                            assert!(std::ptr::eq(
                                input.offer(),
                                worker.received_system_call().unwrap()
                            ));
                            assert_eq!(input.hold().scope_id, scope.scope_id);
                            assert_eq!(input.hold().maximum, maximum);
                            assert!(input.check().is_err());
                            retained = Some(input.into_pending().unwrap());
                        }
                    }
                }
            }
        }
        let expected_calls = match case {
            "reserved" | "after-hold" => 1,
            "budget-exhausted" => 2,
            _ => 0,
        };
        // Every repeated refusal leaves the exact conservative holds in place.
        let repeated = worker.reserve_system_producer_input().await.unwrap_err();
        assert!(matches!(
            &repeated,
            GuestSystemProducerReserveError::BeforeReserve(..)
        ));
        drop(repeated);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(expected_calls)
        );
        for pending in retained.iter().chain(previous.iter()) {
            assert!(std::ptr::eq(pending.turn(), worker.turn()));
            assert_eq!(pending.hold().scope_id, scope.scope_id);
            assert_eq!(pending.hold().maximum, maximum);
            assert!(node
                .journal()
                .host_call_facts(&pending.hold().call_id)
                .await
                .unwrap()
                .is_empty());
        }
        drop(retained);
        drop(previous);
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert!(stopped.exit_status().is_some());
        assert_eq!(stopped.task_run(), Some(&run));
        assert!(stopped.task_answer().is_none());
        assert!(stopped.execution_observation().is_none());
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, scope.scope_id);
        assert_eq!(turn.scope().binding, scope.binding);
        assert_eq!(turn.scope().deadline, scope.deadline);
        assert_eq!(local.consumed().await, parent);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(expected_calls)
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
        println!("original system input {case}: same Task/root/cut and exact conservative holds{expected_calls}; no source producer, Dispatch/fact/event/terminal or refund");
    }
}
