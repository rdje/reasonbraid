//! Actual original system input/source/request preparation, no producer child.
use super::*;
use reasonbraid_node::{GuestSystemSerialEvent, HostGuestSystemCallPolicy};

#[tokio::test]
#[ignore = "actual original system Call/hold/protected Task request/preparation; explicitly qualified Task artifacts/native runtime required"]
async fn bound_native_system_source_preparation_retains_task_request_cut_and_failed_input() {
    for case in [
        "prepared",
        "mutated-request",
        "edited-task",
        "same-byte-replacement",
        "expired",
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
            "Return the synthetic original system preparation response.".into(),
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
        let request = root.join(offer.work()).join("request.json");
        let original = std::fs::read(&request).unwrap();
        let input = worker.reserve_system_producer_input().await.unwrap();
        let call_id = input.hold().call_id.clone();
        if case == "mutated-request" {
            let mut changed = original.clone();
            changed[0] ^= 1;
            std::fs::write(&request, changed).unwrap();
        }
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("replacement before system source preparation");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        }
        let recovered = match input.prepare_system_source().await {
            Ok(prepared) => {
                assert!(matches!(
                    case,
                    "prepared" | "same-byte-replacement" | "expired"
                ));
                prepared.check().unwrap();
                assert_eq!(prepared.hold().call_id, call_id);
                assert_eq!(prepared.hold().maximum, maximum);
                assert_eq!(prepared.config().profile(), relative(&root, &profile));
                assert_eq!(prepared.config().work(), offer.work());
                assert!((1..=5000).contains(&prepared.config().lifetime_ms()));
                let frame = prepared.preparation_frame().unwrap();
                assert_eq!(
                    u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
                    frame.len() - 4
                );
                let row: Value = serde_json::from_slice(&frame[4..]).unwrap();
                assert_eq!(row["protocol"], 1);
                assert_eq!(row["kind"], "prepare_system_source");
                assert_eq!(row["system"]["kind"], "prepare_system");
                assert_eq!(row["system"]["scope_id"], scope.scope_id);
                assert_eq!(row["system"]["call_id"], call_id);
                assert_eq!(row["system"]["profile"], relative(&root, &profile));
                assert_eq!(row["system"]["work"], offer.work());
                assert_eq!(row["call"]["protocol"], 2);
                assert_eq!(row["call"]["request_bytes"], offer.request_bytes());
                assert_eq!(row["call"]["request_sha256"], offer.request_sha256());
                let first = row["system"]["lifetime_ms"].as_u64().unwrap();
                assert!(first <= prepared.config().lifetime_ms());
                if case == "same-byte-replacement" {
                    std::fs::rename(
                        &request,
                        request.with_file_name("held-original-request.json"),
                    )
                    .unwrap();
                    std::fs::write(&request, &original).unwrap();
                    std::fs::set_permissions(&request, std::fs::Permissions::from_mode(0o600))
                        .unwrap();
                    assert!(prepared.check().is_err());
                    assert!(prepared.preparation_frame().is_err());
                } else if case == "expired" {
                    tokio::time::sleep(Duration::from_millis(prepared.config().lifetime_ms() + 2))
                        .await;
                    assert!(prepared.check().is_err());
                    assert!(prepared.preparation_frame().is_err());
                } else {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                    let later = prepared.preparation_frame().unwrap();
                    let later: Value = serde_json::from_slice(&later[4..]).unwrap();
                    assert!(later["system"]["lifetime_ms"].as_u64().unwrap() < first);
                    assert_eq!(std::fs::read(&request).unwrap(), original);
                }
                prepared.into_input()
            }
            Err(error) => {
                assert!(matches!(case, "mutated-request" | "edited-task"));
                let (error, input) = error.into_parts();
                let expected = if case == "edited-task" {
                    "original task command payload changed"
                } else {
                    "original task source request mismatch"
                };
                assert!(error.to_string().contains(expected), "{error}");
                input
            }
        };
        assert_eq!(recovered.hold().call_id, call_id);
        assert!(std::ptr::eq(recovered.offer(), offer));
        // Returning this same input never resets its preparation attempt/cut.
        let error = recovered.prepare_system_source().await.unwrap_err();
        let (_, recovered) = error.into_parts();
        let pending = recovered.into_pending().unwrap();
        assert!(std::ptr::eq(pending.turn(), worker.turn()));
        assert_eq!(pending.hold().call_id, call_id);
        assert!(node
            .journal()
            .host_call_facts(&call_id)
            .await
            .unwrap()
            .is_empty());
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
        println!("original system preparation {case}: protected Task request/source/work or retained refusal, original cut/once/hold/full parent; no source child/Dispatch/fact/event/terminal");
    }
}
