//! Actual original system/fixture Task Call receipt, no pending/provider grant.
use super::*;
use reasonbraid_node::{GuestSerialEvent, GuestSystemSerialEvent, HostGuestSystemCallPolicy};
use sha2::{Digest, Sha256};

#[tokio::test]
#[ignore = "actual original system/fixture Task VM and typed serial Call receipt; explicitly qualified Task artifacts/native runtime required"]
async fn bound_native_system_receipt_keeps_original_task_slot_and_fixture_boundary() {
    for case in ["system-call", "fixture-call", "system-ungranted"] {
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
            "Return the supplied synthetic response for the original receipt task.".into(),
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
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let config = native_config(&fixture, port, 18000);
        let control = task.prepare_guest_control().unwrap();
        let worker = if case == "fixture-call" {
            control
                .prepare_guest_worker(config.prepare_task_broker_sources().unwrap())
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
                .prepare_system_task_worker(config.prepare_system_task_broker_sources().unwrap())
                .unwrap()
                .launch_system_task_broker(
                    HostGuestSystemCallPolicy::new(&relative(&root, &profile), maximum, 5000)
                        .unwrap(),
                    Instant::now() + Duration::from_secs(5),
                )
                .await
                .unwrap()
        };
        assert_eq!(worker.receive_ready().unwrap().scope_id(), scope.scope_id);
        let observed = if case == "system-ungranted" {
            assert!(worker.receive_system_serial_event().is_err());
            assert!(!worker.execution_grant_attempted());
            None
        } else {
            worker.grant_execution().await.unwrap();
            let (scope_label, sequence, work, request_bytes, request_sha, output) = if case
                == "system-call"
            {
                let GuestSystemSerialEvent::Call(offer) =
                    worker.receive_system_serial_event().unwrap()
                else {
                    panic!("actual original system first Call required")
                };
                assert!(std::ptr::eq(offer, worker.received_system_call().unwrap()));
                assert!(worker.received_broker_call().is_none());
                (
                    offer.scope_id().to_owned(),
                    offer.sequence(),
                    offer.work().to_owned(),
                    offer.request_bytes(),
                    offer.request_sha256().to_owned(),
                    offer.output_tokens(),
                )
            } else {
                let GuestSerialEvent::Call(offer) = worker.receive_serial_event().unwrap() else {
                    panic!("actual original fixture first Call required")
                };
                assert!(std::ptr::eq(offer, worker.received_broker_call().unwrap()));
                assert!(worker.received_system_call().is_none());
                (
                    offer.scope_id().to_owned(),
                    offer.sequence(),
                    offer.work().to_owned(),
                    offer.request_bytes(),
                    offer.request_sha256().to_owned(),
                    offer.output_tokens(),
                )
            };
            assert_eq!(scope_label, scope.scope_id);
            assert_eq!(sequence, 1);
            let bytes = std::fs::read(root.join(&work).join("request.json")).unwrap();
            assert_eq!(bytes.len() as u64, request_bytes);
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), request_sha);
            let request: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(request["model"], "reasonbraid-probe-model");
            assert_eq!(request["max_output_tokens"], output);
            assert!(request_bytes <= maximum.request_bytes());
            let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(attempts.len(), 1);
            assert_eq!(
                std::fs::read(attempts[0].join("task-input.json")).unwrap(),
                run.encoded_payload()
            );
            // Reading labels does not complete the source or advance this slot.
            if case == "system-call" {
                assert!(worker.receive_system_serial_event().is_err());
            } else {
                assert!(worker.receive_serial_event().is_err());
            }
            Some(request_sha)
        };
        let stopped = worker.finish().unwrap();
        assert!(stopped.was_started());
        assert!(stopped.exit_status().is_some());
        assert_eq!(stopped.task_run(), Some(&run));
        assert!(stopped.task_answer().is_none());
        assert!(stopped.execution_observation().is_none());
        assert_eq!(
            stopped.execution_grant_published(),
            case != "system-ungranted"
        );
        assert_eq!(stopped.system_call().is_some(), case == "system-call");
        assert_eq!(stopped.broker_call().is_some(), case == "fixture-call");
        if let Some(digest) = observed {
            let stored = stopped
                .system_call()
                .map(|offer| offer.request_sha256())
                .or_else(|| stopped.broker_call().map(|offer| offer.request_sha256()))
                .unwrap();
            assert_eq!(stored, digest);
        }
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
            Some(0)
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
        println!("original {case}: actual Task/typed Call or ungranted refusal; original slot never advances from labels, joined cleanup/full parent/no pending call/event/terminal retained");
    }
}
