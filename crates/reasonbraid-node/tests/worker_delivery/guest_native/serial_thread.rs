//! Complete fixed owning execution; actual original root/VM/source/TLS.
use super::*;
use reasonbraid_adapter::RunRequest;
use reasonbraid_node::{
    prepare_guest_fixture, GuestFixtureSerialCustody, GuestFixtureSerialError,
    GuestFixtureSerialExecution, GuestFixtureSerialObservation, HostGuestPreparationConfig,
    GUEST_FIXTURE_PROFILE,
};

#[tokio::test]
#[ignore = "actual fixed owning root/VM/source/TLS; qualified serial-completion artifacts"]
async fn bound_native_original_serial_thread_and_metadata_recovery() {
    for pending in [false, true] {
        let stub = StubControlPlane::start().await;
        let reservation = BudgetDimensions {
            calls: Some(3),
            input_tokens: Some(6144),
            output_tokens: Some(6144),
            wall_clock_seconds: Some(60),
        };
        let limits = HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(2),
                input_tokens: Some(4096),
                output_tokens: Some(4096),
                wall_clock_seconds: Some(30),
            },
            262144,
            262144,
        )
        .unwrap();
        let (fixture, node, local, prepared) = host_calls::prepared_with_budgets(
            &stub,
            "native-full-serial-thread",
            reservation.clone(),
            limits,
        )
        .await;
        let scope = prepared.scope().clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(&fixture, None);
        for path in [
            fixture.join("provider.json"),
            fixture.join("attempts/worker/request.json"),
        ] {
            let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            value["model"] = json!("reasonbraid-probe-model");
            std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
        }
        let mut tls =
            host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
        let ready = tls.read();
        assert_eq!(ready["phase"], "ready");
        let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
        let canary = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let config = HostGuestPreparationConfig::new(
            native_config(&fixture, canary.local_addr().unwrap().port(), 18000),
            HostGuestCallPolicy::new(
                &relative(&root, &fixture.join("provider.json")),
                port,
                HostBudgetLimits::new(
                    BudgetDimensions {
                        calls: Some(1),
                        input_tokens: Some(2048),
                        output_tokens: Some(2048),
                        wall_clock_seconds: Some(10),
                    },
                    131072,
                    131072,
                )
                .unwrap(),
                4000,
            )
            .unwrap(),
            &relative(&root, &fixture.join("attempts/worker/certificate.pem")),
        )
        .unwrap();
        let request = RunRequest {
            payload: json!({"kind":"guest_fixture","profile":GUEST_FIXTURE_PROFILE,"version":1}),
            deadline: Some(scope.deadline),
            budget_hint: None,
        };
        let operation = scope.binding["operation_id"].as_str().unwrap();
        let attachment = prepare_guest_fixture(prepared, &request, operation).unwrap();
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        if pending {
            sqlx::query("CREATE TRIGGER refuse_full_thread_fact BEFORE INSERT ON host_call_facts WHEN NEW.kind='completed' BEGIN SELECT RAISE(FAIL,'labeled full execution metadata failure'); END")
                .execute(&pool).await.unwrap();
        }
        let mut execution = GuestFixtureSerialExecution::spawn(attachment, config).unwrap();
        let control = execution.control().unwrap();
        let mut observations = execution.take_observations().unwrap();
        assert!(execution.take_observations().is_none());
        control.start().unwrap();
        assert_eq!(
            control.start().unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        let mut seen = Vec::new();
        let mut pending_snapshot = None;
        // Observation futures own no root/source/join. Keep execution outside them.
        while let Some(event) = tokio::time::timeout(Duration::from_secs(25), observations.recv())
            .await
            .unwrap()
        {
            if event == GuestFixtureSerialObservation::CleanupPending {
                // Capture diagnostics without unwinding while the actual owner
                // awaits recovery. Repair/signal first, then assert after join.
                let retained_recovery = execution.cleanup_pending();
                let body_finished = execution.body_finished();
                let joined = execution.joined_result().is_some();
                let held = local.consumed().await;
                let status = node.journal().attempt_summary(&scope.attempt_id).await;
                let removed = sqlx::query("DROP TRIGGER refuse_full_thread_fact")
                    .execute(&pool)
                    .await;
                let signaled = control.retry_metadata();
                pending_snapshot = Some((
                    retained_recovery,
                    body_finished,
                    joined,
                    held,
                    status,
                    removed,
                    signaled,
                ));
            }
            seen.push(event);
        }
        let mut joining = tokio::task::spawn_blocking(move || execution.into_result());
        let result = (&mut joining).await.unwrap().unwrap();
        assert_eq!(seen.first(), Some(&GuestFixtureSerialObservation::Ready));
        if pending {
            let (retained_recovery, body_finished, joined, held, status, removed, signaled) =
                pending_snapshot.unwrap();
            assert!(
                retained_recovery,
                "pending source data remains observable outside SDK futures"
            );
            assert!(
                !body_finished && !joined,
                "original stack/join must remain held"
            );
            assert_eq!(held, reservation);
            assert_eq!(status.unwrap().status, "outcome_unknown");
            removed.unwrap();
            signaled.unwrap();
            assert_eq!(result.known_sources(), 0);
            assert!(!seen
                .iter()
                .any(|event| matches!(event, GuestFixtureSerialObservation::SourceReady { .. })));
            assert!(result.errors().iter().any(|error| matches!(error, GuestFixtureSerialError::Budget(error) if error.to_string().contains("labeled full execution metadata failure"))));
        } else {
            assert_eq!(
                seen,
                vec![
                    GuestFixtureSerialObservation::Ready,
                    GuestFixtureSerialObservation::SourceReady { count: 1 },
                    GuestFixtureSerialObservation::ExecutionObserved {
                        sequence: 1,
                        child_exit: 0
                    },
                ]
            );
            assert!(result.errors().is_empty(), "{:?}", result.errors());
            assert_eq!(result.known_sources(), 1);
        }
        let (custody, _retained_errors) = result.into_parts();
        match custody {
            GuestFixtureSerialCustody::Stopped(stopped) if !pending => {
                assert_eq!(stopped.scope().binding, scope.binding);
                assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
                assert!(stopped.execution_grant_published());
                assert_eq!(stopped.execution_observation().unwrap().sequence(), 1);
                assert_eq!(stopped.into_turn().parent().dimensions, reservation);
            }
            GuestFixtureSerialCustody::Uncertain(uncertain) if pending => {
                assert!(uncertain.recorded())
            }
            other => panic!("unexpected original custody: {other:?}"),
        }
        let finished = tls.finish();
        let state = &finished["state"];
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["handler_errors"], 0);
        let requests = state["requests"].as_array().unwrap();
        assert_eq!(requests.len(), 1, "metadata retry cannot redispatch");
        assert_eq!(requests[0]["tls"], "TLSv1.3");
        assert_eq!(requests[0]["credential_in_body"], false);
        for key in [
            "path_matches",
            "host_matches",
            "authorization_matches",
            "content_type_matches",
        ] {
            assert_eq!(requests[0][key], true);
        }
        assert_eq!(
            node.journal()
                .attempts_for_operation(operation)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            node.journal()
                .attempt_history(&scope.attempt_id)
                .await
                .unwrap()
                .len(),
            if pending { 2 } else { 1 }
        );
        let holds = node
            .journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap();
        assert_eq!(holds.dimensions().calls, Some(1));
        let facts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(facts, 2, "one original Dispatch/Completed, no new call");
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        pool.close().await;
        println!("full original serial thread pending={pending}: one original start/root/VM/source/TLS, bounded ordered data, actual joined owner, same frozen metadata recovery, full outer/no terminal");
    }
}
