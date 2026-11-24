//! Actual original source refuses before provider publication, retaining custody.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual system source/Ready/marker and canceled fresh grant gate; pinned Task inputs/synthetic key, no provider grant bytes"]
async fn bound_native_system_grant_refuses_stale_or_canceled_original_without_publication() {
    for case in ["raw-early", "raw-completion", "edited-task", "cancel-wait"] {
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
            "Return the synthetic original grant response.".into(),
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
        assert!(call.completion().is_none());
        assert_eq!(call.receive_completion(), GuestSystemSourceCallPhase::Ready);
        assert_eq!(
            call.grant_checked().await,
            GuestSystemSourceCallPhase::Ready
        );
        assert!(!call.grant_write_started());
        assert!(!call.grant_published());
        let (stopped, prior) = if matches!(case, "raw-early" | "raw-completion") {
            let GuestSystemSourceCallCustody::Ready(mut owner) = call.into_custody() else {
                panic!("actual ready source required")
            };
            assert!(!owner.grant_attempted());
            assert!(!owner.completion_attempted());
            let error = if case == "raw-completion" {
                let error = owner.receive_completion().unwrap_err();
                assert!(owner.completion_attempted());
                assert!(owner.receive_completion().is_err());
                assert!(!owner.grant_attempted());
                error
            } else {
                let error = owner.grant_checked().await.unwrap_err();
                assert!(owner.grant_attempted());
                error
            };
            assert!(owner.completion().is_none());
            assert!(!owner.grant_write_started());
            assert!(!owner.grant_published());
            assert!(owner.dispatch_fact().is_none());
            ((*owner).finish().unwrap(), Some(error))
        } else {
            assert_eq!(
                call.record_dispatch_checked().await,
                GuestSystemSourceCallPhase::Dispatched
            );
            let original_fact = call.dispatch_fact().unwrap().clone();
            assert_eq!(
                call.receive_completion(),
                GuestSystemSourceCallPhase::Dispatched
            );
            assert!(call.completion().is_none());
            let unpolled = call.grant_checked();
            drop(unpolled);
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::Dispatched);
            if case == "edited-task" {
                let db = sqlx::SqlitePool::connect_with(
                    sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
                )
                .await
                .unwrap();
                let mut changed: Value = serde_json::from_str(&raw).unwrap();
                changed["objective"] = json!("changed after marker before grant");
                sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                    .bind(changed.to_string())
                    .bind(scope.binding["command_id"].as_str().unwrap())
                    .execute(&db)
                    .await
                    .unwrap();
                db.close().await;
                assert_eq!(
                    call.grant_checked().await,
                    GuestSystemSourceCallPhase::GrantFailed
                );
                assert_eq!(
                    call.grant_checked().await,
                    GuestSystemSourceCallPhase::GrantFailed
                );
            } else {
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
                    let grant = call.grant_checked();
                    tokio::pin!(grant);
                    std::future::poll_fn(|cx| {
                        match std::future::Future::poll(grant.as_mut(), cx) {
                            std::task::Poll::Pending => std::task::Poll::Ready(()),
                            std::task::Poll::Ready(phase) => {
                                panic!("locked original grant completed: {phase:?}")
                            }
                        }
                    })
                    .await;
                }
                assert_eq!(call.phase(), GuestSystemSourceCallPhase::Granting);
                assert_eq!(
                    call.grant_checked().await,
                    GuestSystemSourceCallPhase::Granting
                );
                sqlx::query("ROLLBACK").execute(&mut *lock).await.unwrap();
                drop(lock);
                db.close().await;
            }
            assert_eq!(call.dispatch_fact(), Some(&original_fact));
            assert!(!call.grant_write_started());
            assert!(!call.grant_published());
            assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
            assert!(!call.grant_write_started());
            assert!(!call.grant_published());
            let GuestSystemSourceCallCustody::Stopped { owner, prior } = call.into_custody() else {
                panic!("actual stopped grant source required")
            };
            (*owner, prior)
        };
        assert!(stopped.completion().is_none());
        assert!(stopped.was_started());
        assert!(stopped.exit_status().unwrap().success());
        assert!(!stopped.grant_write_started());
        assert!(!stopped.grant_published());
        assert_eq!(stopped.hold().call_id, call_id);
        assert!(stopped.readiness().is_some());
        match case {
            "raw-early" | "raw-completion" => {
                assert_eq!(prior.unwrap().kind(), std::io::ErrorKind::InvalidData)
            }
            "edited-task" => assert!(prior
                .unwrap()
                .to_string()
                .contains("original task command payload changed")),
            _ => assert!(prior.is_none()),
        }
        let input = stopped.into_input();
        assert!(std::ptr::eq(input.offer(), offer));
        assert_eq!(input.hold().maximum, maximum);
        if matches!(case, "raw-early" | "raw-completion") {
            let pending = input.into_pending().unwrap();
            assert!(std::ptr::eq(pending.turn(), worker.turn()));
            drop(pending);
        } else {
            let input = input.into_pending().unwrap_err();
            let dispatched = input.into_dispatched().unwrap();
            assert!(std::ptr::eq(dispatched.turn(), worker.turn()));
            assert_eq!(dispatched.hold().call_id, call_id);
            drop(dispatched);
        }
        let guest = worker.finish().unwrap();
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
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        assert_eq!(
            facts.len(),
            usize::from(!matches!(case, "raw-early" | "raw-completion"))
        );
        assert!(facts
            .iter()
            .all(|f| matches!(f.event, HostCallEvent::Dispatch)));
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
        println!("original system grant {case}: pre-publication refusal/cancellation, exact marker/root/cut/hold and joins, no grant bytes/provider/event/terminal");
    }
}
