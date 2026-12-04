//! Exact task SDK1 data and independent original owning join; no host proof.
use super::*;
use reasonbraid_adapter::{
    Adapter, AttemptEvent, CancellationOutcome, InvokeOutcome, StatusLookupOutcome,
};
use reasonbraid_node::{GuestTaskSerialCustody, HostGuestPreparationConfig};

#[tokio::test]
#[ignore = "actual original task SDK/VM/source/TLS and owning join; qualified task artifacts/native runtime required"]
async fn bound_native_task_sdk_preserves_exact_binding_answer_and_join() {
    for case in ["normal", "pre-ack-refusal", "unused-binding"] {
        sdk_case(case).await;
    }
}

async fn sdk_case(case: &str) {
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
    let root_limits = HostBudgetLimits::new(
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
    let (fixture, node, local, prepared, work, _raw) = task_binding::prepared_with_spec(
        &stub,
        case,
        None,
        chrono::Duration::seconds(25),
        task_binding::TaskSpec {
            parent,
            limits: root_limits,
            objective: "Original SDK task Ω\n$(literal)".into(),
        },
    )
    .await;
    let scope = prepared.scope().clone();
    let run = reasonbraid_node::GuestTaskRun::from_work(&work, scope.deadline.into()).unwrap();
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
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut guest = native_config(&fixture, listener.local_addr().unwrap().port(), 18000);
    if case == "pre-ack-refusal" {
        guest = HostGuestConfig::new(
            &relative(&root, &fixture.join("missing-task-sdk-runtime.json")),
            guest.artifacts(),
            listener.local_addr().unwrap().port(),
            18000,
        )
        .unwrap();
    }
    let config = HostGuestPreparationConfig::new(
        guest,
        HostGuestCallPolicy::new(
            &relative(&root, &fixture.join("provider.json")),
            port,
            maximum,
            5000,
        )
        .unwrap(),
        &relative(&root, &fixture.join("attempts/worker/certificate.pem")),
    )
    .unwrap();
    let request = run.request();
    let operation = scope.binding["operation_id"].as_str().unwrap().to_owned();
    // Refusal returns the same original preparation and all operator data,
    // so a later valid binding needs neither another root nor another task.
    let error =
        reasonbraid_node::prepare_guest_task_sdk(prepared, &request, "wrong-operation", config)
            .unwrap_err();
    let reasonbraid_node::GuestTaskSdkPrepareError::Attachment { error, config } = *error else {
        panic!("exact original binding refusal required")
    };
    let (_error, prepared) = error.into_parts();
    assert_eq!(prepared.scope().binding, scope.binding);
    let (adapter, execution) =
        reasonbraid_node::prepare_guest_task_sdk(prepared, &request, &operation, config).unwrap();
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
    assert_eq!(
        adapter
            .normalize_usage(&json!({"input_tokens":0,"cost":0}))
            .input_tokens,
        None
    );
    for change in ["operation", "objective", "deadline", "budget", "selector"] {
        let mut changed = request.clone();
        let mut op = operation.clone();
        match change {
            "operation" => op.push('x'),
            "objective" => changed.payload["work"]["objective"] = json!("different task"),
            "deadline" => {
                changed.deadline = Some((scope.deadline + chrono::Duration::seconds(1)).into())
            }
            "budget" => changed.budget_hint = Some(json!({"calls":0})),
            _ => changed.payload["command"] = json!("unsupported"),
        }
        assert!(matches!(
            adapter.invoke(&changed, &op).await,
            InvokeOutcome::FailedBeforeDispatch { .. }
        ));
    }
    assert!(!execution.body_finished());
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    let result;
    if case == "unused-binding" {
        drop(adapter);
        result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
    } else if case == "pre-ack-refusal" {
        // Even a closed observation channel cannot become a false safe refusal.
        let pending =
            tokio::time::timeout(Duration::from_secs(2), adapter.invoke(&request, &operation))
                .await;
        let was_pending = pending.is_err();
        result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        assert!(was_pending);
        assert!(matches!(
            adapter.invoke(&request, &operation).await,
            InvokeOutcome::FailedBeforeDispatch { .. }
        ));
        drop(adapter);
    } else {
        let invoked = tokio::time::timeout(
            Duration::from_secs(15),
            adapter.invoke(&request, &operation),
        )
        .await
        .unwrap();
        let InvokeOutcome::Accepted(ack, mut stream) = invoked else {
            panic!("actual known source acknowledgement required")
        };
        assert!(ack.provider_request_id.is_none());
        assert!(matches!(
            adapter.invoke(&request, &operation).await,
            InvokeOutcome::FailedBeforeDispatch { .. }
        ));
        // The observation future may be canceled; original owner stays outside.
        // No buffered output or Completed can precede consuming its actual join.
        let before_join = tokio::time::timeout(Duration::from_millis(100), stream.next()).await;
        let output_was_pending = before_join.is_err();
        result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        let mut chunks = Vec::new();
        let mut completions = 0;
        while let Some(event) = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .unwrap()
        {
            match event {
                AttemptEvent::OutputChunk { chunk } => {
                    assert_eq!(completions, 0);
                    chunks.push(chunk);
                }
                AttemptEvent::Completed { usage } => {
                    assert!(usage.is_none());
                    completions += 1;
                }
                other => panic!("unsupported task SDK event: {other:?}"),
            }
        }
        assert!(output_was_pending);
        assert_eq!(chunks, ["reasonbraid synthetic startup response"]);
        assert_eq!(completions, 1);
        assert!(stream.next().await.is_none());
        drop(stream);
        drop(adapter);
    }
    let finished_tls = tls.finish();
    assert_eq!(finished_tls["state"]["threads_consumed"], true);
    assert_eq!(result.run(), &run);
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    match result.custody() {
        GuestTaskSerialCustody::Stopped(stopped) if case == "normal" => {
            assert_eq!(result.known_sources(), 1);
            assert!(result.errors().is_empty());
            assert_eq!(
                result.answer().unwrap().bytes(),
                b"reasonbraid synthetic startup response"
            );
            assert_eq!(stopped.scope().binding, scope.binding);
            assert_eq!(stopped.task_run(), Some(&run));
            assert_eq!(
                finished_tls["state"]["requests"].as_array().unwrap().len(),
                1
            );
        }
        GuestTaskSerialCustody::Attachment(attachment) if case == "unused-binding" => {
            assert_eq!(
                attachment.phase(),
                reasonbraid_node::GuestTaskPhase::Prepared
            );
            assert_eq!(attachment.scope().scope_id, scope.scope_id);
            assert!(result.answer().is_none());
            assert_eq!(result.known_sources(), 0);
            assert_eq!(
                finished_tls["state"]["requests"].as_array().unwrap().len(),
                0
            );
        }
        GuestTaskSerialCustody::Uncertain(uncertain) if case == "pre-ack-refusal" => {
            assert!(uncertain.recorded());
            assert_eq!(result.errors().len(), 1);
            assert!(result.answer().is_none());
            assert_eq!(result.known_sources(), 0);
            assert_eq!(
                finished_tls["state"]["requests"].as_array().unwrap().len(),
                0
            );
        }
        custody => panic!("unexpected original task custody: {custody:?}"),
    }
    println!(
        "task_sdk_case={case} known_sources={} errors={} answer_bytes={} host_terminal=false",
        result.known_sources(),
        result.errors().len(),
        result.answer().map_or(0, |a| a.bytes().len())
    );
    drop(listener);
}
