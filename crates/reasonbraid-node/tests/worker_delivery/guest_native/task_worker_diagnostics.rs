//! Retain the original nested refusal without manufacturing completion evidence.
use super::*;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{GuestTaskAdapter, GuestTaskWorkerConfig};

#[tokio::test]
#[ignore = "actual original task preparation refusal before child/VM/provider; supported Darwin arm64 only"]
async fn task_worker_preserves_nested_preparation_cause_and_original_custody() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, operation, _, _) = task_binding::seeded_with_spec(
        &stub,
        "task-preparation-cause",
        None,
        task_binding::TaskSpec {
            parent: task_work::parent(),
            limits: task_work::limits(),
            objective: "Retain original preparation refusal".into(),
        },
    )
    .await;
    let root = reasonbraid_core::repository_root().unwrap();
    let provider = relative(&root, &fixture.join("provider.json"));
    let config = GuestTaskWorkerConfig::parse(
        &serde_json::to_vec(&json!({
            "version":1,
            "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,"output_tokens":4096,"wall_clock_seconds":30,"request_bytes":262144,"response_bytes":262144}},
            "guest":{"runtime_profile":relative(&root,&fixture.join("missing-runtime.json")),"artifacts":relative(&root,&fixture.join("missing-artifacts")),"host_control_port":4312,"lifetime_ms":18000},
            "call":{"provider_profile":provider,"fixture_port":4313,"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,"request_bytes":131072,"response_bytes":131072}},
            // Parsing treats these as canonical data. Protected broker
            // preparation rejects this alias before starting any child.
            "certificate":provider
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        config.preparation().certificate(),
        config.preparation().policy().provider_profile()
    );
    let worker = Worker::<GuestTaskAdapter>::new_guest_task(
        node.clone(),
        config,
        local.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let item = node.journal().work_items().await.unwrap().remove(0);
    let error = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match worker.process(&item).await {
                Err(error) => break error,
                Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    })
    .await
    .unwrap();
    let repeated = worker.process(&item).await.unwrap_err();
    drop(worker); // Consume actual owning joins before inspecting retained facts.
    assert!(
        error
            .to_string()
            .contains("fixed guest broker preparation refused"),
        "the original protected policy refusal must survive nested custody: {error}"
    );
    assert!(error
        .to_string()
        .contains("original task completion unverified"));
    assert_eq!(repeated.to_string(), error.to_string());
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "dispatched");
    assert_eq!(local.consumed().await, task_work::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(!fixture.join("runtime-attempts").exists());
    // Reopening recovery keeps the original uncertainty, never a new attempt,
    // refund, terminal or result report merely because the cause is readable.
    node.journal().recover(UtcTimestamp::now()).await.unwrap();
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "outcome_unknown");
}
