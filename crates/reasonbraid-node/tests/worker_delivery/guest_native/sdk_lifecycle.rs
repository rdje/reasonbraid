//! Selected SDK lifecycle failures retain and consume actual original owners.
use super::*;
use reasonbraid_adapter::{Adapter, AttemptEvent, InvokeOutcome};
use reasonbraid_node::{
    prepare_guest_fixture_sdk, GuestFixturePhase, GuestFixtureSdkPrepareError,
    GuestFixtureSerialCustody, GuestFixtureSerialError,
};

#[tokio::test]
#[ignore = "actual SDK binding/refusal/cut, no guest/source child; qualified fixture data"]
async fn bound_native_sdk_before_start_refusals_keep_original_owner() {
    for case in ["unused", "queued-stop", "revoked", "expired"] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, mut prepared, mut config, request, mut tls, _canary) =
            sdk::fixture_run(
                &stub,
                case,
                2,
                std::time::Duration::from_secs(if case == "expired" { 1 } else { 20 }),
            )
            .await;
        let scope = prepared.scope().clone();
        let parent = prepared.parent().clone();
        let operation = scope.binding["operation_id"].as_str().unwrap();
        for bad in ["profile", "deadline", "operation"] {
            let mut changed = request.clone();
            if bad == "profile" {
                changed.payload["profile"] = json!("unsupported");
            }
            if bad == "deadline" {
                changed.deadline = Some(scope.deadline.checked_add_millis(1).unwrap());
            }
            let error = prepare_guest_fixture_sdk(
                prepared,
                &changed,
                if bad == "operation" {
                    "foreign-operation"
                } else {
                    operation
                },
                config,
            )
            .unwrap_err();
            let GuestFixtureSdkPrepareError::Attachment {
                error,
                config: returned,
            } = *error
            else {
                panic!("binding refusal before execution required");
            };
            let (_, original) = error.into_parts();
            assert_eq!(original.scope().binding, scope.binding);
            prepared = original;
            config = returned;
        }
        let (adapter, execution) =
            prepare_guest_fixture_sdk(prepared, &request, operation, config).unwrap();
        assert!(matches!(
            adapter.invoke(&request, "foreign-operation").await,
            InvokeOutcome::FailedBeforeDispatch { .. }
        ));
        let result = if case == "unused" {
            drop(adapter);
            let mut join = tokio::task::spawn_blocking(move || execution.into_result());
            (&mut join).await.unwrap().unwrap()
        } else if case == "queued-stop" {
            execution.request_stop();
            let outcome = adapter.invoke(&request, operation).await;
            let mut join = tokio::task::spawn_blocking(move || execution.into_result());
            let result = (&mut join).await.unwrap().unwrap();
            assert!(matches!(
                outcome,
                InvokeOutcome::FailedBeforeDispatch { .. }
            ));
            result
        } else {
            if case == "revoked" {
                node.journal()
                    .set_revocation_epoch_for(TENANT, 8)
                    .await
                    .unwrap();
            }
            if case == "expired" {
                let remaining = scope
                    .deadline
                    .checked_duration_since(UtcTimestamp::now())
                    .unwrap_or_default();
                tokio::time::sleep(remaining + Duration::from_millis(10)).await;
            }
            let mut join = tokio::task::spawn_blocking(move || execution.into_result());
            let observed =
                tokio::time::timeout(Duration::from_secs(1), adapter.invoke(&request, operation))
                    .await;
            drop(adapter);
            let result = (&mut join).await.unwrap().unwrap();
            assert!(
                observed.is_err(),
                "no fabricated pre-ack result from original refusal"
            );
            result
        };
        let (custody, errors) = result.into_parts();
        let GuestFixtureSerialCustody::Attachment(attachment) = custody else {
            panic!("same original attachment required");
        };
        assert_eq!(attachment.scope().binding, scope.binding);
        assert_eq!(attachment.prepared_turn().unwrap().parent(), &parent);
        if case == "expired" && !errors.is_empty() {
            // The original zero remaining cut can win before start is polled
            // or before its borrowed transaction completes. Retain that actual
            // phase/cause; do not fabricate a consumed admission refusal.
            assert!(matches!(
                attachment.phase(),
                GuestFixturePhase::Prepared | GuestFixturePhase::Starting
            ));
            assert!(
                matches!(errors.as_slice(), [GuestFixtureSerialError::Io(error)] if error.kind() == std::io::ErrorKind::Interrupted)
            );
            assert!(attachment.start_error().is_none());
        } else {
            assert!(errors.is_empty(), "{errors:?}");
            assert_eq!(
                attachment.phase(),
                if matches!(case, "revoked" | "expired") {
                    GuestFixturePhase::StartFailed
                } else {
                    GuestFixturePhase::Prepared
                }
            );
            assert_eq!(
                attachment.start_error().is_some(),
                matches!(case, "revoked" | "expired")
            );
        }
        assert_eq!(
            std::fs::read_dir(fixture.join("runtime-attempts"))
                .unwrap()
                .count(),
            0
        );
        assert!(node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(0)
        );
        assert_eq!(local.consumed().await, parent.dimensions);
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        let finished = tls.finish();
        assert_eq!(finished["state"]["threads_consumed"], true);
        assert_eq!(finished["state"]["requests"].as_array().unwrap().len(), 0);
        assert!(stub.events().is_empty());
        println!("SDK before-start {case}: exact returned preparation through binding/profile/deadline/operation refusal, guest/source runtime/hold/Dispatch/contact0, consumed native join/full root/no terminal");
    }
}

#[tokio::test]
#[ignore = "actual SDK canceled invoke/stream and frozen metadata recovery; serial-completion artifacts"]
async fn bound_native_sdk_abandonment_and_preack_metadata_recovery() {
    for case in ["invoke-drop", "stream-drop", "metadata"] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, prepared, config, request, mut tls, _canary) =
            sdk::fixture_run(&stub, case, 2, std::time::Duration::from_secs(20)).await;
        let scope = prepared.scope().clone();
        let parent = prepared.parent().clone();
        let operation = scope.binding["operation_id"].as_str().unwrap();
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        if case == "metadata" {
            sqlx::query("CREATE TRIGGER refuse_sdk_fact BEFORE INSERT ON host_call_facts WHEN NEW.kind='completed' BEGIN SELECT RAISE(FAIL,'labeled SDK preack metadata failure'); END").execute(&pool).await.unwrap();
        }
        let (adapter, execution) =
            prepare_guest_fixture_sdk(prepared, &request, operation, config).unwrap();
        let result = if case == "invoke-drop" {
            let observed = tokio::time::timeout(
                Duration::from_millis(10),
                adapter.invoke(&request, operation),
            )
            .await;
            let mut join = tokio::task::spawn_blocking(move || execution.into_result());
            let result = (&mut join).await.unwrap().unwrap();
            assert!(observed.is_err());
            result
        } else if case == "stream-drop" {
            let outcome =
                tokio::time::timeout(Duration::from_secs(15), adapter.invoke(&request, operation))
                    .await
                    .unwrap();
            let InvokeOutcome::Accepted(ack, stream) = outcome else {
                panic!("actual source ack required");
            };
            assert!(ack.provider_request_id.is_none());
            drop(stream);
            let mut join = tokio::task::spawn_blocking(move || execution.into_result());
            (&mut join).await.unwrap().unwrap()
        } else {
            let mut invoke = Box::pin(adapter.invoke(&request, operation));
            let wait_pending = async {
                while !execution.cleanup_pending() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            };
            let early = tokio::select! {
                outcome = &mut invoke => Some(outcome),
                pending = tokio::time::timeout(Duration::from_secs(15), wait_pending) => { pending.unwrap(); None },
            };
            let retained = execution.cleanup_pending()
                && !execution.body_finished()
                && execution.joined_result().is_none();
            let before = node.journal().attempt_summary(&scope.attempt_id).await;
            // Repair/signal before assertions while actual source loans are held.
            let repaired = sqlx::query("DROP TRIGGER refuse_sdk_fact")
                .execute(&pool)
                .await;
            let signaled = execution.retry_metadata();
            if early.is_some() {
                execution.request_stop();
            }
            let mut join = tokio::task::spawn_blocking(move || execution.into_result());
            let result = (&mut join).await.unwrap().unwrap();
            let still_pending = early.is_none()
                && tokio::time::timeout(Duration::from_millis(20), &mut invoke)
                    .await
                    .is_err();
            drop(invoke);
            assert!(
                early.is_none() && still_pending,
                "no false safe refusal/ack from possible contact"
            );
            assert!(retained);
            assert_eq!(before.unwrap().status, "outcome_unknown");
            repaired.unwrap();
            signaled.unwrap();
            result
        };
        assert_eq!(local.consumed().await, parent.dimensions);
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        if case == "metadata" {
            assert_eq!(result.known_sources(), 0);
            assert!(result.errors().iter().any(|error| matches!(error, GuestFixtureSerialError::Budget(error) if error.to_string().contains("labeled SDK preack metadata failure"))));
            assert!(
                matches!(result.custody(), GuestFixtureSerialCustody::Uncertain(owner) if owner.recorded())
            );
        }
        let finished = tls.finish();
        assert_eq!(finished["state"]["threads_consumed"], true);
        assert_eq!(finished["state"]["handler_errors"], 0);
        let requests = finished["state"]["requests"].as_array().unwrap();
        assert_eq!(requests.len(), usize::from(case != "invoke-drop"));
        if let Some(request) = requests.first() {
            assert_eq!(request["tls"], "TLSv1.3");
            assert_eq!(request["credential_in_body"], false);
            for key in [
                "path_matches",
                "host_matches",
                "authorization_matches",
                "content_type_matches",
            ] {
                assert_eq!(request[key], true);
            }
        }
        assert!(stub.events().is_empty());
        pool.close().await;
        println!("SDK {case}: observation loss/pending proof keeps original owner/root, actual join/TLS consumed, first metadata error retained, no redispatch/false safe refusal");
    }
}

#[tokio::test]
#[ignore = "actual SDK typed serial refusal; qualified default composite artifacts"]
async fn bound_native_sdk_typed_serial_refusal_stays_unknown() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, config, request, mut tls, _canary) = sdk::fixture_run(
        &stub,
        "sdk-typed-refusal",
        4,
        std::time::Duration::from_secs(20),
    )
    .await;
    let scope = prepared.scope().clone();
    let parent = prepared.parent().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let (adapter, execution) =
        prepare_guest_fixture_sdk(prepared, &request, operation, config).unwrap();
    let InvokeOutcome::Accepted(ack, mut stream) = adapter.invoke(&request, operation).await else {
        panic!("actual first source required");
    };
    assert!(ack.provider_request_id.is_none());
    let mut join = tokio::task::spawn_blocking(move || execution.into_result());
    let mut terminal = false;
    while let Some(event) = tokio::time::timeout(Duration::from_secs(15), stream.next())
        .await
        .unwrap()
    {
        terminal |= matches!(
            event,
            AttemptEvent::Completed { .. } | AttemptEvent::FailedKnown { .. }
        );
    }
    let result = (&mut join).await.unwrap().unwrap();
    assert!(!terminal);
    assert_eq!(result.known_sources(), 2);
    assert!(!result.errors().is_empty());
    assert!(
        matches!(result.custody(), GuestFixtureSerialCustody::Uncertain(owner) if owner.recorded())
    );
    let finished = tls.finish();
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["handler_errors"], 0);
    assert_eq!(finished["state"]["requests"].as_array().unwrap().len(), 2);
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(2)
    );
    assert_eq!(local.consumed().await, parent.dimensions);
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "outcome_unknown"
    );
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    println!("SDK typed refusal: two known original sources/POSTs, accepted EOF without terminal, original unknown/full root, actual joined custody/TLS cleanup/no extra source");
}
