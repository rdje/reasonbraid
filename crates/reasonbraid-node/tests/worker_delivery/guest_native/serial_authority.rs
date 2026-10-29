//! Local original-scope freshness after an actual known serial predecessor.
use super::*;
use reasonbraid_node::{GuestProducerReserveError, GuestSerialEvent, HostBudgetError};

#[tokio::test]
#[ignore = "actual original serial Node/VM/TLS, known first source then closed/revoked second reservation; qualified default guest artifacts required"]
async fn bound_native_serial_later_reservation_authority() {
    for revoked in [false, true] {
        later_reservation(revoked).await;
    }
}

async fn later_reservation(revoked: bool) {
    let stub = StubControlPlane::start().await;
    let reservation = BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(8192),
        output_tokens: Some(8192),
        wall_clock_seconds: Some(60),
    };
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(4096),
            output_tokens: Some(4096),
            wall_clock_seconds: Some(30),
        },
        262144,
        262144,
    )
    .unwrap();
    let (fixture, node, local, turn) = host_calls::active_with_budgets(
        &stub,
        "native-serial-reservation",
        reservation.clone(),
        limits,
    )
    .await;
    let scope = turn.scope().scope_id.clone();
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
    let canary = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(&fixture, canary.local_addr().unwrap().port(), 18000);
    let prepared = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(config.prepare_serial_broker_sources().unwrap())
        .unwrap();
    let per_call = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2048),
            output_tokens: Some(2048),
            wall_clock_seconds: Some(10),
        },
        131072,
        131072,
    )
    .unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        per_call,
        2000,
    )
    .unwrap();
    let worker = prepared
        .launch_serial_broker(
            policy,
            relative(&root, &fixture.join("attempts/worker/certificate.pem")),
            Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    assert_eq!(worker.receive_ready().unwrap().scope_id(), scope);
    worker.grant_execution().await.unwrap();
    let first = match worker.receive_serial_event().unwrap() {
        GuestSerialEvent::Call(offer) => offer,
        GuestSerialEvent::ExecutionObserved(_) => panic!("actual first Call required"),
    };
    assert_eq!(first.sequence(), 1);
    let digest = first.request_sha256().to_owned();
    let mut source = worker.prepare_source_call();
    assert_eq!(
        source.reserve().await,
        GuestSourceCallPhase::InputReady,
        "{:?}",
        source.custody()
    );
    let id = match source.custody() {
        GuestSourceCallCustody::Input(input) => input.hold().call_id.clone(),
        _ => unreachable!("actual first input required"),
    };
    assert_eq!(
        source.prepare(),
        GuestSourceCallPhase::Prepared,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.launch(),
        GuestSourceCallPhase::Running,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.receive_ready(),
        GuestSourceCallPhase::Ready,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.grant().await,
        GuestSourceCallPhase::Granted,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.receive_completion(),
        GuestSourceCallPhase::CompletionReceived,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.finish(),
        GuestSourceCallPhase::Stopped,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.record_fact().await,
        GuestSourceCallPhase::FactRecorded,
        "{:?}",
        source.custody()
    );
    assert!(matches!(
        source.recorded_fact().unwrap().event,
        HostCallEvent::Completed { .. }
    ));
    assert_eq!(
        source.publish_source_consumed(),
        GuestSourceCallPhase::SourceConsumed,
        "{:?}",
        source.source_consumption_error()
    );
    let held = node.journal().host_budget_held(&scope).await.unwrap();
    assert_eq!(held.dimensions().calls, Some(1));
    if revoked {
        node.journal()
            .set_revocation_epoch_for(TENANT, 8)
            .await
            .unwrap();
    } else {
        node.journal()
            .close_host_budget_scope(&scope, Utc::now())
            .await
            .unwrap();
    }
    let second = match worker.receive_serial_event().unwrap() {
        GuestSerialEvent::Call(offer) => offer,
        GuestSerialEvent::ExecutionObserved(_) => panic!("actual second Call required"),
    };
    assert_eq!(second.sequence(), 2);
    assert_eq!(first.sequence(), 1);
    assert_eq!(first.request_sha256(), digest);
    let mut denied = worker.prepare_source_call();
    assert_eq!(
        denied.reserve().await,
        GuestSourceCallPhase::ReservationFailed
    );
    let expected = if revoked {
        "host cached allow is stale, future-dated or refused"
    } else {
        "host budget scope is closed"
    };
    let error = denied.reservation_error().unwrap();
    assert!(std::ptr::eq(error.worker(), &worker));
    match error {
        GuestProducerReserveError::Reservation(cause, _) => {
            assert!(
                matches!(cause, HostBudgetError::Refused(reason) if *reason == expected),
                "{cause:?}"
            );
        }
        _ => panic!("actual canonical Node reservation refusal required"),
    }
    let original_error = std::ptr::from_ref(error);
    assert_eq!(
        denied.reserve().await,
        GuestSourceCallPhase::ReservationFailed
    );
    assert_eq!(denied.prepare(), GuestSourceCallPhase::ReservationFailed);
    assert!(std::ptr::eq(
        denied.reservation_error().unwrap(),
        original_error
    ));
    assert_eq!(source.phase(), GuestSourceCallPhase::SourceConsumed);
    assert!(worker.received_execution_observation().is_none());
    assert_eq!(node.journal().host_budget_held(&scope).await.unwrap(), held);
    drop(denied); // No second child/hold was created; retain its cause through all assertions.
    drop(source); // First actual source wait/fact/publication already consumed.
    let stopped = worker.finish().unwrap();
    assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
    assert!(stopped.execution_observation().is_none());
    assert_eq!(stopped.broker_call().unwrap().sequence(), 2);
    let active = stopped.into_turn();
    assert_eq!(active.scope().scope_id, scope);
    let finished = tls.finish();
    let state = &finished["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["body_sha256"], digest);
    assert_eq!(requests[0]["authorization_matches"], true);
    assert_eq!(requests[0]["tls"], "TLSv1.3");
    assert_eq!(requests[0]["credential_in_body"], false);
    let facts = node.journal().host_call_facts(&id).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
    assert!(matches!(facts[1].event, HostCallEvent::Completed { .. }));
    assert_eq!(node.journal().host_budget_held(&scope).await.unwrap(), held);
    assert_eq!(local.consumed().await, reservation);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    println!("original serial later reservation revoked={revoked}: actual known first source/consumed3 then proposal2, exact fresh refusal '{expected}', same retained error on repeats, no second hold/source/POST or final observation, original guest/VM/TLS cleanup and full outer charge; local journal only");
}
