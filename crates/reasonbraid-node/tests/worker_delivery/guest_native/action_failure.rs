//! Deliberate pre-grant failure keeps original cause, custody and conservative root.
use super::*;
use reasonbraid_adapter::Adapter;
use reasonbraid_node::{
    prepare_guest_actions_fixture_sdk, GuestFixtureSerialCustody, GuestFixtureSerialError,
    GuestSerialSourceError,
};

#[tokio::test]
#[ignore = "actual original SDK/Node/VM source reservation refusal and retained diagnostics; serial-actions artifacts"]
async fn bound_native_action_reservation_failure_retains_original_diagnostic() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, prepared, config, request, mut tls, _canary) =
        sdk::fixture_run_with_mode(
            &stub,
            "native-action-failure",
            2,
            std::time::Duration::from_secs(25),
            "actions",
        )
        .await;
    let parent = prepared.parent().dimensions;
    let scope = prepared.scope().clone();
    let operation = scope.binding["operation_id"].as_str().unwrap();
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TRIGGER reject_action_source_reservation BEFORE INSERT ON host_call_holds BEGIN SELECT RAISE(FAIL,'labeled action source reservation diagnostic'); END")
        .execute(&db).await.unwrap();
    let (adapter, execution) =
        prepare_guest_actions_fixture_sdk(prepared, &request, operation, config).unwrap();
    let mut invoking = Box::pin(adapter.invoke(&request, operation));
    let mut joining = tokio::task::spawn_blocking(move || execution.into_result());
    // SDK observation is polled so it starts this original execution, while its
    // actual join/result stays independently owned through any observation end.
    let (result, premature_outcome) = tokio::select! {
        result = &mut joining => (result, None),
        outcome = &mut invoking => ((&mut joining).await, Some(outcome)),
    };
    let finished = tls.finish();
    sqlx::query("DROP TRIGGER reject_action_source_reservation")
        .execute(&db)
        .await
        .unwrap();
    let hold_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM host_call_holds WHERE scope_id=?")
            .bind(&scope.scope_id)
            .fetch_one(&db)
            .await
            .unwrap();
    db.close().await;
    let result = result.unwrap().unwrap();
    // Consume every native/TLS/SQL owner before checking the first cause. These
    // are the actual returned errors; no copied state manufactures root custody.
    eprintln!(
        "original labeled action errors after joins: {:?}",
        result.errors()
    );
    assert!(
        premature_outcome.is_none(),
        "no pre-ack failure/completion invention"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(10), invoking.as_mut())
            .await
            .is_err()
    );
    drop(invoking);
    assert_eq!(result.known_sources(), 0);
    assert!(result.errors().iter().any(|error| matches!(
        error,
        GuestFixtureSerialError::Source(GuestSerialSourceError::Source {
            index: 0,
            phase: GuestSourceCallPhase::ReservationFailed,
        })
    )));
    let original_cause = result
        .errors()
        .iter()
        .find_map(|error| match error {
            GuestFixtureSerialError::Budget(error) => Some(error),
            _ => None,
        })
        .expect("actual original reservation error retained");
    assert!(original_cause
        .to_string()
        .contains("labeled action source reservation diagnostic"));
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["handler_errors"], 0);
    assert!(finished["state"]["requests"].as_array().unwrap().is_empty());
    assert_eq!(finished["state"]["actions"]["qualified"], false);
    assert_eq!(local.consumed().await, parent);
    assert_eq!(hold_count, 0);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let (custody, _original_errors) = result.into_parts();
    let GuestFixtureSerialCustody::Uncertain(mut uncertain) = custody else {
        panic!("original conservative unknown root required");
    };
    uncertain.record().await.unwrap();
    let history = node
        .journal()
        .attempt_history(&scope.attempt_id)
        .await
        .unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].to_status, "dispatched");
    assert_eq!(history[1].to_status, "outcome_unknown");
    let summary = node
        .journal()
        .attempt_summary(&scope.attempt_id)
        .await
        .unwrap();
    let evidence: Value = serde_json::from_str(summary.evidence.as_ref().unwrap()).unwrap();
    assert_eq!(evidence["host_scope_id"], scope.scope_id);
    assert_eq!(local.consumed().await, parent);
    assert!(stub.events().is_empty());
    println!("actual labeled source reservation refusal: original stage and storage cause retained after joins; protected POST0/known source0/no SDK ack or terminal; original full root unknown. Historical untraced refusal cause is not inferred.");
}
