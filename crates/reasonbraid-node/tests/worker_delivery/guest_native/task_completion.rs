//! Actual joined original task completion; synthetic local provider, no truth claim.
use super::*;
use reasonbraid_node::{
    GuestTaskFinishError, GuestTaskSerialCustody, GuestTaskSerialExecution,
    HostGuestPreparationConfig, HostTurnOutcome,
};
use sha2::{Digest, Sha256};

#[tokio::test]
#[ignore = "actual original task/source/VM/TLS joins into frozen host finisher; qualified task artifacts/native runtime required"]
async fn bound_native_joined_task_completion_preserves_original_goal_and_refuses_unknown() {
    for case in ["normal", "observer-drop", "queued-stop"] {
        completion_case(case).await;
    }
}

async fn completion_case(case: &str) {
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
        "Original verified task Ω\n$(literal)".into(),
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
    let mut execution = GuestTaskSerialExecution::spawn(attachment, config).unwrap();
    let control = execution.control().unwrap();
    let mut observations = execution.take_observations().unwrap();
    if case == "queued-stop" {
        drop(observations);
        control.request_stop();
    } else if case == "observer-drop" {
        drop(observations);
        control.start().unwrap();
    } else {
        control.start().unwrap();
        while tokio::time::timeout(Duration::from_secs(25), observations.recv())
            .await
            .unwrap()
            .is_some()
        {}
    }
    assert!(execution.joined_result().is_none());
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    let finished = tls.finish();
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(result.run(), &run);
    if case == "normal" {
        let GuestTaskSerialCustody::Stopped(stopped) = result.custody() else {
            panic!("actual stopped original task required")
        };
        let offer = stopped.broker_call().unwrap();
        let request = std::fs::read(root.join(offer.work()).join("request.json")).unwrap();
        let digest = format!("{:x}", Sha256::digest(&request));
        assert_eq!(digest, offer.request_sha256());
        assert!(run.matches_source_request(&request));
        assert!(outer::host_goal(&finished["state"], &digest));
        let answer = result.answer().unwrap().bytes().to_vec();
        assert_eq!(answer, b"reasonbraid synthetic startup response");
        assert!(result.errors().is_empty());
        assert_eq!(result.known_sources(), 1);
        let mut finishing = result.prepare_finish().unwrap();
        // Verifying execution only freezes the original owner. Durable terminal
        // association and local settlement remain separate explicit operations.
        assert!(!finishing.locally_settled());
        assert!(finishing.receipt().is_none());
        assert_eq!(local.consumed().await, parent);
        let first = finishing.finish().await.unwrap().clone();
        assert!(finishing.locally_settled());
        assert_eq!(first.scope_id(), scope.scope_id);
        assert_eq!(first.attempt_id(), scope.attempt_id);
        assert_eq!(
            first.outcome(),
            &HostTurnOutcome::Completed {
                content: String::from_utf8(answer).unwrap()
            }
        );
        assert_eq!(first.measured().calls, Some(1));
        assert_eq!(
            first.event().payload["content"],
            "reasonbraid synthetic startup response"
        );
        assert_eq!(
            first.event().payload["command_id"],
            scope.binding["command_id"]
        );
        assert_eq!(local.consumed().await, first.charge());
        let replay = finishing.finish().await.unwrap();
        assert_eq!(replay.event().event_id, first.event().event_id);
        assert_eq!(replay.recorded_at(), first.recorded_at());
        assert_eq!(local.consumed().await, first.charge());
        let operation = scope.binding["operation_id"].as_str().unwrap();
        node.deliver_journaled_event(operation, &first.event().event_id, &first.event().payload)
            .await
            .unwrap();
        assert_eq!(stub.events().len(), 1);
        assert_eq!(
            stub.events()[0].channel_version,
            reasonbraid_node::CHANNEL_VERSION
        );
        assert_eq!(stub.events()[0].payload, first.event().payload);
    } else {
        let expected_errors = result.errors().len();
        let GuestTaskFinishError::Unverified(retained) = result.prepare_finish().unwrap_err()
        else {
            panic!("original unverified result required")
        };
        assert_eq!(retained.run(), &run);
        assert_eq!(retained.errors().len(), expected_errors);
        assert!(retained.answer().is_none());
        assert_eq!(retained.known_sources(), 0);
        match retained.custody() {
            GuestTaskSerialCustody::Uncertain(uncertain) if case == "observer-drop" => {
                assert!(uncertain.recorded());
                assert_eq!(expected_errors, 1);
            }
            GuestTaskSerialCustody::Attachment(attachment) if case == "queued-stop" => {
                assert_eq!(attachment.scope().scope_id, scope.scope_id);
                assert_eq!(
                    attachment.phase(),
                    reasonbraid_node::GuestTaskPhase::Prepared
                );
                assert_eq!(expected_errors, 0);
            }
            custody => panic!("unexpected retained original custody: {custody:?}"),
        }
        assert_eq!(finished["state"]["requests"].as_array().unwrap().len(), 0);
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert_eq!(local.consumed().await, parent);
        assert!(stub.events().is_empty());
    }
    println!("task_host_completion_case={case} actual_owning_source_guest_tls_joins=true original_task=true automatic_terminal={}",case=="normal");
    drop(listener);
}
