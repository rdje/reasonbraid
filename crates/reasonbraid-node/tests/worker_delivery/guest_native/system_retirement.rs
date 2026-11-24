//! Original retirement refuses uncompleted work and retains exact abort custody.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual original system source/Task retirement refusal and abort joins; synthetic key, no grant"]
async fn bound_native_system_retirement_requires_original_completion_and_keeps_abort_custody() {
    for case in ["raw", "controller"] {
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
        assert_eq!(
            call.retire_checked(),
            GuestSystemSourceCallPhase::NotStarted
        );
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

        assert_eq!(call.retire_checked(), GuestSystemSourceCallPhase::Ready);
        assert!(!call.source_retired());
        {
            let mut stopped = if case == "raw" {
                let GuestSystemSourceCallCustody::Ready(source) = call.into_custody() else {
                    panic!("actual Ready system source required")
                };
                assert!(!source.retirement_attempted());
                let error = (*source).retire_checked().unwrap_err();
                assert!(!error.source_retired());
                let (error, source) = error.into_parts();
                assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
                assert!(source.retirement_attempted());
                assert!(!source.grant_published());
                assert!(source.completion().is_none());
                let (again, source) = source.retire_checked().unwrap_err().into_parts();
                assert_eq!(again.kind(), std::io::ErrorKind::InvalidData);
                source.finish().unwrap()
            } else {
                assert_eq!(
                    call.record_dispatch_checked().await,
                    GuestSystemSourceCallPhase::Dispatched
                );
                assert_eq!(
                    call.retire_checked(),
                    GuestSystemSourceCallPhase::Dispatched
                );
                assert!(!call.source_retired());
                assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
                assert_eq!(call.retire_checked(), GuestSystemSourceCallPhase::Stopped);
                assert!(!call.source_retired());
                let GuestSystemSourceCallCustody::Stopped { owner, prior } = call.into_custody()
                else {
                    panic!("actual original aborted system source required")
                };
                assert!(prior.is_none());
                *owner
            };
            assert!(!stopped.source_retired());
            assert!(stopped.was_started());
            assert!(stopped.exit_status().unwrap().success());
            assert!(stopped.readiness().is_some());
            assert!(stopped.completion().is_none());
            assert!(!stopped.grant_write_started());
            assert!(!stopped.grant_published());
            assert_eq!(stopped.hold().call_id, call_id);
            assert_eq!(stopped.hold().maximum, maximum);
            let fact = stopped.resolve().await.unwrap().clone();
            if case == "raw" {
                assert!(matches!(fact.event, HostCallEvent::Unused { .. }));
            } else {
                assert!(matches!(fact.event, HostCallEvent::OutcomeUnknown { .. }));
            }
            let input = stopped.into_input();
            assert!(std::ptr::eq(input.offer(), offer));
            if case == "raw" {
                let pending = input.into_pending().unwrap();
                assert!(std::ptr::eq(pending.turn(), worker.turn()));
                drop(pending);
            } else {
                let dispatched = input.into_dispatched().unwrap();
                assert!(std::ptr::eq(dispatched.turn(), worker.turn()));
                drop(dispatched);
            }
        }
        let guest = worker.finish().unwrap();
        assert!(guest.exit_status().is_some());
        assert_eq!(guest.task_run(), Some(&run));
        assert!(guest.task_answer().is_none());
        assert!(guest.execution_observation().is_none());
        let turn = guest.into_turn();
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
        if case == "raw" {
            assert_eq!(charged.dimensions().calls, Some(0));
        } else {
            assert_eq!(charged, maximum);
        }
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        assert_eq!(facts.len(), if case == "raw" { 1 } else { 2 });
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert_eq!(std::fs::read(&key).unwrap(), key_bytes);
        println!("original system retirement {case}: uncompleted retirement refused, original source/guest abort and facts/holds/parent/Task preserved, no grant/provider/consumed/terminal");
    }
}
