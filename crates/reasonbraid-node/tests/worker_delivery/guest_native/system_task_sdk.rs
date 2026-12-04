//! Exact system SDK DATA and independent original Task/source/thread custody.
use super::*;
use reasonbraid_adapter::{Adapter, CancellationOutcome, InvokeOutcome, StatusLookupOutcome};
use reasonbraid_node::{
    GuestSystemTaskSdkPrepareError, GuestSystemTaskSerialCustody, HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual original system Task SDK binding/pre-ack source refusal/owning joins; synthetic key removed, no provider grant"]
async fn bound_native_system_task_sdk_retains_exact_binding_and_pre_ack_uncertainty() {
    for case in ["unused-binding", "pre-ack-source-refusal"] {
        let stub = StubControlPlane::start().await;
        let parent = BudgetDimensions {
            calls: Some(3),
            input_tokens: Some(6144),
            output_tokens: Some(6144),
            wall_clock_seconds: Some(60),
        };
        let maximum = HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(2048),
                output_tokens: Some(2048),
                wall_clock_seconds: Some(10),
            },
            131072,
            131072,
        )
        .unwrap();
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
        let (fixture, node, local, prepared, work, _) = task_binding::prepared_with_spec(
            &stub,
            case,
            None,
            chrono::Duration::seconds(25),
            task_binding::TaskSpec {
                parent,
                limits,
                objective: "Original bounded system SDK Task Ω".into(),
            },
        )
        .await;
        let scope = prepared.scope().clone();
        let run = reasonbraid_node::GuestTaskRun::from_work(&work, scope.deadline.into()).unwrap();
        let request = run.request();
        let operation = scope.binding["operation_id"].as_str().unwrap().to_owned();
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
        let policy =
            HostGuestSystemCallPolicy::new(&relative(&root, &profile), maximum, 5000).unwrap();
        let error = reasonbraid_node::prepare_guest_system_task_sdk(
            prepared,
            &request,
            "wrong-operation",
            guest,
            policy,
        )
        .unwrap_err();
        let GuestSystemTaskSdkPrepareError::Attachment {
            error,
            guest,
            policy,
        } = *error
        else {
            panic!("original preparation and both settings required")
        };
        let (_, prepared) = error.into_parts();
        assert_eq!(prepared.scope().scope_id, scope.scope_id);
        assert_eq!(prepared.scope().binding, scope.binding);
        let (adapter, execution) = reasonbraid_node::prepare_guest_system_task_sdk(
            prepared, &request, &operation, guest, policy,
        )
        .unwrap();
        assert_eq!(adapter.sdk_version(), "2");
        assert_eq!(
            adapter.capabilities(),
            reasonbraid_node::GuestTaskRun::capabilities()
        );
        assert_eq!(
            adapter.cancel(&operation).await,
            CancellationOutcome::Ignored
        );
        assert_eq!(
            adapter.query_status(&operation).await,
            StatusLookupOutcome::Unsupported
        );
        let normalized =
            adapter.normalize_usage(&json!({"input_tokens":0,"output_tokens":0,"cost":0}));
        assert!(normalized.input_tokens.is_none());
        assert!(normalized.output_tokens.is_none());
        assert!(normalized.cost.is_none());
        for field in ["operation", "objective", "deadline", "budget", "selector"] {
            let mut changed = request.clone();
            let mut op = operation.clone();
            match field {
                "operation" => op.push('x'),
                "objective" => {
                    changed.payload["work"]["objective"] = json!("changed original Task")
                }
                "deadline" => {
                    changed.deadline = Some((scope.deadline + chrono::Duration::seconds(1)).into())
                }
                "budget" => changed.budget_hint = Some(json!({"calls":0})),
                _ => changed.payload["command"] = json!("untrusted selector"),
            }
            assert!(matches!(
                adapter.invoke(&changed, &op).await,
                InvokeOutcome::FailedBeforeDispatch { .. }
            ));
        }
        assert!(!execution.body_finished());
        assert!(!execution.cleanup_pending());
        assert!(execution.joined_result().is_none());
        assert!(node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .is_empty());
        if case == "unused-binding" {
            drop(adapter);
        } else {
            {
                let mut invocation = Box::pin(adapter.invoke(&request, &operation));
                tokio::time::timeout(Duration::from_secs(25), async {
                    tokio::select! {
                        result = invocation.as_mut() => panic!(
                            "source refusal cannot become SDK acknowledgement or safe failure: {result:?}"
                        ),
                        () = async {
                            while !execution.body_finished() {
                                tokio::time::sleep(Duration::from_millis(10)).await;
                            }
                        } => (),
                    }
                })
                .await
                .unwrap();
                std::future::poll_fn(|cx| {
                    match std::future::Future::poll(invocation.as_mut(), cx) {
                        std::task::Poll::Pending => std::task::Poll::Ready(()),
                        std::task::Poll::Ready(result) => {
                            panic!("closed pre-ack uncertainty returned: {result:?}")
                        }
                    }
                })
                .await;
            }
            assert!(matches!(
                adapter.invoke(&request, &operation).await,
                InvokeOutcome::FailedBeforeDispatch { .. }
            ));
            drop(adapter);
        }
        let result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result.run(), &run);
        assert_eq!(result.known_sources(), 0);
        assert!(result.answer().is_none());
        let first = result.errors().as_ptr();
        let reasonbraid_node::GuestSystemTaskFinishError::Unverified(result) =
            result.prepare_finish().unwrap_err()
        else {
            panic!("original failed/unused SDK result cannot finish root")
        };
        assert_eq!(result.errors().as_ptr(), first);
        let (custody, errors, answer) = result.into_parts();
        assert!(answer.is_none());
        match custody {
            GuestSystemTaskSerialCustody::Attachment(original) if case == "unused-binding" => {
                assert_eq!(original.phase(), reasonbraid_node::GuestTaskPhase::Prepared);
                assert_eq!(original.run(), &run);
                assert_eq!(original.scope().scope_id, scope.scope_id);
                assert!(errors.is_empty());
            }
            GuestSystemTaskSerialCustody::Uncertain(original)
                if case == "pre-ack-source-refusal" =>
            {
                assert!(original.recorded());
                assert!(errors.iter().any(|error| matches!(
                    error,
                    reasonbraid_node::GuestSystemTaskSerialError::Source(
                        reasonbraid_node::GuestSystemSerialSourceError::Source {
                            index: 0,
                            phase: reasonbraid_node::GuestSystemSourceCallPhase::ReadinessFailed
                        }
                    )
                )));
                assert!(errors.iter().any(|error| matches!(
                    error,
                    reasonbraid_node::GuestSystemTaskSerialError::Io(_)
                )));
            }
            other => panic!(
                "unexpected original system SDK custody {case}: {other:?}, errors={errors:?}"
            ),
        }
        let stored = node
            .journal()
            .host_budget_scope(&scope.scope_id)
            .await
            .unwrap();
        assert_eq!(stored.scope_id, scope.scope_id);
        assert_eq!(stored.attempt_id, scope.attempt_id);
        assert_eq!(stored.binding, scope.binding);
        assert_eq!(stored.limits, scope.limits);
        assert_eq!(stored.deadline, scope.deadline);
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        let dispatch: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='dispatch'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(dispatch, 0);
        let unused: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='unused'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(unused, i64::from(case == "pre-ack-source-refusal"));
        db.close().await;
        let history = node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap();
        let expected: &[&str] = if case == "unused-binding" {
            &[]
        } else {
            &["dispatched", "outcome_unknown"]
        };
        assert_eq!(
            history
                .iter()
                .map(|row| row.to_status.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(local.consumed().await, parent);
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!key.exists());
        println!("original system SDK {case}: exact data/once claim/pre-ack uncertainty and independent original root/source/guest/thread joins; no grant/provider/ack/output/completion/terminal");
    }
}
