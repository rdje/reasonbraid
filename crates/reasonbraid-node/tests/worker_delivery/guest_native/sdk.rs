//! Actual SDK1 data bridge and independent original host fixture-goal proof.
use super::*;
use reasonbraid_adapter::{
    Adapter, AttemptEvent, CancellationOutcome, InvokeOutcome, RunRequest, StatusLookupOutcome,
};
use reasonbraid_node::{
    prepare_guest_fixture_sdk, GuestFixtureSerialCustody, HostGuestPreparationConfig,
    HostTurnOutcome, GUEST_FIXTURE_PROFILE,
};

#[tokio::test]
#[ignore = "actual SDK1/original Node/VM/source/TLS and independent host-goal finisher; qualified serial-completion artifacts"]
async fn bound_native_original_sdk_fixture_keeps_host_goal_separate() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, config, request, mut tls, _canary) = fixture_run(
        &stub,
        "native-sdk-serial",
        2,
        std::time::Duration::from_secs(20),
    )
    .await;
    let reservation = prepared.parent().dimensions;
    let scope = prepared.scope().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let (adapter, execution) =
        prepare_guest_fixture_sdk(prepared, &request, operation, config).unwrap();

    assert_eq!(adapter.sdk_version(), "2");
    assert_eq!(
        adapter.capabilities().cancellation,
        reasonbraid_adapter::CancellationStrength::None
    );
    assert_eq!(
        adapter.cancel(operation).await,
        CancellationOutcome::Ignored
    );
    assert_eq!(
        adapter.query_status(operation).await,
        StatusLookupOutcome::Unsupported
    );
    assert_eq!(
        adapter
            .normalize_usage(&json!({"input_tokens":0}))
            .input_tokens,
        None
    );
    let mut invalid = request.clone();
    invalid.payload["prompt"] = json!("unsupported task");
    assert!(matches!(
        adapter.invoke(&invalid, operation).await,
        InvokeOutcome::FailedBeforeDispatch { .. }
    ));
    assert!(!execution.body_finished());
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    let outcome =
        tokio::time::timeout(Duration::from_secs(15), adapter.invoke(&request, operation))
            .await
            .unwrap();
    let InvokeOutcome::Accepted(ack, mut stream) = outcome else {
        panic!("actual source ack required");
    };
    assert!(ack.provider_request_id.is_none());
    assert!(matches!(
        adapter.invoke(&request, operation).await,
        InvokeOutcome::FailedBeforeDispatch { .. }
    ));
    // Completion must await actual consumed join, even if the body already ended.
    // Keep the joining task's handle until its original result is consumed.
    let mut joining = tokio::task::spawn_blocking(move || execution.into_result());
    let mut completed = 0;
    while let Some(event) = tokio::time::timeout(Duration::from_secs(15), stream.next())
        .await
        .unwrap()
    {
        match event {
            AttemptEvent::Completed { usage } => {
                assert!(usage.is_none());
                completed += 1;
            }
            AttemptEvent::OutputChunk { chunk } => assert!(chunk.len() < 128),
            other => panic!("unsupported fixture data event: {other:?}"),
        }
    }
    let joined = (&mut joining).await.unwrap().unwrap();
    assert_eq!(completed, 1);
    assert!(stream.next().await.is_none());
    assert!(joined.errors().is_empty(), "{:?}", joined.errors());
    assert_eq!(local.consumed().await, reservation);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let (custody, _errors) = joined.into_parts();
    let GuestFixtureSerialCustody::Stopped(stopped) = custody else {
        panic!("actual clean stopped guest required");
    };
    let digest = stopped.broker_call().unwrap().request_sha256().to_owned();
    assert_eq!(stopped.scope().binding, scope.binding);
    // SDK completion does not prove host goal: retain the same original root
    // as unknown until the owned TLS sink independently consumes its threads.
    let mut uncertain = stopped
        .into_turn()
        .prepare_uncertainty(
            "SDK execution finished; independent host fixture-goal proof outstanding".into(),
        )
        .unwrap();
    uncertain.record().await.unwrap();
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "outcome_unknown"
    );
    assert_eq!(local.consumed().await, reservation);
    let finished = tls.finish();
    assert!(outer::host_goal(&finished["state"], &digest));
    let mut finishing = uncertain
        .prepare_resolution(HostTurnOutcome::Completed {
            content: "trusted host verified exact original TLS fixture POST after SDK join".into(),
        })
        .unwrap();
    let receipt = finishing.finish().await.unwrap().clone();
    assert!(finishing.locally_settled());
    assert_eq!(receipt.scope_id(), scope.scope_id);
    assert_eq!(receipt.attempt_id(), scope.attempt_id);
    assert_eq!(receipt.measured().calls, Some(1));
    assert_eq!(
        node.journal()
            .attempts_for_operation(operation)
            .await
            .unwrap()
            .len(),
        1
    );
    let history = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    assert_eq!(history.len(), 3);
    assert_eq!(history[0].to_status, "dispatched");
    assert_eq!(history[1].to_status, "outcome_unknown");
    assert_eq!(history[2].to_status, "completed");
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    assert!(
        stub.events().is_empty(),
        "no report transmitted without delivery workflow"
    );
    println!("original SDK1 fixture: exact once binding/actual source ack/None ID, bounded opaque output/one Completed after actual join, unknown usage/cancel ignored/status unsupported; original root stays full/unknown until independent exact TLS host-goal proof, then one original terminal/settlement");
}

// Guard remains first in the tuple binding, so original Node/owners drop before
// its fixture directory. Runtime inputs stay explicit and repository-relative.
pub(super) async fn fixture_run(
    stub: &StubControlPlane,
    tag: &str,
    calls: u64,
    lifetime: std::time::Duration,
) -> (
    Fixture,
    Node,
    std::sync::Arc<LocalBudget>,
    reasonbraid_node::PreparedHostTurn,
    HostGuestPreparationConfig,
    RunRequest,
    host_complete::TlsFixture,
    std::net::TcpListener,
) {
    fixture_run_with_mode(stub, tag, calls, lifetime, "positive").await
}

pub(super) async fn fixture_run_with_mode(
    stub: &StubControlPlane,
    tag: &str,
    calls: u64,
    lifetime: std::time::Duration,
    mode: &str,
) -> (
    Fixture,
    Node,
    std::sync::Arc<LocalBudget>,
    reasonbraid_node::PreparedHostTurn,
    HostGuestPreparationConfig,
    RunRequest,
    host_complete::TlsFixture,
    std::net::TcpListener,
) {
    let reservation = BudgetDimensions {
        calls: Some(calls + 1),
        input_tokens: Some(2048 * (calls + 1)),
        output_tokens: Some(2048 * (calls + 1)),
        wall_clock_seconds: Some(if calls == 2 { 60 } else { 90 }),
    };
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(calls),
            input_tokens: Some(2048 * calls),
            output_tokens: Some(2048 * calls),
            wall_clock_seconds: Some(if calls == 2 { 30 } else { 60 }),
        },
        131072 * calls,
        131072 * calls,
    )
    .unwrap();
    let (fixture, node, local, prepared) =
        host_calls::prepared_with_cut(stub, tag, reservation, limits, lifetime).await;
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
    let canary = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    if matches!(
        mode,
        "network-actions" | "redirect-canary" | "unsupported-mcp"
    ) {
        private_file(
            &fixture.join("attempts/worker/action-canary.json"),
            &json!({"version":1,"port":canary.local_addr().unwrap().port()}),
        );
    }
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), mode);
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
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
    (fixture, node, local, prepared, config, request, tls, canary)
}
