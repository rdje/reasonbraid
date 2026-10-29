//! Actual task-specific preparation custody/Ready/stop; no execution grant.
use super::*;
use reasonbraid_node::{
    GuestTaskPreparationCustody, GuestTaskPreparationExecution, HostGuestPreparationConfig,
};

#[tokio::test]
#[ignore = "actual original task preparation owning thread and fixed task image/runtime; explicit qualified artifacts required"]
async fn bound_native_task_preparation_thread_retains_original_task_and_custody() {
    for case in [
        "ready-stop",
        "receiver-drop",
        "queued-stop",
        "missing-runtime",
    ] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, task, _) = task_control::active(&stub, case).await;
        let scope = task.scope().clone();
        let expected = task.run().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture,Some(b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n"));
        let key = fixture.join("secrets/api-key.json");
        let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
        assert!(synthetic["value"]
            .as_str()
            .unwrap()
            .starts_with("synthetic-node-"));
        std::fs::remove_file(&key).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut guest = native_config(&fixture, port, 15000);
        if case == "missing-runtime" {
            guest = HostGuestConfig::new(
                &relative(&root, &fixture.join("missing-task-runtime.json")),
                guest.artifacts(),
                port,
                15000,
            )
            .unwrap();
        }
        let policy = HostGuestCallPolicy::new(
            &relative(&root, &fixture.join("provider.json")),
            port,
            host_calls::one(),
            2000,
        )
        .unwrap();
        let config = HostGuestPreparationConfig::new(
            guest,
            policy,
            &relative(&root, &fixture.join("attempts/worker/certificate.pem")),
        )
        .unwrap();
        let mut execution = GuestTaskPreparationExecution::spawn(task, config).unwrap();
        let control = execution.control().unwrap();
        let ready = execution.take_ready().unwrap();
        let observed = if case == "queued-stop" {
            drop(ready);
            control.request_stop();
            assert_eq!(
                control.start().unwrap_err().kind(),
                std::io::ErrorKind::Interrupted
            );
            None
        } else if case == "receiver-drop" {
            drop(ready);
            control.start().unwrap();
            None
        } else {
            control.start().unwrap();
            let observed = tokio::time::timeout(Duration::from_secs(7), ready).await;
            control.request_stop();
            Some(observed)
        };
        assert!(execution.joined_result().is_none());
        let joining = tokio::task::spawn_blocking(move || execution.into_result());
        let result = joining.await.unwrap().unwrap();
        if let Some(observed) = observed {
            let observed = observed.unwrap();
            if case == "missing-runtime" {
                assert!(observed.is_err());
            } else {
                assert_eq!(observed.unwrap().scope_id, scope.scope_id);
            }
        }
        let (custody, first) = result.into_parts();
        let active = match custody {
            GuestTaskPreparationCustody::Active(task) if case == "queued-stop" => {
                assert!(first.is_none());
                assert_eq!(task.run(), &expected);
                (*task).into_turn()
            }
            GuestTaskPreparationCustody::Stopped(stopped) => {
                assert_eq!(stopped.scope().scope_id, scope.scope_id);
                assert_eq!(stopped.task_run(), Some(&expected));
                assert!(stopped.task_answer().is_none());
                assert!(!stopped.execution_grant_published());
                assert!(stopped.broker_call().is_none());
                assert!(stopped.execution_observation().is_none());
                if case == "missing-runtime" {
                    assert!(first.is_some());
                    assert!(stopped.readiness().is_none());
                    assert!(!stopped.exit_status().unwrap().success());
                } else {
                    assert!(first.is_none());
                    assert!(stopped.readiness().is_some());
                    assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
                }
                (*stopped).into_turn()
            }
            other => panic!("unexpected original task custody: {other:?}; first={first:?}"),
        };
        assert_eq!(active.scope().scope_id, scope.scope_id);
        assert_eq!(active.scope().deadline, scope.deadline);
        // Extracting a generic view retains the task tag; it cannot bypass the
        // original task preparation gate or fabricate a new ordinary root.
        let (_, active) = active.prepare_guest_control().unwrap_err().into_parts();
        assert_eq!(active.scope().binding, scope.binding);
        assert_eq!(local.consumed().await, host_calls::parent());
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
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        println!("original task preparation {case}: original task/scope/cut and actual joined custody retained; no VM/source/credential/provider grant or terminal; full parent, one original outer boundary");
    }
}
