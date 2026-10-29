//! Selected original serial Node/VM/source/TLS positives, outer result unknown.
use super::*;
use reasonbraid_node::GuestSerialEvent;

#[tokio::test]
#[ignore = "actual original source pump/Node/VM/TLS, explicitly qualified guest artifacts and installed public runtime"]
async fn bound_native_serial_original_source_pump() {
    native_serial_selected(2, 2, SerialEnd::Observation, true).await;
    native_serial_selected(4, 2, SerialEnd::Refusal, true).await;
}

#[tokio::test]
#[ignore = "post-feature actual original serial Node/VM/TLS, qualified protected guest artifacts and installed public runtime"]
async fn bound_native_serial_two_calls_and_later_typed_refusal() {
    for capacity in [2, 4] {
        native_serial(
            capacity,
            2,
            if capacity == 4 {
                SerialEnd::Refusal
            } else {
                SerialEnd::Observation
            },
        )
        .await;
    }
}

#[tokio::test]
#[ignore = "actual original serial early final, explicitly qualified serial-completion artifacts and installed public native runtime"]
async fn bound_native_serial_early_final_with_unused_slots() {
    for capacity in [2, 8] {
        native_serial(capacity, 1, SerialEnd::Observation).await;
    }
}

pub(super) enum SerialEnd {
    Observation,
    Refusal,
    BrokenControl,
    LostWait,
}

pub(super) async fn native_serial(capacity: u64, expected_calls: usize, end: SerialEnd) {
    native_serial_selected(capacity, expected_calls, end, false).await;
}

async fn native_serial_selected(capacity: u64, expected_calls: usize, end: SerialEnd, pump: bool) {
    let expect_refusal = matches!(end, SerialEnd::Refusal);
    let transport_failure = matches!(end, SerialEnd::BrokenControl | SerialEnd::LostWait);
    let wait_failure = matches!(end, SerialEnd::LostWait);
    let stub = StubControlPlane::start().await;
    let reservation = BudgetDimensions {
        calls: Some(capacity + 1),
        input_tokens: Some(2048 * (capacity + 1)),
        output_tokens: Some(2048 * (capacity + 1)),
        wall_clock_seconds: Some(60),
    };
    let root_limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(capacity),
            input_tokens: Some(2048 * capacity),
            output_tokens: Some(2048 * capacity),
            wall_clock_seconds: Some(30),
        },
        131072 * capacity,
        131072 * capacity,
    )
    .unwrap();
    let (fixture, node, local, turn) = host_calls::active_with_budgets(
        &stub,
        "native-serial-source",
        reservation.clone(),
        root_limits,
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
    assert_eq!(ready["phase"], "ready", "sanitized TLS startup: {ready}");
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let canary = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(&fixture, canary.local_addr().unwrap().port(), 18000);
    let prepared = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(config.prepare_serial_broker_sources().unwrap())
        .unwrap();
    let call_limits = HostBudgetLimits::new(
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
        call_limits,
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
    if pump {
        use reasonbraid_node::{GuestSerialSourcePhase, GuestSourceCallCustody};
        assert_eq!(expected_calls, 2);
        assert!(matches!(end, SerialEnd::Observation | SerialEnd::Refusal));
        let mut run = worker.prepare_serial_source_run().unwrap();
        assert!(
            worker.prepare_serial_source_run().is_err(),
            "one original pump claim"
        );
        assert_eq!(run.known_sources(), 0);
        let mut calls = Vec::new();
        loop {
            match run.step().await {
                GuestSerialSourcePhase::SourceReady => {
                    let source = run.sources().last().unwrap();
                    assert_eq!(source.phase(), GuestSourceCallPhase::FactRecorded);
                    let GuestSourceCallCustody::FactRecorded { owner, prior: None } =
                        source.custody()
                    else {
                        panic!("actual known stopped source required");
                    };
                    let offer = worker.received_broker_call().unwrap();
                    calls.push((
                        owner.hold().call_id.clone(),
                        offer.request_sha256().to_owned(),
                    ));
                    assert_eq!(run.known_sources(), calls.len());
                    assert_eq!(offer.sequence() as usize, calls.len());
                    assert!(matches!(
                        source.recorded_fact().unwrap().event,
                        HostCallEvent::Completed { .. }
                    ));
                    // Actual acknowledgement point precedes consumed publication.
                    assert_eq!(run.phase(), GuestSerialSourcePhase::SourceReady);
                }
                GuestSerialSourcePhase::SourcePublished => {
                    assert_eq!(
                        run.sources().last().unwrap().phase(),
                        GuestSourceCallPhase::SourceConsumed
                    );
                }
                GuestSerialSourcePhase::ExecutionObserved => break,
                GuestSerialSourcePhase::Failed if expect_refusal => break,
                phase => panic!("original pump {phase:?}: {:?}", run.first_error()),
            }
        }
        assert_eq!(calls.len(), expected_calls);
        let first_error = if expect_refusal {
            assert!(run.observation().is_none());
            let Some(reasonbraid_node::GuestSerialSourceError::Receive(error)) = run.first_error()
            else {
                panic!("retain actual first receive error");
            };
            assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
            Some(error.to_string())
        } else {
            let observed = run.observation().unwrap();
            assert_eq!(observed.sequence() as usize, calls.len());
            assert_eq!(observed.child_exit(), 0);
            assert!(observed.direct_child_reaped() && observed.group_signals_confirmed());
            assert!(observed.output_complete() && observed.input_reverified());
            assert!(observed.original_deadline_applied() && observed.broker_response_delivered());
            assert!(!observed.launch_qualified());
            assert!(run.first_error().is_none());
            None
        };
        assert_eq!(run.cleanup().await, GuestSerialSourcePhase::Closed);
        assert!(run.cleanup_ready());
        let parts = run.into_parts();
        if let Some(first) = &first_error {
            let Some(reasonbraid_node::GuestSerialSourceError::Receive(error)) = parts.error()
            else {
                panic!("cleanup preserves original receive error");
            };
            assert_eq!(&error.to_string(), first);
        } else {
            assert!(parts.error().is_none());
        }
        assert_eq!(parts.sources().len(), expected_calls);
        assert!(parts
            .sources()
            .iter()
            .all(|source| source.phase() == GuestSourceCallPhase::SourceConsumed));
        let (sources, error) = parts.into_parts();
        assert_eq!(error.is_some(), expect_refusal);
        drop(sources); // Actual stopped/fact/publication owners held through final reception.
        let stopped = worker.finish().unwrap();
        assert_eq!(
            stopped.exit_status().unwrap().code(),
            Some(if expect_refusal { 1 } else { 0 })
        );
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
        let finished = tls.finish();
        let state = &finished["state"];
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["handler_errors"], 0);
        let requests = state["requests"].as_array().unwrap();
        assert_eq!(requests.len(), expected_calls);
        for (request, (id, digest)) in requests.iter().zip(&calls) {
            assert_eq!(request["tls"], "TLSv1.3");
            assert_eq!(request["body_sha256"], *digest);
            assert_eq!(request["credential_in_body"], false);
            for field in [
                "path_matches",
                "host_matches",
                "content_type_matches",
                "authorization_matches",
            ] {
                assert_eq!(request[field], true);
            }
            let facts = node.journal().host_call_facts(id).await.unwrap();
            assert_eq!(facts.len(), 2);
            assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
            assert!(matches!(facts[1].event, HostCallEvent::Completed { .. }));
        }
        assert_eq!(
            node.journal()
                .host_budget_held(&scope)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(expected_calls as u64)
        );
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        println!("original source pump refusal={expect_refusal}: two actual Node/VM/source/TLS calls, exact stopped/fact SourceReady before consumed, original controllers through final or first EOF and explicit cleanup/parts/guest wait/TLS finish; first error preserved, full unresolved outer/no terminal; synthetic only");
        return;
    }
    let mut sources = Vec::new();
    let mut offers = Vec::new();
    let mut calls = Vec::new();
    let final_observed = 'events: loop {
        match worker.receive_serial_event() {
            Ok(GuestSerialEvent::Call(offer)) => {
                let sequence = sources.len() as u64 + 1;
                assert_eq!(offer.sequence(), sequence);
                assert_eq!(offer.scope_id(), scope);
                assert!(sequence <= capacity);
                assert!(
                    sequence <= expected_calls as u64,
                    "selected fixed guest emitted an extra Call"
                );
                let digest = offer.request_sha256().to_owned();
                offers.push(offer); // Actual original borrowed contexts, not cloned data.
                let mut source = worker.prepare_source_call();
                assert_eq!(
                    source.reserve().await,
                    GuestSourceCallPhase::InputReady,
                    "original reserve: {:?}",
                    source.reservation_error()
                );
                let call_id = match source.custody() {
                    GuestSourceCallCustody::Input(input) => input.hold().call_id.clone(),
                    _ => unreachable!("actual reserved source input required"),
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
                assert_eq!(source.completion().unwrap().calls(), 1);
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
                if transport_failure {
                    super::serial_transport::refuse_consumed(&root, &worker, &mut source);
                    calls.push((call_id, digest));
                    sources.push(source);
                    break 'events false;
                }
                assert_eq!(
                    source.publish_source_consumed(),
                    GuestSourceCallPhase::SourceConsumed,
                    "{:?}",
                    source.source_consumption_error()
                );
                calls.push((call_id, digest));
                sources.push(source); // Hold every actual stopped source/controller until final data.
                for (index, old) in offers.iter().enumerate() {
                    assert_eq!(old.sequence(), index as u64 + 1);
                    assert_eq!(old.request_sha256(), calls[index].1);
                }
            }
            Ok(GuestSerialEvent::ExecutionObserved(observed)) => {
                assert!(
                    !expect_refusal,
                    "tool-refusal fixture must not publish final observation"
                );
                assert_eq!(observed.sequence(), sources.len() as u64);
                assert_eq!(observed.scope_id(), scope);
                assert_eq!(observed.child_outcome(), "completed");
                assert_eq!(observed.child_exit(), 0);
                assert!(observed.direct_child_reaped() && observed.group_signals_confirmed());
                assert!(observed.output_complete() && observed.input_reverified());
                assert!(
                    observed.original_deadline_applied() && observed.broker_response_delivered()
                );
                assert!(!observed.launch_qualified());
                break true;
            }
            Err(error) => {
                assert!(
                    expect_refusal,
                    "valid-only fixture must finish with its actual final observation"
                );
                assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
                assert_eq!(
                    sources.len(),
                    expected_calls,
                    "actual completed sources must precede the expected typed refusal"
                );
                assert!(worker.received_execution_observation().is_none());
                assert_eq!(worker.received_broker_call().unwrap().sequence(), 2);
                break false;
            }
        }
    };
    assert_eq!(
        sources.len(),
        expected_calls,
        "exact admitted source count required"
    );
    assert_eq!(
        node.journal()
            .host_budget_held(&scope)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(expected_calls as u64),
        "unused slots or denied frames create no extra Node call hold"
    );
    if transport_failure {
        assert_eq!(sources.len(), 1);
        for source in sources {
            super::serial_transport::transfer_failed_source(source);
        }
    } else {
        assert!(sources
            .iter()
            .all(|source| source.phase() == GuestSourceCallPhase::SourceConsumed));
        drop(sources); // Actual direct waits/facts/publication already consumed; end original loans.
    }
    drop(offers);
    if wait_failure {
        super::serial_wait::finish_uncertain(worker).await;
    } else {
        let stopped = worker.finish().unwrap();
        assert_eq!(
            stopped.exit_status().unwrap().code(),
            Some(if transport_failure {
                97
            } else if final_observed {
                0
            } else {
                1
            })
        );
        if final_observed {
            assert_eq!(
                stopped.execution_observation().unwrap().sequence(),
                calls.len() as u64
            );
        } else {
            assert!(stopped.execution_observation().is_none());
        }
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
    }
    let finished = tls.finish();
    assert_eq!(finished["phase"], "stopped");
    let state = &finished["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(requests.len(), calls.len());
    for (request, (id, digest)) in requests.iter().zip(&calls) {
        for key in [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(request[key], true, "actual request {key}");
        }
        assert_eq!(request["body_sha256"], *digest);
        assert_eq!(request["tls"], "TLSv1.3");
        assert_eq!(request["credential_in_body"], false);
        let facts = node.journal().host_call_facts(id).await.unwrap();
        assert_eq!(facts.len(), 2);
        assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
        assert!(matches!(facts[1].event, HostCallEvent::Completed { .. }));
    }
    if wait_failure {
        assert!(node
            .journal()
            .host_budget_closure(&scope)
            .await
            .unwrap()
            .is_some());
    }
    assert_eq!(local.consumed().await, reservation);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    println!("original serial capacity={capacity}: {} actual Node/VM Call/source/TLS POSTs, exact known facts/direct waits, consumed published={}, original source custody retained until final reception or failed transfer, final observed={final_observed}, exactly {expected_calls} source holds, actual source/VM/TLS cleanup, guest wait confirmed={}, full unresolved outer charge/no terminal; synthetic provider only",
             calls.len(), !transport_failure, !wait_failure);
}
