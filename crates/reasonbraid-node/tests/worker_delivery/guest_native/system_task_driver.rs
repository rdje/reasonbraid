//! Actual system Task owning thread/root/source failure and frozen recovery.
use super::*;
use reasonbraid_node::{
    GuestSystemTaskFinishError, GuestSystemTaskSerialCustody, GuestSystemTaskSerialError,
    GuestSystemTaskSerialExecution, GuestSystemTaskSerialObservation, GuestTaskPhase,
    HostGuestSystemCallPolicy,
};

#[tokio::test]
#[ignore = "actual system Task owning root/source/guest/thread cleanup and frozen Unused recovery; synthetic key removed, no provider grant"]
async fn bound_native_system_task_driver_retains_original_root_errors_and_metadata_recovery() {
    for case in [
        "queued-stop",
        "observer-drop",
        "missing-key",
        "metadata-pending",
    ] {
        let stub = StubControlPlane::start().await;
        let task_input::TaskAttachmentFixture {
            fixture,
            node,
            local,
            attachment,
            parent,
            maximum,
            ..
        } = task_input::original_task_attachment(
            &stub,
            case,
            "Return the original synthetic system Task response.".into(),
        )
        .await;
        let scope = attachment.scope().clone();
        let run = attachment.run().clone();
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
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        if case == "metadata-pending" {
            sqlx::query("CREATE TRIGGER refuse_system_driver_fact BEFORE INSERT ON host_call_facts WHEN NEW.kind='unused' BEGIN SELECT RAISE(FAIL,'labeled original system unused metadata failure'); END")
                .execute(&db).await.unwrap();
        }
        let mut execution =
            GuestSystemTaskSerialExecution::spawn(attachment, guest, policy).unwrap();
        let control = execution.control().unwrap();
        let mut observations = execution.take_observations().unwrap();
        assert!(!execution.cleanup_pending());
        assert!(execution.joined_result().is_none());
        let mut events = Vec::new();
        let mut pending_seen = false;
        if case == "queued-stop" {
            drop(observations);
            control.request_stop();
            assert_eq!(
                control.start().unwrap_err().kind(),
                std::io::ErrorKind::Interrupted
            );
        } else if case == "observer-drop" {
            drop(observations);
            control.start().unwrap();
        } else {
            control.start().unwrap();
            assert_eq!(
                control.start().unwrap_err().kind(),
                std::io::ErrorKind::AlreadyExists
            );
            while let Some(event) =
                tokio::time::timeout(Duration::from_secs(25), observations.recv())
                    .await
                    .unwrap()
            {
                if event == GuestSystemTaskSerialObservation::CleanupPending {
                    assert_eq!(case, "metadata-pending");
                    assert!(!pending_seen);
                    pending_seen = true;
                    assert!(execution.cleanup_pending());
                    assert!(control.cleanup_pending());
                    assert!(!execution.body_finished());
                    assert!(execution.joined_result().is_none());
                    assert_eq!(local.consumed().await, parent);
                    assert_eq!(
                        node.journal()
                            .attempt_summary(&scope.attempt_id)
                            .await
                            .unwrap()
                            .status,
                        "outcome_unknown"
                    );
                    let facts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts")
                        .fetch_one(&db)
                        .await
                        .unwrap();
                    assert_eq!(facts, 0);
                    sqlx::query("DROP TRIGGER refuse_system_driver_fact")
                        .execute(&db)
                        .await
                        .unwrap();
                    control.retry_metadata().unwrap();
                }
                events.push(event);
            }
        }
        assert_eq!(pending_seen, case == "metadata-pending");
        let result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result.run(), &run);
        assert!(result.answer().is_none());
        assert_eq!(result.known_sources(), 0);
        let first_errors = result.errors().as_ptr();
        let GuestSystemTaskFinishError::Unverified(result) = result.prepare_finish().unwrap_err()
        else {
            panic!("failed original system Task cannot prepare successful root finish")
        };
        assert_eq!(result.errors().as_ptr(), first_errors);
        assert_eq!(result.run(), &run);
        let (custody, errors, answer) = result.into_parts();
        assert!(answer.is_none());
        match custody {
            GuestSystemTaskSerialCustody::Attachment(attachment) => {
                assert_eq!(case, "queued-stop");
                assert_eq!(attachment.phase(), GuestTaskPhase::Prepared);
                assert_eq!(attachment.run(), &run);
                assert_eq!(attachment.scope().scope_id, scope.scope_id);
                assert_eq!(attachment.scope().attempt_id, scope.attempt_id);
                assert_eq!(attachment.scope().binding, scope.binding);
                assert_eq!(attachment.scope().limits, scope.limits);
                assert_eq!(attachment.scope().deadline, scope.deadline);
                assert!(errors.is_empty());
            }
            GuestSystemTaskSerialCustody::Uncertain(uncertain) => {
                assert_ne!(case, "queued-stop");
                assert!(uncertain.recorded());
                assert!(errors
                    .iter()
                    .any(|error| matches!(error, GuestSystemTaskSerialError::Io(_))));
            }
            other => panic!("original system Task custody {case}: {other:?}, errors={errors:?}"),
        }
        if case == "metadata-pending" {
            assert!(errors.iter().any(|error| matches!(error, GuestSystemTaskSerialError::Budget(error) if error.to_string().contains("labeled original system unused metadata failure"))));
        }
        if matches!(case, "missing-key" | "metadata-pending") {
            assert!(matches!(
                events.first(),
                Some(GuestSystemTaskSerialObservation::Ready)
            ));
            assert!(errors.iter().any(|error| matches!(
                error,
                GuestSystemTaskSerialError::Source(
                    reasonbraid_node::GuestSystemSerialSourceError::Source {
                        index: 0,
                        phase: reasonbraid_node::GuestSystemSourceCallPhase::ReadinessFailed
                    }
                )
            )));
        }
        assert!(!events.iter().any(|event| matches!(
            event,
            GuestSystemTaskSerialObservation::SourceReady { .. }
                | GuestSystemTaskSerialObservation::ExecutionObserved { .. }
        )));
        let dispatches: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='dispatch'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(dispatches, 0);
        let unused: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='unused'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(
            unused,
            i64::from(matches!(case, "missing-key" | "metadata-pending"))
        );
        let holds: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_holds")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(holds, unused);
        db.close().await;
        let persisted = node
            .journal()
            .host_budget_scope(&scope.scope_id)
            .await
            .unwrap();
        assert_eq!(persisted.scope_id, scope.scope_id);
        assert_eq!(persisted.attempt_id, scope.attempt_id);
        assert_eq!(persisted.binding, scope.binding);
        assert_eq!(persisted.limits, scope.limits);
        assert_eq!(persisted.deadline, scope.deadline);
        let history = node
            .journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap();
        let expected: &[&str] = if case == "queued-stop" {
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
        println!("original system Task driver {case}: actual root/source/guest/thread joins and first errors/frozen metadata retained; no provider grant/consumed/answer/final/root terminal");
    }
}
