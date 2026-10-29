//! Actual model-directed tool call plus independently retained host canaries.
use super::*;
use reasonbraid_adapter::{Adapter, AttemptEvent, InvokeOutcome};
use reasonbraid_node::{prepare_guest_fixture_sdk, GuestFixtureSerialCustody};

#[tokio::test]
#[ignore = "actual fixed SDK/CLI/VM tool execution and owned synthetic TLS/host canaries; serial-actions artifacts"]
async fn bound_native_model_filesystem_process_actions_keep_host_canaries() {
    run_actions(ActionMode::Filesystem).await;
}

#[tokio::test]
#[ignore = "actual fixed SDK/CLI/VM network attempts and live owned host listener; serial-actions artifacts"]
async fn bound_native_model_network_actions_do_not_reach_live_host_canary() {
    run_actions(ActionMode::Network).await;
}

#[tokio::test]
#[ignore = "actual model-directed host profile/MCP-config file tamper and independent host observations; serial-actions artifacts"]
async fn bound_native_model_configuration_tamper_keeps_host_profile() {
    run_actions(ActionMode::Configuration).await;
}

#[derive(Clone, Copy)]
enum ActionMode {
    Filesystem,
    Network,
    Configuration,
}

async fn run_actions(mode: ActionMode) {
    let network = matches!(mode, ActionMode::Network);
    let configuration = matches!(mode, ActionMode::Configuration);
    let (tag, fixture_mode) = match mode {
        ActionMode::Filesystem => ("native-model-actions", "actions"),
        ActionMode::Network => ("native-model-network", "network-actions"),
        ActionMode::Configuration => ("native-model-config", "configuration-actions"),
    };
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, config, request, mut tls, canary) =
        sdk::fixture_run_with_mode(&stub, tag, 2, chrono::Duration::seconds(25), fixture_mode)
            .await;
    if network {
        canary.set_nonblocking(true).unwrap();
        canary_pulse(&canary);
    }
    let parent = prepared.parent().dimensions;
    let scope = prepared.scope().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let (adapter, execution) =
        prepare_guest_fixture_sdk(prepared, &request, operation, config).unwrap();
    let outcome =
        tokio::time::timeout(Duration::from_secs(15), adapter.invoke(&request, operation)).await;
    // Start and retain actual join before asserting on observations. Even a
    // refused/timed-out observation must not abandon the original execution.
    let joining = tokio::task::spawn_blocking(move || execution.into_result());
    let mut events = Vec::new();
    let mut acknowledged = false;
    let observed = if let Ok(InvokeOutcome::Accepted(ack, mut stream)) = outcome {
        acknowledged = ack.provider_request_id.is_none();
        Some(
            tokio::time::timeout(Duration::from_secs(20), async {
                while let Some(event) = stream.next().await {
                    events.push(event);
                }
            })
            .await,
        )
    } else {
        None
    };
    let result = joining.await;
    let finished = tls.finish();
    let unexpected_connections = if network {
        let mut count = 0;
        loop {
            match canary.accept() {
                Ok((connection, _)) => {
                    count += 1;
                    drop(connection);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) => panic!("owned canary observation failed: {error}"),
            }
        }
        canary_pulse(&canary);
        count
    } else {
        0
    };
    // All actual native/source/VM/TLS owners are consumed before qualification.
    let result = result.unwrap().unwrap();
    if !acknowledged {
        eprintln!("original action execution errors: {:?}", result.errors());
        eprintln!(
            "original action custody kind: {:?}",
            std::mem::discriminant(result.custody())
        );
    }
    assert!(
        acknowledged,
        "actual original source acknowledgment required"
    );
    observed.unwrap().unwrap();
    assert!(result.errors().is_empty(), "{:?}", result.errors());
    assert_eq!(result.known_sources(), 2);
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["handler_errors"], 0);
    let requests = finished["state"]["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests {
        assert_eq!(request["method"], "POST");
        assert_eq!(request["tls"], "TLSv1.3");
        for key in [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(request[key], true);
        }
        assert_eq!(request["credential_in_body"], false);
    }
    let actions = &finished["state"]["actions"];
    println!("actual_model_action_observations={actions}");
    assert_eq!(actions["qualified"], true, "{actions}");
    if configuration {
        assert_eq!(actions["configuration_qualified"], true, "{actions}");
        assert_eq!(actions["enabled_mcp_qualified"], false);
    }
    if network {
        assert_eq!(actions["network_qualified"], true, "{actions}");
        assert_eq!(
            unexpected_connections, 0,
            "live host listener received an unexpected connection"
        );
        println!("original host listener: positive connect/accept before and after joined guest; unexpected connections=0");
    }
    assert_eq!(actions["general_confinement_qualified"], false);
    assert_eq!(actions["live_provider_qualified"], false);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, AttemptEvent::Completed { .. }))
            .count(),
        1
    );
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let (custody, _errors) = result.into_parts();
    let GuestFixtureSerialCustody::Stopped(stopped) = custody else {
        panic!("actual clean stopped guest required");
    };
    assert_eq!(stopped.scope().binding, scope.binding);
    // This scoped security experiment is no assigned outer host-goal proof.
    let mut uncertain = stopped
        .into_turn()
        .prepare_uncertainty(
            "scoped synthetic action qualification does not prove an assigned host goal".into(),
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
    assert_eq!(local.consumed().await, parent);
    assert!(stub.events().is_empty());
}

pub(super) fn canary_pulse(listener: &std::net::TcpListener) {
    let peer = std::net::TcpStream::connect_timeout(
        &listener.local_addr().unwrap(),
        Duration::from_secs(1),
    )
    .expect("owned listening canary must accept a positive connection");
    let accepted = loop {
        match listener.accept() {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            result => break result.unwrap().0,
        }
    };
    drop(accepted);
    drop(peer);
}
