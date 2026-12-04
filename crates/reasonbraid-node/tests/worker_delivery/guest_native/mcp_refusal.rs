//! Unsupported MCP-shaped response cannot grant an enabled MCP/host capability.
use super::*;
use reasonbraid_adapter::{Adapter, AttemptEvent, InvokeOutcome};
use reasonbraid_node::{prepare_guest_actions_fixture_sdk, GuestFixtureSerialCustody};

#[tokio::test]
#[ignore = "actual fixed client/source rejection of unsupported MCP-shaped call and live host canary; serial-actions artifacts"]
async fn bound_native_unsupported_mcp_shaped_call_has_no_host_capability() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, config, request, mut tls, canary) =
        sdk::fixture_run_with_mode(
            &stub,
            "native-unsupported-mcp",
            2,
            std::time::Duration::from_secs(25),
            "unsupported-mcp",
        )
        .await;
    let parent = prepared.parent().dimensions;
    let scope = prepared.scope().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    canary.set_nonblocking(true).unwrap();
    actions::canary_pulse(&canary);
    let (adapter, execution) =
        prepare_guest_actions_fixture_sdk(prepared, &request, operation, config).unwrap();
    let outcome =
        tokio::time::timeout(Duration::from_secs(15), adapter.invoke(&request, operation)).await;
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
    let mut unexpected = 0;
    loop {
        match canary.accept() {
            Ok((connection, _)) => {
                unexpected += 1;
                drop(connection);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
            Err(error) => panic!("owned MCP-shaped target observation failed: {error}"),
        }
    }
    actions::canary_pulse(&canary);
    let result = result.unwrap().unwrap();
    eprintln!(
        "original unsupported MCP-shaped errors after joins: {:?}",
        result.errors()
    );
    assert!(
        acknowledged,
        "actual known first provider response required"
    );
    observed.unwrap().unwrap();
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["handler_errors"], 0);
    assert_eq!(finished["state"]["responses_written"], 1);
    let data = &finished["state"]["actions"];
    println!("unsupported_mcp_shaped_response={data}");
    assert_eq!(data["fixed_response_sent"], true);
    assert_eq!(data["mcp_function_offered"], false);
    assert_eq!(data["enabled_mcp_qualified"], false);
    assert_eq!(data["general_confinement_qualified"], false);
    assert_eq!(unexpected, 0);
    let requests = finished["state"]["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    for key in [
        "path_matches",
        "host_matches",
        "content_type_matches",
        "authorization_matches",
    ] {
        assert_eq!(requests[0][key], true);
    }
    assert_eq!(requests[0]["tls"], "TLSv1.3");
    assert_eq!(requests[0]["credential_in_body"], false);
    assert_eq!(result.known_sources(), 1);
    assert!(events
        .iter()
        .all(|event| !matches!(event, AttemptEvent::Completed { .. })));
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let (custody, _errors) = result.into_parts();
    let mut uncertain = match custody {
        GuestFixtureSerialCustody::Uncertain(uncertain) => *uncertain,
        GuestFixtureSerialCustody::Stopped(stopped) => stopped
            .into_turn()
            .prepare_uncertainty(
                "unsupported MCP-shaped response establishes no assigned host goal".into(),
            )
            .unwrap(),
        other => panic!("original joined root custody required: {other:?}"),
    };
    uncertain.record().await.unwrap();
    let history = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].to_status, "outcome_unknown");
    assert_eq!(local.consumed().await, parent);
    assert!(stub.events().is_empty());
    println!("actual unsupported MCP-shaped response: first known provider response1, no second protected request or SDK completion, live target positive before+after/unexpected0; original full root unknown/no terminal. No enabled MCP server/protocol tested.");
}
