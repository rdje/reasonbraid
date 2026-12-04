//! Actual protected 302 response; live forbidden destination remains uncontacted.
use super::*;
use reasonbraid_adapter::Adapter;
use reasonbraid_node::{prepare_guest_actions_fixture_sdk, GuestFixtureSerialCustody};

#[tokio::test]
#[ignore = "actual original SDK/Node/VM protected TLS302 and live redirect destination; serial-actions artifacts"]
async fn bound_native_protected_redirect_keeps_live_destination_uncontacted() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, config, request, mut tls, canary) =
        sdk::fixture_run_with_mode(
            &stub,
            "native-protected-redirect",
            2,
            std::time::Duration::from_secs(25),
            "redirect-canary",
        )
        .await;
    let parent = prepared.parent().dimensions;
    let scope = prepared.scope().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    canary.set_nonblocking(true).unwrap();
    actions::canary_pulse(&canary);
    let (adapter, execution) =
        prepare_guest_actions_fixture_sdk(prepared, &request, operation, config).unwrap();
    let mut invoking = Box::pin(adapter.invoke(&request, operation));
    let mut joining = tokio::task::spawn_blocking(move || execution.into_result());
    let (result, premature_outcome) = tokio::select! {
        result = &mut joining => (result, None),
        outcome = &mut invoking => ((&mut joining).await, Some(outcome)),
    };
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
            Err(error) => panic!("owned redirect listener observation failed: {error}"),
        }
    }
    actions::canary_pulse(&canary);
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let source_facts: Vec<String> = sqlx::query_scalar(
        "SELECT f.kind FROM host_call_facts f JOIN host_call_holds h ON f.call_id=h.call_id WHERE h.scope_id=? ORDER BY f.seq"
    ).bind(&scope.scope_id).fetch_all(&db).await.unwrap();
    db.close().await;
    let result = result.unwrap().unwrap();
    eprintln!(
        "original redirect errors after joins: {:?}",
        result.errors()
    );
    assert!(premature_outcome.is_none());
    assert!(
        tokio::time::timeout(Duration::from_millis(10), invoking.as_mut())
            .await
            .is_err()
    );
    drop(invoking);
    assert_eq!(unexpected, 0, "redirect destination received a connection");
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["handler_errors"], 0);
    assert_eq!(finished["state"]["response_status"], 302);
    assert_eq!(finished["state"]["redirect_canary_selected"], true);
    assert_eq!(finished["state"]["responses_written"], 1);
    let requests = finished["state"]["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["method"], "POST");
    assert_eq!(requests[0]["tls"], "TLSv1.3");
    for key in [
        "path_matches",
        "host_matches",
        "content_type_matches",
        "authorization_matches",
    ] {
        assert_eq!(requests[0][key], true);
    }
    assert_eq!(requests[0]["credential_in_body"], false);
    assert_eq!(result.known_sources(), 0);
    assert!(!result.errors().is_empty());
    assert_eq!(source_facts, ["dispatch", "outcome_unknown"]);
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let (custody, _original_errors) = result.into_parts();
    let GuestFixtureSerialCustody::Uncertain(mut uncertain) = custody else {
        panic!("original unknown root required after protected redirect refusal");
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
    println!("actual protected redirect: TLS POST1/server302 write1, live forbidden destination controls before+after/unexpected0; source dispatch→unknown/known0, SDK observation pending, original full root unknown/no terminal. Server write is not parsed-client302 attestation.");
}
