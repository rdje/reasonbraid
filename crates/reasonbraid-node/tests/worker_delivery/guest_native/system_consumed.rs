//! Original stopped DATA and a good exit cannot create known consumption proof.
use super::*;
use reasonbraid_node::{
    GuestSystemSerialEvent, GuestSystemSourceCallCustody, GuestSystemSourceCallPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual Node/Task/source proof refusal and retained errors/joins; synthetic key, no provider grant"]
async fn bound_native_system_consumption_refuses_original_unused_and_unknown_without_advancement() {
    for case in ["unused", "unknown"] {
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
            call.publish_source_consumed(),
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

        assert_eq!(
            call.publish_source_consumed(),
            GuestSystemSourceCallPhase::Ready
        );
        assert!(call.source_consumption_error().is_none());
        if case == "unknown" {
            assert_eq!(
                call.record_dispatch_checked().await,
                GuestSystemSourceCallPhase::Dispatched
            );
            assert_eq!(
                call.publish_source_consumed(),
                GuestSystemSourceCallPhase::Dispatched
            );
        }
        assert_eq!(call.finish(), GuestSystemSourceCallPhase::Stopped);
        assert_eq!(
            call.publish_source_consumed(),
            GuestSystemSourceCallPhase::Stopped
        );
        assert_eq!(
            call.record_fact().await,
            GuestSystemSourceCallPhase::FactRecorded
        );
        let fact = call.recorded_fact().unwrap().clone();
        assert!(!call.source_retired());
        assert!(call.completion().is_none());
        assert_eq!(
            call.publish_source_consumed(),
            GuestSystemSourceCallPhase::SourceConsumptionFailed
        );
        let error = call.source_consumption_error().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error
            .to_string()
            .contains("original known retired system source required"));
        let first = error.to_string();
        assert_eq!(
            call.publish_source_consumed(),
            GuestSystemSourceCallPhase::SourceConsumptionFailed
        );
        assert_eq!(call.source_consumption_error().unwrap().to_string(), first);
        assert_eq!(
            call.record_fact().await,
            GuestSystemSourceCallPhase::SourceConsumptionFailed
        );
        assert_eq!(call.recorded_fact(), Some(&fact));
        assert!(call.prepare_fact_retry().is_none());
        assert_eq!(
            call.retire_checked(),
            GuestSystemSourceCallPhase::SourceConsumptionFailed
        );
        assert!(!call.source_retired());
        assert!(!call.grant_write_started());
        assert!(!call.grant_published());
        assert!(call.readiness().is_some());
        {
            let GuestSystemSourceCallCustody::SourceConsumptionFailed {
                error,
                owner,
                prior,
            } = call.into_custody()
            else {
                panic!("original publication error and stopped source required")
            };
            assert_eq!(error.to_string(), first);
            assert!(prior.is_none());
            assert!(!owner.source_retired());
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
        if case == "unused" {
            assert!(matches!(fact.event, HostCallEvent::Unused { .. }));
            assert_eq!(charged.dimensions().calls, Some(0));
        } else {
            assert!(matches!(fact.event, HostCallEvent::OutcomeUnknown { .. }));
            assert_eq!(charged, maximum);
        }
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        assert_eq!(facts.len(), if case == "unused" { 1 } else { 2 });
        assert_eq!(facts.last(), Some(&fact));
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert_eq!(std::fs::read(&key).unwrap(), key_bytes);
        println!("original system consumption {case}: actual stopped fact/exit cannot create known proof, original publication error/source/Task/root/holds/parent and joins retained, no grant/provider/consumed/terminal");
    }
}
