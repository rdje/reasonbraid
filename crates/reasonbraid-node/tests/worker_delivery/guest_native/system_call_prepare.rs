//! Actual input stays on its original system controller across preparation waits.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual original system controller/input/Task request and retained canceled preparation gate; explicit pinned Task artifacts required"]
async fn bound_native_system_call_preparation_retains_actual_input_through_waits() {
    for case in ["prepared", "edited-task", "cancel-wait"] {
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
            "Return the synthetic retained system preparation response.".into(),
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
        worker.grant_execution().await.unwrap();
        let GuestSystemSerialEvent::Call(offer) = worker.receive_system_serial_event().unwrap()
        else {
            panic!("original system Call required")
        };
        let mut call = worker.prepare_system_source_call();
        assert_eq!(call.reserve().await, GuestSystemSourceCallPhase::InputReady);
        let call_id = match call.custody() {
            GuestSystemSourceCallCustody::Input(input) => input.hold().call_id.clone(),
            _ => panic!("actual original input required"),
        };
        let unpolled = call.prepare_checked();
        drop(unpolled);
        assert_eq!(call.phase(), GuestSystemSourceCallPhase::InputReady);
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("changed before retained system preparation");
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
                let preparation = call.prepare_checked();
                tokio::pin!(preparation);
                std::future::poll_fn(|cx| {
                    match std::future::Future::poll(preparation.as_mut(), cx) {
                        std::task::Poll::Pending => std::task::Poll::Ready(()),
                        std::task::Poll::Ready(phase) => {
                            panic!("locked preparation completed: {phase:?}")
                        }
                    }
                })
                .await;
            }
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::Preparing);
            assert!(call.preparation_error().is_none());
            assert_eq!(
                call.prepare_checked().await,
                GuestSystemSourceCallPhase::Preparing
            );
            sqlx::query("ROLLBACK").execute(&mut *lock).await.unwrap();
            drop(lock);
            db.close().await;
            GuestSystemSourceCallPhase::Preparing
        } else {
            let expected = if case == "prepared" {
                GuestSystemSourceCallPhase::Prepared
            } else {
                GuestSystemSourceCallPhase::PreparationFailed
            };
            assert_eq!(call.prepare_checked().await, expected);
            assert_eq!(call.prepare_checked().await, expected);
            expected
        };
        assert_eq!(call.phase(), expected);
        let input = match call.into_custody() {
            GuestSystemSourceCallCustody::Prepared(prepared) => {
                assert_eq!(case, "prepared");
                prepared.check().unwrap();
                assert_eq!(prepared.hold().call_id, call_id);
                assert_eq!(prepared.config().profile(), relative(&root, &profile));
                assert_eq!(prepared.config().work(), offer.work());
                let frame = prepared.preparation_frame().unwrap();
                let row: Value = serde_json::from_slice(&frame[4..]).unwrap();
                assert_eq!(row["kind"], "prepare_system_source");
                assert_eq!(row["system"]["call_id"], call_id);
                assert_eq!(row["call"]["request_sha256"], offer.request_sha256());
                prepared.into_input()
            }
            GuestSystemSourceCallCustody::Preparing(input) => {
                assert_eq!(case, "cancel-wait");
                assert!(input.check().is_err());
                *input
            }
            GuestSystemSourceCallCustody::PreparationFailed(error) => {
                assert_eq!(case, "edited-task");
                let (error, input) = error.into_parts();
                assert!(error
                    .to_string()
                    .contains("original task command payload changed"));
                input
            }
            _ => panic!("unexpected original system preparation custody"),
        };
        assert!(std::ptr::eq(input.offer(), offer));
        assert_eq!(input.hold().call_id, call_id);
        assert_eq!(input.hold().maximum, maximum);
        let pending = input.into_pending().unwrap();
        assert!(std::ptr::eq(pending.turn(), worker.turn()));
        drop(pending);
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
        assert!(!key.exists());
        println!("retained system preparation {case}: actual input/hold/endpoint through {expected:?}, no retry/source child/Dispatch/fact/event/terminal");
    }
}
