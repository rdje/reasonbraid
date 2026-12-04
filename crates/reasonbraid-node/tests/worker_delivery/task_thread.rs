//! Actual fixed task-start owner threads, no guest/source/provider execution.
use super::*;
use reasonbraid_node::{prepare_guest_task, GuestTaskPhase, GuestTaskRun, GuestTaskStartExecution};

async fn join(mut execution: GuestTaskStartExecution) -> reasonbraid_node::GuestTaskStartResult {
    let joined = tokio::task::spawn_blocking(move || {
        execution.join();
        let receipt_available = execution.joined_result().is_some();
        (receipt_available, execution.into_result())
    })
    .await
    .unwrap();
    assert!(joined.0);
    joined.1.unwrap()
}

async fn body(execution: &GuestTaskStartExecution) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !execution.body_finished() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn fixed_task_start_thread_returns_original_stop_success_and_revocation_custody() {
    for case in ["queued-stop", "positive", "revoked"] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, original, work, _) =
            task_binding::prepared(&stub, case, None).await;
        let scope = original.scope().clone();
        let request = GuestTaskRun::from_work(&work, scope.deadline)
            .unwrap()
            .request();
        let prepared = prepare_guest_task(
            original,
            &request,
            scope.binding["operation_id"].as_str().unwrap(),
        )
        .unwrap();
        let execution = GuestTaskStartExecution::spawn(prepared.attach()).unwrap();
        let control = execution.control().unwrap();
        let start = if case == "queued-stop" {
            control.request_stop();
            control.start()
        } else {
            if case == "revoked" {
                node.journal()
                    .set_revocation_epoch_for(TENANT, 8)
                    .await
                    .unwrap();
            }
            control.start()
        };
        body(&execution).await;
        let hinted_without_join = execution.joined_result().is_none();
        let result = join(execution).await;
        assert!(
            hinted_without_join,
            "body hint is not a consumed native join"
        );
        if case == "queued-stop" {
            assert_eq!(start.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        } else {
            start.unwrap();
        }
        assert!(result.error().is_none());
        let attachment = result.attachment();
        assert_eq!(attachment.scope().binding, scope.binding);
        assert!(attachment.run().matches_work_data(&work));
        assert_eq!(
            attachment.phase(),
            match case {
                "positive" => GuestTaskPhase::Active,
                "revoked" => GuestTaskPhase::StartFailed,
                _ => GuestTaskPhase::Prepared,
            }
        );
        assert_eq!(attachment.start_error().is_some(), case == "revoked");
        assert_eq!(
            node.journal()
                .attempt_history(&scope.attempt_id)
                .await
                .unwrap()
                .len(),
            usize::from(case == "positive")
        );
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
async fn canceled_task_thread_observation_does_not_detach_original_start_or_result() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, original, work, _) =
        task_binding::prepared(&stub, "task-thread-observer", None).await;
    let scope = original.scope().clone();
    let request = GuestTaskRun::from_work(&work, scope.deadline)
        .unwrap()
        .request();
    let prepared = prepare_guest_task(
        original,
        &request,
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let execution = GuestTaskStartExecution::spawn(prepared.attach()).unwrap();
    let control = execution.control().unwrap();
    let start = control.start();
    let observation = tokio::time::timeout(Duration::from_millis(30), body(&execution)).await;
    let unjoined = execution.joined_result().is_none();
    writer.rollback().await.unwrap();
    db.close().await;
    body(&execution).await;
    let result = join(execution).await;
    start.unwrap();
    assert!(observation.is_err());
    assert!(unjoined);
    assert!(result.error().is_none());
    assert_eq!(result.attachment().phase(), GuestTaskPhase::Active);
    assert_eq!(result.attachment().scope().binding, scope.binding);
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn task_start_thread_does_not_renew_a_cut_spent_while_queued() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, original, work, _) = task_binding::prepared_with_lifetime(
        &stub,
        "task-thread-cut",
        None,
        std::time::Duration::from_secs(2),
    )
    .await;
    let scope = original.scope().clone();
    let request = GuestTaskRun::from_work(&work, scope.deadline)
        .unwrap()
        .request();
    let prepared = prepare_guest_task(
        original,
        &request,
        scope.binding["operation_id"].as_str().unwrap(),
    )
    .unwrap();
    let execution = GuestTaskStartExecution::spawn(prepared.attach()).unwrap();
    let control = execution.control().unwrap();
    let remaining = scope
        .deadline
        .checked_duration_since(UtcTimestamp::now())
        .unwrap_or_default();
    tokio::time::sleep(remaining + Duration::from_millis(10)).await;
    let start = control.start();
    body(&execution).await;
    let result = join(execution).await;
    start.unwrap();
    assert_ne!(result.attachment().phase(), GuestTaskPhase::Active);
    assert!(result.error().is_some() || result.attachment().start_error().is_some());
    assert_eq!(
        result.attachment().prepared_turn().unwrap().scope().binding,
        scope.binding
    );
    assert!(node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());
}
