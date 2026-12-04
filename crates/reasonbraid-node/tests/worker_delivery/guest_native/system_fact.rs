//! Actual joined original system facts; no grant bytes or provider request.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual system source/Task joins and frozen metadata storage; synthetic key, no provider grant"]
async fn bound_native_system_facts_keep_original_unused_unknown_and_frozen_retry() {
    for case in ["unused", "unknown", "retry"] {
        let stub = StubControlPlane::start().await;
        let task_input::TaskFixture {
            fixture,
            node,
            local,
            task,
            parent,
            maximum,
            raw: _,
        } = task_input::original_task(
            &stub,
            case,
            "Return the synthetic original accounting response.".into(),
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

        assert_eq!(call.record_fact().await, GuestSystemSourceCallPhase::Ready);
        assert!(call.prepare_fact_retry().is_none());
        if case != "unused" {
            assert_eq!(
                call.record_dispatch_checked().await,
                GuestSystemSourceCallPhase::Dispatched
            );
        }
        assert!(!call.grant_write_started());
        assert!(!call.grant_published());
        assert!(call.completion().is_none());
        assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
        assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
        let mut frozen_interval = None;
        if case == "retry" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            sqlx::query("CREATE TRIGGER refuse_system_fact BEFORE INSERT ON host_call_facts WHEN NEW.kind='outcome_unknown' BEGIN SELECT RAISE(FAIL,'original system frozen metadata failure'); END")
                .execute(&db).await.unwrap();
            let before = UtcTimestamp::now();
            assert_eq!(
                call.record_fact().await,
                GuestSystemSourceCallPhase::FactRecordFailed
            );
            let after = UtcTimestamp::now();
            assert_eq!(
                call.record_fact().await,
                GuestSystemSourceCallPhase::FactRecordFailed
            );
            let first = call
                .prepare_fact_retry()
                .expect("retain actual first storage error");
            assert!(first
                .to_string()
                .contains("original system frozen metadata failure"));
            assert!(call.prepare_fact_retry().is_none());
            sqlx::query("DROP TRIGGER refuse_system_fact")
                .execute(&db)
                .await
                .unwrap();
            let lock = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
            {
                let pending = call.record_fact();
                tokio::pin!(pending);
                std::future::poll_fn(|cx| match std::future::Future::poll(pending.as_mut(), cx) {
                    std::task::Poll::Pending => std::task::Poll::Ready(()),
                    std::task::Poll::Ready(phase) => {
                        panic!("original locked fact completed: {phase:?}")
                    }
                })
                .await;
            }
            assert_eq!(call.phase(), GuestSystemSourceCallPhase::RecordingFact);
            assert!(first
                .to_string()
                .contains("original system frozen metadata failure"));
            lock.rollback().await.unwrap();
            db.close().await;
            frozen_interval = Some((before, after));
        }
        assert_eq!(
            call.record_fact().await,
            GuestSystemSourceCallPhase::FactRecorded
        );
        let fact = call.recorded_fact().unwrap().clone();
        if case == "unused" {
            assert!(matches!(fact.event, HostCallEvent::Unused { .. }));
        } else {
            assert!(matches!(fact.event, HostCallEvent::OutcomeUnknown { .. }));
        }
        if let Some((before, after)) = frozen_interval {
            assert!(fact.recorded_at >= before && fact.recorded_at <= after);
        }
        assert_eq!(
            call.record_fact().await,
            GuestSystemSourceCallPhase::FactRecorded
        );
        assert_eq!(call.recorded_fact(), Some(&fact));
        assert!(call.prepare_fact_retry().is_none());
        assert!(!call.grant_write_started());
        assert!(!call.grant_published());
        assert!(call.completion().is_none());
        assert!(call.readiness().is_some());
        {
            let GuestSystemSourceCallCustody::FactRecorded { owner, prior } = call.into_custody()
            else {
                panic!("actual original resolved stopped source required")
            };
            assert!(prior.is_none());
            assert!(owner.was_started());
            assert!(owner.exit_status().unwrap().success());
            assert_eq!(owner.resolved_fact(), Some(&fact));
            assert_eq!(owner.hold().call_id, call_id);
            let input = owner.into_input();
            assert!(std::ptr::eq(input.offer(), offer));
            if case == "unused" {
                let pending = input.into_pending().unwrap();
                assert!(std::ptr::eq(pending.turn(), worker.turn()));
                drop(pending);
            } else {
                let dispatched = input.into_dispatched().unwrap();
                assert!(std::ptr::eq(dispatched.turn(), worker.turn()));
                drop(dispatched);
            }
        }
        let stopped = worker.finish().unwrap();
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
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap(),
            maximum
        );
        let charged = node
            .journal()
            .host_budget_charged(&scope.scope_id)
            .await
            .unwrap();
        if case == "unused" {
            assert_eq!(
                charged.dimensions(),
                BudgetDimensions {
                    calls: Some(0),
                    input_tokens: Some(0),
                    output_tokens: Some(0),
                    wall_clock_seconds: Some(0),
                }
            );
            assert_eq!(charged.request_bytes(), 0);
            assert_eq!(charged.response_bytes(), 0);
        } else {
            assert_eq!(charged, maximum);
        }
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        assert_eq!(facts.len(), if case == "unused" { 1 } else { 2 });
        assert_eq!(facts.last(), Some(&fact));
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
        println!("original system accounting {case}: exact stopped fact, frozen metadata/retry, full local parent and retained original hold/root/Task, no grant/provider/event/terminal");
    }
}
