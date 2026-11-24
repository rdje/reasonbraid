//! Original system controller survives actual reservation suspension/refusal.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual original system Task/Call/controller/Node reservation and canceled journal wait; explicit pinned Task artifacts required"]
async fn bound_native_system_call_retains_reservation_state_and_original_custody() {
    for case in ["input", "premature", "cancel-wait"] {
        let stub = StubControlPlane::start().await;
        let task_input::TaskFixture {
            fixture,
            node,
            local,
            task,
            parent,
            maximum,
            ..
        } = task_input::original_task(
            &stub,
            case,
            "Return the synthetic original system call response.".into(),
        )
        .await;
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
        if case != "premature" {
            worker.grant_execution().await.unwrap();
            assert!(matches!(
                worker.receive_system_serial_event().unwrap(),
                GuestSystemSerialEvent::Call(_)
            ));
        }
        let mut call = worker.prepare_system_source_call();
        assert_eq!(call.phase(), GuestSystemSourceCallPhase::NotStarted);
        assert!(
            matches!(call.custody(),GuestSystemSourceCallCustody::NotStarted(original) if std::ptr::eq(*original,&worker))
        );
        let unpolled = call.reserve();
        drop(unpolled);
        assert_eq!(call.phase(), GuestSystemSourceCallPhase::NotStarted);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(0)
        );
        let expected = if case == "cancel-wait" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut lock = db.acquire().await.unwrap();
            sqlx::query("BEGIN IMMEDIATE")
                .execute(&mut *lock)
                .await
                .unwrap();
            {
                let reservation = call.reserve();
                tokio::pin!(reservation);
                // Witness actual suspension under a real journal writer lock.
                // No timeout or elapsed duration is substituted for Pending.
                std::future::poll_fn(|cx| {
                    match std::future::Future::poll(reservation.as_mut(), cx) {
                        std::task::Poll::Pending => std::task::Poll::Ready(()),
                        std::task::Poll::Ready(phase) => {
                            panic!("locked original reservation completed: {phase:?}")
                        }
                    }
                })
                .await;
            }
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::Reserving);
            assert!(
                matches!(call.custody(),GuestSystemSourceCallCustody::Reserving(original) if std::ptr::eq(*original,&worker))
            );
            assert!(call.reservation_error().is_none());
            // Repeated operations report uncertainty without another factory.
            assert_eq!(call.reserve().await, GuestSystemSourceCallPhase::Reserving);
            sqlx::query("ROLLBACK").execute(&mut *lock).await.unwrap();
            drop(lock);
            db.close().await;
            GuestSystemSourceCallPhase::Reserving
        } else {
            let phase = call.reserve().await;
            assert_eq!(
                phase,
                if case == "input" {
                    GuestSystemSourceCallPhase::InputReady
                } else {
                    GuestSystemSourceCallPhase::ReservationFailed
                }
            );
            assert_eq!(call.reserve().await, phase);
            phase
        };
        assert_eq!(call.phase(), expected);
        match call.into_custody() {
            GuestSystemSourceCallCustody::Input(input) => {
                assert_eq!(case, "input");
                input.check().unwrap();
                assert!(std::ptr::eq(
                    input.offer(),
                    worker.received_system_call().unwrap()
                ));
                assert_eq!(input.hold().maximum, maximum);
                let call_id = input.hold().call_id.clone();
                let pending = input.into_pending().unwrap();
                assert!(std::ptr::eq(pending.turn(), worker.turn()));
                assert_eq!(pending.hold().call_id, call_id);
                assert!(node
                    .journal()
                    .host_call_facts(&call_id)
                    .await
                    .unwrap()
                    .is_empty());
                drop(pending);
            }
            GuestSystemSourceCallCustody::ReservationFailed(error) => {
                assert_eq!(case, "premature");
                assert!(std::ptr::eq(error.worker(), &worker));
                assert!(matches!(
                    *error,
                    reasonbraid_node::GuestSystemProducerReserveError::BeforeReserve(..)
                ));
            }
            GuestSystemSourceCallCustody::Reserving(original) => {
                assert_eq!(case, "cancel-wait");
                assert!(std::ptr::eq(original, &worker));
            }
            _ => panic!("unexpected original system custody"),
        }
        let held = node
            .journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap();
        match case {
            "input" => assert_eq!(held, maximum),
            "premature" => assert_eq!(held.dimensions().calls, Some(0)),
            _ => assert!(matches!(held.dimensions().calls, Some(0) | Some(1))),
        }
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
                .unwrap(),
            held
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
        println!("original system controller {case}: retained {expected:?}/actual root/input/error, no retry/Dispatch/fact/event/terminal; canceled journal state stays conservative");
    }
}
