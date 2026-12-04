//! SDK and host consumers must share the physical operation's dispatch owner.
use super::*;
use reasonbraid_node::HostBudgetLimits;
use std::sync::{atomic::Ordering, Arc};

fn parent() -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(100),
        output_tokens: Some(100),
        wall_clock_seconds: Some(60),
    }
}
fn limits() -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        },
        64,
        64,
    )
    .unwrap()
}

#[tokio::test]
async fn mixed_host_sdk_ownership_keeps_prepared_host_work_out_of_adapter() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "mixed-host-sdk").await;
    node.reconcile().await.unwrap();
    let command = seed_with_reservation(
        node.journal(),
        "mixed-host-sdk",
        serde_json::to_value(parent()).unwrap(),
    )
    .await;
    let now = Utc::now();
    let operation = node
        .journal()
        .ensure_operation(&command, now.into())
        .await
        .unwrap()
        .operation_id;
    node.journal()
        .prepare_attempt("patt_host_owner", &operation, now.into())
        .await
        .unwrap();
    let local = Arc::new(LocalBudget::new(parent()));
    let owner = node
        .prepare_host_turn(
            "patt_host_owner",
            limits(),
            (now + chrono::Duration::seconds(20)).into(),
            local.clone(),
        )
        .await
        .unwrap();
    let original = node
        .journal()
        .attempt_summary("patt_host_owner")
        .await
        .unwrap();
    let history = node
        .journal()
        .attempt_history("patt_host_owner")
        .await
        .unwrap();
    let adapter = completing_adapter();
    let calls = adapter.invocation_counter();
    let worker = worker_with(&node, adapter);
    let item = node.journal().work_items().await.unwrap().remove(0);
    worker.process(&item).await.unwrap();
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "ordinary SDK1 must not run host-owned work"
    );
    assert_eq!(
        node.journal()
            .attempt_summary("patt_host_owner")
            .await
            .unwrap(),
        original
    );
    assert_eq!(
        node.journal()
            .attempt_history("patt_host_owner")
            .await
            .unwrap(),
        history
    );
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(stub.events().is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(local.consumed().await, parent());
    // Bypass the Worker's friendly precheck: the actual paid supervisor gate
    // must independently refuse, without even creating an SDK attempt.
    let adapter = completing_adapter();
    let direct_calls = adapter.invocation_counter();
    let sdk_local = LocalBudget::new(parent());
    let request = reasonbraid_adapter::RunRequest {
        payload: json!({"prompt":"ordinary SDK"}),
        deadline: None,
        budget_hint: None,
    };
    let direct = reasonbraid_node::execute_attempt(
        node.journal(),
        &adapter,
        &operation,
        &request,
        owner.parent(),
        &sdk_local,
    )
    .await;
    assert!(
        matches!(
            direct,
            Err(reasonbraid_node::SupervisorError::HostOwnedOperation { .. })
        ),
        "paid gate must defer to host ownership: {direct:?}"
    );
    assert_eq!(direct_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        sdk_local.consumed().await,
        BudgetDimensions {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        },
        "only the SDK's never-dispatched local reserve releases"
    );
    assert_eq!(local.consumed().await, parent());
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        node.journal()
            .attempt_history("patt_host_owner")
            .await
            .unwrap(),
        history
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    drop(owner);

    // Deterministic SDK-first proves ordinary work still executes; the actual
    // concurrent leg must choose one owner, regardless of lock acquisition order.
    for case in ["sdk-first", "concurrent"] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node) = node_at(&stub, case).await;
        node.reconcile().await.unwrap();
        let command = seed_with_reservation(
            node.journal(),
            case,
            serde_json::to_value(parent()).unwrap(),
        )
        .await;
        let now = Utc::now();
        let operation = node
            .journal()
            .ensure_operation(&command, now.into())
            .await
            .unwrap()
            .operation_id;
        node.journal()
            .prepare_attempt("patt_host_candidate", &operation, now.into())
            .await
            .unwrap();
        let payload: Value =
            serde_json::from_str(&node.journal().work_items().await.unwrap()[0].payload).unwrap();
        let reservation: reasonbraid_core::ReservationReference =
            serde_json::from_value(payload["reservation"].clone()).unwrap();
        let host_local = Arc::new(LocalBudget::new(parent()));
        let sdk_local = LocalBudget::new(parent());
        let adapter = completing_adapter();
        let sdk_calls = adapter.invocation_counter();
        let deadline = now + chrono::Duration::seconds(20);
        let (host, sdk) = if case == "concurrent" {
            tokio::join!(
                node.prepare_host_turn(
                    "patt_host_candidate",
                    limits(),
                    deadline.into(),
                    host_local.clone()
                ),
                reasonbraid_node::execute_attempt(
                    node.journal(),
                    &adapter,
                    &operation,
                    &request,
                    &reservation,
                    &sdk_local
                )
            )
        } else {
            let sdk = reasonbraid_node::execute_attempt(
                node.journal(),
                &adapter,
                &operation,
                &request,
                &reservation,
                &sdk_local,
            )
            .await;
            let host = node
                .prepare_host_turn(
                    "patt_host_candidate",
                    limits(),
                    deadline.into(),
                    host_local.clone(),
                )
                .await;
            (host, sdk)
        };
        match (host, sdk) {
            (Ok(owner), Err(reasonbraid_node::SupervisorError::HostOwnedOperation { .. })) => {
                assert_eq!(sdk_calls.load(Ordering::SeqCst), 0);
                assert_eq!(host_local.consumed().await, parent());
                assert_eq!(sdk_local.consumed().await.calls, Some(0));
                assert_eq!(
                    node.journal()
                        .attempts_for_operation(&operation)
                        .await
                        .unwrap()
                        .len(),
                    1
                );
                drop(owner);
            }
            (Err(_), Ok(report)) => {
                assert_eq!(sdk_calls.load(Ordering::SeqCst), 1);
                assert_eq!(
                    report.final_state,
                    reasonbraid_core::ProviderAttemptState::Completed
                );
                assert_eq!(host_local.consumed().await, BudgetDimensions::default());
                assert_eq!(sdk_local.consumed().await.calls, Some(1));
                assert_eq!(
                    node.journal()
                        .attempts_for_operation(&operation)
                        .await
                        .unwrap()
                        .len(),
                    2
                );
            }
            other => panic!("mixed paths must choose one owner: {other:?}"),
        }
        assert_eq!(
            node.journal()
                .attempt_summary("patt_host_candidate")
                .await
                .unwrap()
                .status,
            "prepared"
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}
