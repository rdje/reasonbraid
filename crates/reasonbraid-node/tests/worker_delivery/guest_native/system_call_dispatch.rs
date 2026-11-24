//! Actual original Node marker and canceled custody, without grant publication.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual original system Ready/Node marker and canceled SQLite wait; pinned Task inputs, synthetic key, no provider grant"]
async fn bound_native_system_call_marker_retains_actual_dispatch_and_uncertainty() {
    for case in ["marker", "edited-task", "cancel-wait"] {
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
            "Return the synthetic original system marker response.".into(),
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
        let mut call = worker.prepare_system_source_call();
        assert_eq!(call.reserve().await, GuestSystemSourceCallPhase::InputReady);
        assert_eq!(
            call.prepare_checked().await,
            GuestSystemSourceCallPhase::Prepared
        );
        assert_eq!(
            call.launch_checked().await,
            GuestSystemSourceCallPhase::Running
        );
        assert_eq!(call.receive_ready(), GuestSystemSourceCallPhase::Ready);
        let call_id = call.readiness().unwrap().call_id().to_owned();
        assert_eq!(
            call.readiness().unwrap().request_bytes(),
            offer.request_bytes()
        );
        let unpolled = call.record_dispatch_checked();
        drop(unpolled);
        assert_eq!(call.phase(), GuestSystemSourceCallPhase::Ready);
        assert!(call.dispatch_fact().is_none());
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("changed before original system marker");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        }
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
                let marker = call.record_dispatch_checked();
                tokio::pin!(marker);
                std::future::poll_fn(|cx| match std::future::Future::poll(marker.as_mut(), cx) {
                    std::task::Poll::Pending => std::task::Poll::Ready(()),
                    std::task::Poll::Ready(phase) => panic!("locked marker completed: {phase:?}"),
                })
                .await;
            }
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::Dispatching);
            assert_eq!(
                call.record_dispatch_checked().await,
                GuestSystemSourceCallPhase::Dispatching
            );
            sqlx::query("ROLLBACK").execute(&mut *lock).await.unwrap();
            drop(lock);
            db.close().await;
            GuestSystemSourceCallPhase::Dispatching
        } else {
            let expected = if case == "marker" {
                GuestSystemSourceCallPhase::Dispatched
            } else {
                GuestSystemSourceCallPhase::DispatchFailed
            };
            assert_eq!(call.record_dispatch_checked().await, expected);
            assert_eq!(call.record_dispatch_checked().await, expected);
            expected
        };
        assert_eq!(call.phase(), expected);
        let saved_fact = call.dispatch_fact().cloned();
        assert_eq!(saved_fact.is_some(), case == "marker");
        assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
        let input = {
            let GuestSystemSourceCallCustody::Stopped { owner, prior } = call.into_custody() else {
                panic!("actual stopped marker source required")
            };
            assert!(owner.was_started());
            assert!(owner.exit_status().unwrap().success());
            assert!(owner.readiness().is_some());
            assert_eq!(owner.dispatch_fact(), saved_fact.as_ref());
            assert_eq!(owner.hold().call_id, call_id);
            if case == "edited-task" {
                assert!(prior
                    .unwrap()
                    .to_string()
                    .contains("original task command payload changed"));
            } else {
                assert!(prior.is_none());
            }
            owner.into_input()
        };
        assert_eq!(input.hold().maximum, maximum);
        assert!(std::ptr::eq(input.offer(), offer));
        if case == "marker" {
            let input = input.into_pending().unwrap_err();
            let dispatched = input.into_dispatched().unwrap();
            assert!(std::ptr::eq(dispatched.turn(), worker.turn()));
            assert_eq!(dispatched.hold().call_id, call_id);
            assert_eq!(dispatched.dispatch_fact(), saved_fact.as_ref().unwrap());
            assert!(matches!(
                dispatched.dispatch_fact().event,
                HostCallEvent::Dispatch
            ));
            drop(dispatched);
        } else if case == "edited-task" {
            let input = input.into_dispatched().unwrap_err();
            let pending = input.into_pending().unwrap();
            assert!(std::ptr::eq(pending.turn(), worker.turn()));
            drop(pending);
        } else {
            // Actual Pending was moved into the polled marker future. Its
            // retained uncertainty must refuse both capability reconstructions.
            let input = input.into_pending().unwrap_err();
            let input = input.into_dispatched().unwrap_err();
            assert!(input.dispatch_fact().is_none());
            drop(input);
        }
        let stopped = worker.finish().unwrap();
        assert_eq!(stopped.task_run(), Some(&run));
        assert!(stopped.exit_status().is_some());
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
            maximum
        );
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        if case == "marker" {
            assert_eq!(facts, vec![saved_fact.unwrap()]);
        } else if case == "edited-task" {
            assert!(facts.is_empty());
        } else {
            assert!(facts.len() <= 1);
            assert!(facts
                .iter()
                .all(|f| matches!(f.event, HostCallEvent::Dispatch)));
        }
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
        assert_eq!(std::fs::read(&key).unwrap(), key_bytes);
        println!("original system marker {case}: retained actual call/source/root/hold/cut and joined cleanup, no grant/event/terminal/refund");
    }
}
