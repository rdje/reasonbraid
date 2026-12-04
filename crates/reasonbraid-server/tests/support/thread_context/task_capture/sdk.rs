//! Actual SDK supervisor custody; no SourceReady/VM/provider success claim.
use super::*;
use reasonbraid_adapter::{Adapter, InvokeOutcome};
use reasonbraid_node::{
    prepare_guest_context_task_sdk, GuestTaskFinishError, GuestTaskPhase,
    GuestTaskPreparationCustody, GuestTaskSerialCustody, HostGuestCallPolicy, HostGuestConfig,
    HostGuestPreparationConfig,
};

fn config() -> HostGuestPreparationConfig {
    let maximum = HostBudgetLimits::new(
        reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(10),
            output_tokens: Some(10),
            wall_clock_seconds: Some(3),
        },
        65536,
        65536,
    )
    .unwrap();
    HostGuestPreparationConfig::new(
        HostGuestConfig::new(
            "target/context-sdk-r1558/runtime.json",
            "target/context-sdk-r1558/assets",
            2,
            1000,
        )
        .unwrap(),
        HostGuestCallPolicy::new("target/context-sdk-r1558/provider.json", 1, maximum, 1000)
            .unwrap(),
        "target/context-sdk-r1558/ca.pem",
    )
    .unwrap()
}
async fn db(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}
fn handshake(node: &Node) -> reasonbraid_node::HandshakeRequest {
    reasonbraid_node::HandshakeRequest {
        channel_version: 9,
        node_id: node.node_id().into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    }
}
async fn active_context(
    node: &Node,
    thread: &str,
) -> (Arc<LocalBudget>, reasonbraid_node::ActiveGuestContextTask) {
    let (local, mut captured) = prepared(node, thread, WorkKind::Contribute, 20).await;
    captured.capture_context().await.unwrap();
    let mut attachment = captured.attach().unwrap();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    (local, attachment.into_active().unwrap())
}

#[tokio::test]
async fn original_context_sdk_keeps_actual_owner_through_data_refusal_stop_and_fenced_join() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"context-sdk-owner"}),
    )
    .await;
    let (_fixture, node) = enrolled_node(&http, &server, &owner, true).await;
    let thread = assigned(&http, &server, &owner, &node).await;
    let (local, original) = active_context(&node, &thread).await;
    let scope = original.scope().clone();
    let frozen = original.run().encoded_payload().to_vec();
    let request = original.run().request();
    assert!(reasonbraid_node::GuestTaskRun::try_from(&request).is_err());
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let before = original.turn().elapsed();
    let (adapter, execution) = prepare_guest_context_task_sdk(original, config()).unwrap();
    for case in ["operation", "input", "deadline", "budget", "foreign"] {
        let mut wrong = request.clone();
        match case {
            "input" => wrong.payload["work"]["objective"] = json!("replace original goal"),
            "deadline" => {
                wrong.deadline = Some((scope.deadline + chrono::Duration::seconds(1)).into())
            }
            "budget" => wrong.budget_hint = Some(json!({})),
            "foreign" => {
                wrong.payload["context"]["thread_id"] = json!(reasonbraid_core::ThreadId::new())
            }
            _ => (),
        }
        assert!(matches!(
            adapter
                .invoke(
                    &wrong,
                    if case == "operation" {
                        "other-operation"
                    } else {
                        operation
                    }
                )
                .await,
            InvokeOutcome::FailedBeforeDispatch { .. }
        ));
    }
    assert!(!execution.body_finished());
    execution.request_stop();
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.known_sources(), 0);
    assert!(result.answer().is_none());
    assert_eq!(result.run().encoded_payload(), frozen);
    assert!(result.errors().is_empty());
    let (custody, _, _) = result.into_parts();
    let GuestTaskSerialCustody::Attachment(attachment) = custody else {
        panic!("unused SDK returns its actual attachment")
    };
    assert_eq!(attachment.phase(), GuestTaskPhase::Active);
    assert_eq!(attachment.scope().scope_id, scope.scope_id);
    assert!(attachment.start_elapsed().unwrap() >= before);
    let returned = (*attachment).into_active().unwrap();
    returned.check_original().await.unwrap();
    assert_eq!(returned.run().encoded_payload(), frozen);
    node.channel().handshake(&handshake(&node)).await.unwrap();
    assert!(
        returned.check_original().await.is_err(),
        "SDK return retained original context fence"
    );
    assert_eq!(returned.turn().parent().dimensions, local.consumed().await);
    drop(adapter);

    // Genuine startup SQL holds the actual supervisor before any child. Only
    // observation is abandoned; the separately owned execution is still joined.
    let (_fenced_fixture, fenced_node) = enrolled_node(&http, &server, &owner, true).await;
    let thread = assigned(&http, &server, &owner, &fenced_node).await;
    let (fenced_local, original) = active_context(&fenced_node, &thread).await;
    let scope = original.scope().clone();
    let frozen = original.run().encoded_payload().to_vec();
    let request = original.run().request();
    let operation = scope.binding["operation_id"].as_str().unwrap().to_owned();
    let (adapter, execution) = prepare_guest_context_task_sdk(original, config()).unwrap();
    let journal = db(&fenced_node).await;
    let writer = journal.begin_with("BEGIN IMMEDIATE").await.unwrap();
    {
        let invoke = adapter.invoke(&request, &operation);
        tokio::pin!(invoke);
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut invoke)
                .await
                .is_err(),
            "valid data must enter supervision, not metadata refusal"
        );
        assert!(
            !execution.body_finished(),
            "actual SQL keeps original supervision pending"
        );
        assert!(
            matches!(
                adapter.invoke(&request, &operation).await,
                InvokeOutcome::FailedBeforeDispatch { .. }
            ),
            "invoke was claimed once"
        );
        fenced_node
            .channel()
            .handshake(&handshake(&fenced_node))
            .await
            .unwrap();
    }
    writer.rollback().await.unwrap();
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.run().encoded_payload(), frozen);
    assert_eq!(result.known_sources(), 0);
    assert!(result.answer().is_none());
    let result = match result.prepare_finish() {
        Err(GuestTaskFinishError::Unverified(result)) => *result,
        _ => panic!("fenced original source cannot authorize finishing"),
    };
    let (custody, _, _) = result.into_parts();
    let GuestTaskSerialCustody::Preparation(preparation) = custody else {
        panic!("actual preparation custody required")
    };
    let (custody, first) = (*preparation).into_parts();
    assert!(first.is_none());
    let GuestTaskPreparationCustody::Process(error) = custody else {
        panic!("startup SQL refusal must retain process owner")
    };
    let (error, worker) = error.into_parts();
    assert!(matches!(
        error.get_ref().and_then(|e| e.downcast_ref::<Error>()),
        Some(Error::Context(ThreadContextError::SessionChanged))
    ));
    let stopped = worker.finish().unwrap();
    assert!(!stopped.was_started());
    assert!(stopped.exit_status().is_none());
    assert!(stopped.readiness().is_none());
    assert_eq!(stopped.scope().scope_id, scope.scope_id);
    assert_eq!(stopped.task_run().unwrap().encoded_payload(), frozen);
    let returned = stopped.into_turn();
    assert_eq!(returned.parent().dimensions, fenced_local.consumed().await);
    assert_eq!(
        fenced_node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(fenced_node
        .journal()
        .pending_events()
        .await
        .unwrap()
        .is_empty());
    assert!(fenced_node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    journal.close().await;
    drop(adapter);

    // Existing v1 binding rejects changed data and returns the unused root.
    let (_legacy_fixture, legacy_node) = enrolled_node(&http, &server, &owner, true).await;
    let thread = assigned(&http, &server, &owner, &legacy_node).await;
    let (legacy_local, captured) = prepared(&legacy_node, &thread, WorkKind::Contribute, 20).await;
    let (root, _) = captured.into_parts();
    let scope = root.scope().clone();
    let work = legacy_node
        .journal()
        .work_items()
        .await
        .unwrap()
        .into_iter()
        .find(|i| i.thread_id == thread)
        .unwrap();
    let work = serde_json::from_str(&work.payload).unwrap();
    let request = reasonbraid_node::GuestTaskRun::from_work(&work, scope.deadline.into())
        .unwrap()
        .request();
    let (adapter, execution) = reasonbraid_node::prepare_guest_task_sdk(
        root,
        &request,
        scope.binding["operation_id"].as_str().unwrap(),
        config(),
    )
    .unwrap();
    let mut wrong = request.clone();
    wrong.payload["version"] = json!(2);
    assert!(matches!(
        adapter
            .invoke(&wrong, scope.binding["operation_id"].as_str().unwrap())
            .await,
        InvokeOutcome::FailedBeforeDispatch { .. }
    ));
    execution.request_stop();
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    let (custody, errors, answer) = result.into_parts();
    assert!(errors.is_empty());
    assert!(answer.is_none());
    let GuestTaskSerialCustody::Attachment(attachment) = custody else {
        panic!("legacy unused attachment required")
    };
    assert_eq!(attachment.phase(), GuestTaskPhase::Prepared);
    assert_eq!(
        attachment.prepared_turn().unwrap().parent().dimensions,
        legacy_local.consumed().await
    );
    assert!(legacy_node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    drop(adapter);
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
