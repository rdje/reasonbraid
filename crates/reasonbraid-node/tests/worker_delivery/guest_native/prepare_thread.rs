//! Actual fixed preparation thread; no VM execution or source/provider grant.
use super::*;
use reasonbraid_node::{
    GuestFixturePreparationCustody, GuestFixturePreparationExecution, HostGuestPreparationConfig,
};

#[tokio::test]
#[ignore = "actual original owned preparation/Ready/stop, qualified guest artifacts and installed public runtime"]
async fn bound_native_original_preparation_thread_retains_turn_and_join() {
    for case in ["ready-stop", "receiver-drop", "queued-stop"] {
        let stub = StubControlPlane::start().await;
        let limits = HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(2),
                input_tokens: Some(20),
                output_tokens: Some(20),
                wall_clock_seconds: Some(30),
            },
            8192,
            32768,
        )
        .unwrap();
        let (fixture, node, local, turn) =
            host_calls::active_with_limits(&stub, case, limits).await;
        let scope = turn.scope().clone();
        let parent = turn.parent().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture, Some(b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n"));
        let key = fixture.join("secrets/api-key.json");
        let secret: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
        assert!(secret["value"]
            .as_str()
            .unwrap()
            .starts_with("synthetic-node-"));
        std::fs::remove_file(&key).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let guest = native_config(&fixture, port, 15000);
        let policy = HostGuestCallPolicy::new(
            &relative(&root, &fixture.join("provider.json")),
            port,
            HostBudgetLimits::new(
                BudgetDimensions {
                    calls: Some(1),
                    input_tokens: Some(10),
                    output_tokens: Some(10),
                    wall_clock_seconds: Some(10),
                },
                4096,
                16384,
            )
            .unwrap(),
            2000,
        )
        .unwrap();
        assert!(
            HostGuestPreparationConfig::new(guest.clone(), policy.clone(), "../foreign-ca")
                .is_err()
        );
        let config = HostGuestPreparationConfig::new(
            guest,
            policy,
            &relative(&root, &fixture.join("attempts/worker/certificate.pem")),
        )
        .unwrap();
        let mut execution = GuestFixturePreparationExecution::spawn(turn, config).unwrap();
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
        // The actual blocking join stays off the reactor; keep its handle until
        // the original result is consumed, even if Ready observation failed.
        let mut joining = tokio::task::spawn_blocking(move || execution.into_result());
        let result = (&mut joining).await.unwrap().unwrap();
        if let Some(observed) = observed {
            assert_eq!(observed.unwrap().unwrap().scope_id, scope.scope_id);
        }
        assert!(
            result.first_error().is_none(),
            "actual first cause: {:?}",
            result.first_error()
        );
        let (custody, error) = result.into_parts();
        assert!(error.is_none());
        let active = match custody {
            GuestFixturePreparationCustody::Active(active) if case == "queued-stop" => *active,
            GuestFixturePreparationCustody::Stopped(stopped) if case != "queued-stop" => {
                assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
                assert!(stopped.readiness().is_some());
                assert!(!stopped.execution_grant_published());
                assert!(stopped.broker_call().is_none());
                assert!(stopped.execution_observation().is_none());
                (*stopped).into_turn()
            }
            other => panic!("unexpected actual original custody: {other:?}"),
        };
        assert_eq!(active.scope().binding, scope.binding);
        assert_eq!(active.parent(), &parent);
        assert_eq!(local.consumed().await, parent.dimensions);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(0)
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        assert!(!key.exists());
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        println!("original preparation thread {case}: actual original turn/Ready or queued stop, joined worker/direct cleanup, no execution grant/Call/observation/credential/contact, full root/no terminal");
    }
}
