//! Actual original system pump owns refusal/cancellation and cleanup custody.
use super::*;
use reasonbraid_node::{
    GuestSystemProducerReserveError, GuestSystemSerialSourceError, GuestSystemSerialSourcePhase,
    GuestSystemSourceCallCustody, GuestSystemSourceCallPhase, HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual Node/Task/system pump refusal/canceled reservation/source cleanup; synthetic key removed, no provider grant"]
async fn bound_native_system_serial_run_retains_original_refusal_cancellation_and_cleanup() {
    for case in ["edited-task", "cancel-wait", "missing-key"] {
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
            "Return the synthetic retained system pump response.".into(),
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
        assert!(worker.prepare_serial_source_run().is_err());
        let mut pump = worker.prepare_system_serial_source_run().unwrap();
        assert!(worker.prepare_system_serial_source_run().is_err());
        assert_eq!(pump.phase(), GuestSystemSerialSourcePhase::AwaitingEvent);
        assert!(pump.sources().is_empty());
        let unpolled = pump.step();
        drop(unpolled);
        assert_eq!(pump.phase(), GuestSystemSerialSourcePhase::AwaitingEvent);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(0)
        );
        worker.receive_ready().unwrap();
        worker.grant_execution().await.unwrap();
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("changed before original pump reservation");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        }
        if case == "cancel-wait" {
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
                let step = pump.step();
                tokio::pin!(step);
                std::future::poll_fn(|cx| match std::future::Future::poll(step.as_mut(), cx) {
                    std::task::Poll::Pending => std::task::Poll::Ready(()),
                    std::task::Poll::Ready(phase) => panic!("locked pump completed: {phase:?}"),
                })
                .await;
            }
            assert_eq!(pump.phase(), GuestSystemSerialSourcePhase::RunningSource);
            assert_eq!(pump.sources().len(), 1);
            assert_eq!(
                pump.sources()[0].phase(),
                GuestSystemSourceCallPhase::Reserving
            );
            assert!(
                matches!(pump.sources()[0].custody(), GuestSystemSourceCallCustody::Reserving(original) if std::ptr::eq(*original, &worker))
            );
            assert!(pump.first_error().is_none());
            assert_eq!(
                pump.step().await,
                GuestSystemSerialSourcePhase::RunningSource
            );
            assert_eq!(pump.sources().len(), 1);
            sqlx::query("ROLLBACK").execute(&mut *lock).await.unwrap();
            drop(lock);
            db.close().await;
        } else {
            assert_eq!(pump.step().await, GuestSystemSerialSourcePhase::Failed);
            let expected = if case == "edited-task" {
                GuestSystemSourceCallPhase::ReservationFailed
            } else {
                GuestSystemSourceCallPhase::ReadinessFailed
            };
            assert!(
                matches!(pump.first_error(), Some(GuestSystemSerialSourceError::Source {index: 0, phase}) if *phase == expected)
            );
            assert_eq!(pump.sources().len(), 1);
            assert_eq!(pump.sources()[0].phase(), expected);
            assert_eq!(pump.step().await, GuestSystemSerialSourcePhase::Failed);
            assert_eq!(pump.sources().len(), 1);
        }
        assert_eq!(pump.known_sources(), 0);
        assert!(pump.observation().is_none());
        assert!(!pump.sources()[0].grant_write_started());
        assert!(!pump.sources()[0].grant_published());
        assert!(worker.received_system_call().is_some());
        assert_eq!(pump.cleanup().await, GuestSystemSerialSourcePhase::Closed);
        assert!(pump.cleanup_ready());
        assert_eq!(pump.cleanup().await, GuestSystemSerialSourcePhase::Closed);
        assert_eq!(pump.step().await, GuestSystemSerialSourcePhase::Closed);
        let parts = pump.into_parts();
        assert_eq!(parts.sources().len(), 1);
        assert!(parts.error().is_some());
        {
            let (sources, first) = parts.into_parts();
            if case == "cancel-wait" {
                assert!(matches!(
                    first,
                    Some(GuestSystemSerialSourceError::StopRequested)
                ));
            } else {
                assert!(matches!(
                    first,
                    Some(GuestSystemSerialSourceError::Source { index: 0, .. })
                ));
            }
            for source in sources {
                match source.into_custody() {
                    GuestSystemSourceCallCustody::ReservationFailed(error) => {
                        assert_eq!(case, "edited-task");
                        assert!(std::ptr::eq(error.worker(), &worker));
                        let GuestSystemProducerReserveError::BeforeReserve(error, _) = *error
                        else {
                            panic!("original before-reservation error required")
                        };
                        assert!(error
                            .to_string()
                            .contains("original task command payload changed"));
                    }
                    GuestSystemSourceCallCustody::Reserving(original) => {
                        assert_eq!(case, "cancel-wait");
                        assert!(std::ptr::eq(original, &worker));
                    }
                    GuestSystemSourceCallCustody::FactRecorded { owner, prior } => {
                        assert_eq!(case, "missing-key");
                        assert!(prior.is_some());
                        assert!(owner.was_started());
                        assert!(owner.exit_status().is_some());
                        assert!(owner.completion().is_none());
                        assert!(!owner.source_retired());
                        let fact = owner.resolved_fact().unwrap();
                        assert!(matches!(
                            fact.event,
                            reasonbraid_node::HostCallEvent::Unused { .. }
                        ));
                        let call_id = owner.hold().call_id.clone();
                        assert_eq!(
                            node.journal().host_call_facts(&call_id).await.unwrap(),
                            vec![fact.clone()]
                        );
                        let input = owner.into_input();
                        assert!(std::ptr::eq(
                            input.offer(),
                            worker.received_system_call().unwrap()
                        ));
                        let pending = input.into_pending().unwrap();
                        assert!(std::ptr::eq(pending.turn(), worker.turn()));
                        drop(pending);
                    }
                    _ => panic!("unexpected original system pump custody"),
                }
            }
        }
        let held = node
            .journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap();
        assert_eq!(
            held.dimensions().calls,
            Some(if case == "missing-key" { 1 } else { 0 })
        );
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert!(stopped.exit_status().is_some());
        assert_eq!(stopped.task_run(), Some(&run));
        assert!(stopped.task_answer().is_none());
        assert!(stopped.execution_observation().is_none());
        let turn = stopped.into_turn();
        assert_eq!(turn.scope().scope_id, scope.scope_id);
        assert_eq!(turn.scope().attempt_id, scope.attempt_id);
        assert_eq!(turn.scope().binding, scope.binding);
        assert_eq!(turn.scope().limits, scope.limits);
        assert_eq!(turn.scope().deadline, scope.deadline);
        assert_eq!(local.consumed().await, parent);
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
        println!("original system pump {case}: once/canceled state, exact owners/errors/holds/Task/root and joined cleanup; no provider grant/consumed/final/terminal");
    }
}
