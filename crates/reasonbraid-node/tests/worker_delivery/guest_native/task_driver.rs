//! Full original task owning driver/join and bounded answer, no SDK/host proof.
use super::*;
use reasonbraid_node::{
    GuestTaskPhase, GuestTaskSerialCustody, GuestTaskSerialExecution, GuestTaskSerialObservation,
    HostGuestPreparationConfig,
};

#[tokio::test]
#[ignore = "actual original task owning root/VM/source/answer thread; explicit qualified task artifacts/native runtime required"]
async fn bound_native_task_driver_retains_original_root_answer_and_join() {
    for case in ["normal", "queued-stop", "observer-drop"] {
        driver_case(case).await;
    }
}

#[tokio::test]
#[ignore = "actual original task frozen source metadata and owning stack recovery; qualified task artifacts/native runtime required"]
async fn bound_native_task_driver_recovers_only_original_frozen_source_metadata() {
    driver_case("metadata-pending").await;
}

async fn driver_case(case: &str) {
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
        "Original owning task Ω\n$(literal)".into(),
    )
    .await;
    let scope = attachment.scope().clone();
    let run = attachment.run().clone();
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
    let config = HostGuestPreparationConfig::new(
        native_config(&fixture, listener.local_addr().unwrap().port(), 18000),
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
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    if case == "metadata-pending" {
        sqlx::query("CREATE TRIGGER refuse_task_driver_fact BEFORE INSERT ON host_call_facts WHEN NEW.kind='completed' BEGIN SELECT RAISE(FAIL,'labeled original task metadata failure'); END")
                .execute(&pool).await.unwrap();
    }
    let mut pending_snapshot = None;
    let mut execution = GuestTaskSerialExecution::spawn(attachment, config).unwrap();
    let control = execution.control().unwrap();
    let mut observations = execution.take_observations().unwrap();
    let mut events = Vec::new();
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
        while let Some(event) = tokio::time::timeout(Duration::from_secs(25), observations.recv())
            .await
            .unwrap()
        {
            if event == GuestTaskSerialObservation::CleanupPending {
                let retained = execution.cleanup_pending();
                let body_hint = execution.body_finished();
                let joined = execution.joined_result().is_some();
                let held = local.consumed().await;
                let status = node.journal().attempt_summary(&scope.attempt_id).await;
                let removed = sqlx::query("DROP TRIGGER refuse_task_driver_fact")
                    .execute(&pool)
                    .await;
                let signaled = control.retry_metadata();
                pending_snapshot =
                    Some((retained, body_hint, joined, held, status, removed, signaled));
            }
            events.push(event);
        }
    }
    assert!(execution.joined_result().is_none());
    let joining = tokio::task::spawn_blocking(move || execution.into_result());
    let result = joining.await.unwrap().unwrap();
    let finished_tls = tls.finish();
    assert_eq!(finished_tls["state"]["threads_consumed"], true);
    assert_eq!(result.run(), &run);
    let known = result.known_sources();
    let error_count = result.errors().len();
    let answer = result.answer().map(|value| value.bytes().to_vec());
    let (custody, errors, owned_answer) = result.into_parts();
    assert_eq!(
        answer.as_deref(),
        owned_answer.as_ref().map(|value| value.bytes())
    );
    match custody {
        GuestTaskSerialCustody::Stopped(stopped) if case == "normal" => {
            assert_eq!(stopped.scope().scope_id, scope.scope_id);
            assert_eq!(stopped.task_run(), Some(&run));
            assert_eq!(
                stopped.task_answer().map(|value| value.bytes()),
                answer.as_deref()
            );
            assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
            assert!(stopped.execution_grant_published());
            assert!(stopped.execution_observation().is_some());
            assert_eq!(
                answer.as_deref(),
                Some(b"reasonbraid synthetic startup response".as_slice())
            );
            assert!(errors.is_empty());
            assert_eq!(known, 1);
        }
        GuestTaskSerialCustody::Attachment(attachment) if case == "queued-stop" => {
            assert_eq!(attachment.phase(), GuestTaskPhase::Prepared);
            assert_eq!(attachment.run(), &run);
            assert_eq!(attachment.scope().scope_id, scope.scope_id);
            assert!(errors.is_empty());
            assert_eq!(known, 0);
            assert!(answer.is_none());
        }
        GuestTaskSerialCustody::Uncertain(uncertain)
            if matches!(case, "observer-drop" | "metadata-pending") =>
        {
            assert!(uncertain.recorded());
            assert!(!errors.is_empty());
            assert_eq!(known, 0);
            assert!(answer.is_none());
        }
        custody => {
            panic!("unexpected original task result {case}: {custody:?}; errors={errors:?}")
        }
    }
    if case == "normal" {
        assert_eq!(
            events,
            vec![
                GuestTaskSerialObservation::Ready,
                GuestTaskSerialObservation::SourceReady { count: 1 },
                GuestTaskSerialObservation::ExecutionObserved {
                    sequence: 1,
                    child_exit: 0
                }
            ]
        );
    }
    if case == "metadata-pending" {
        let (retained, body_hint, joined, held, status, removed, signaled) =
            pending_snapshot.unwrap();
        assert!(retained && !body_hint && !joined);
        assert_eq!(held, parent);
        assert_eq!(status.unwrap().status, "outcome_unknown");
        removed.unwrap();
        signaled.unwrap();
        assert!(errors.iter().any(|error| matches!(error,reasonbraid_node::GuestTaskSerialError::Budget(error) if error.to_string().contains("labeled original task metadata failure"))));
    }
    let requests = finished_tls["state"]["requests"].as_array().unwrap();
    assert_eq!(
        requests.len(),
        usize::from(matches!(case, "normal" | "metadata-pending"))
    );
    pool.close().await;
    let history = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    let expected_history: &[&str] = match case {
        "normal" => &["dispatched"],
        "observer-drop" | "metadata-pending" => &["dispatched", "outcome_unknown"],
        _ => &[],
    };
    assert_eq!(
        history
            .iter()
            .map(|row| row.to_status.as_str())
            .collect::<Vec<_>>(),
        expected_history.to_vec()
    );
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert_eq!(local.consumed().await, parent);
    println!("original task owning driver {case}: known_sources={known}, errors={error_count}, answer_bytes={}, actual joined root/source/guest/TLS retained, no terminal/settlement or SDK proof",answer.as_ref().map_or(0,Vec::len));
}
