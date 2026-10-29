//! One original completed source, failed frozen metadata, canceled retry wait.
use super::*;
use reasonbraid_node::{GuestSerialEvent, GuestSourceCallCustody};

#[tokio::test]
#[ignore = "actual original Node/VM/source/TLS with qualified serial-completion artifacts; metadata-only retry"]
async fn bound_native_original_fact_retry_keeps_frozen_source() {
    native_fact_retry(false).await;
}

#[tokio::test]
#[ignore = "actual original source plus failed uncertainty write, direct guest cleanup and same-intent recovery"]
async fn bound_native_original_guest_uncertainty_survives_stopped_transfer() {
    native_fact_retry(true).await;
}

async fn native_fact_retry(transfer_uncertainty: bool) {
    let stub = StubControlPlane::start().await;
    let reservation = BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(6144),
        output_tokens: Some(6144),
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
    let (fixture, node, local, turn) =
        host_calls::active_with_budgets(&stub, "native-fact-retry", reservation.clone(), limits)
            .await;
    let scope = turn.scope().scope_id.clone();
    let attempt = turn.scope().attempt_id.clone();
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
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(2048),
                output_tokens: Some(2048),
                wall_clock_seconds: Some(10),
            },
            131072,
            131072,
        )
        .unwrap(),
        4000,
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
    worker.receive_ready().unwrap();
    worker.grant_execution().await.unwrap();
    let GuestSerialEvent::Call(offer) = worker.receive_serial_event().unwrap() else {
        panic!("actual original Call required");
    };
    let digest = offer.request_sha256().to_owned();
    let mut source = worker.prepare_source_call();
    assert!(source.prepare_fact_retry().is_none());
    assert_eq!(source.reserve().await, GuestSourceCallPhase::InputReady);
    let call = match source.custody() {
        GuestSourceCallCustody::Input(input) => input.hold().call_id.clone(),
        _ => panic!("actual original input required"),
    };
    assert_eq!(source.prepare(), GuestSourceCallPhase::Prepared);
    assert_eq!(source.launch(), GuestSourceCallPhase::Running);
    assert_eq!(source.receive_ready(), GuestSourceCallPhase::Ready);
    assert_eq!(source.grant().await, GuestSourceCallPhase::Granted);
    assert_eq!(
        source.receive_completion(),
        GuestSourceCallPhase::CompletionReceived
    );
    assert_eq!(source.finish(), GuestSourceCallPhase::Stopped);
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TRIGGER refuse_original_frozen_fact BEFORE INSERT ON host_call_facts WHEN NEW.kind='completed' BEGIN SELECT RAISE(FAIL,'labeled original fact retry failure'); END")
        .execute(&pool).await.unwrap();
    let before = Utc::now();
    assert_eq!(
        source.record_fact().await,
        GuestSourceCallPhase::FactRecordFailed
    );
    let after = Utc::now();
    let first = source
        .prepare_fact_retry()
        .expect("original storage error transferred before retry await");
    assert!(first
        .to_string()
        .contains("labeled original fact retry failure"));
    assert_eq!(source.phase(), GuestSourceCallPhase::RecordingFact);
    assert!(
        source.prepare_fact_retry().is_none(),
        "no second reset while recording"
    );
    sqlx::query("DROP TRIGGER refuse_original_frozen_fact")
        .execute(&pool)
        .await
        .unwrap();
    let lock = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let canceled = tokio::time::timeout(Duration::from_millis(20), source.record_fact()).await;
    assert!(canceled.is_err());
    assert_eq!(source.phase(), GuestSourceCallPhase::RecordingFact);
    assert!(first
        .to_string()
        .contains("labeled original fact retry failure"));
    lock.rollback().await.unwrap();
    assert_eq!(
        source.record_fact().await,
        GuestSourceCallPhase::FactRecorded
    );
    let fact = source.recorded_fact().unwrap();
    assert!(matches!(fact.event, HostCallEvent::Completed { .. }));
    assert!(
        fact.recorded_at >= before && fact.recorded_at <= after,
        "actual first frozen time retained"
    );
    assert!(source.prepare_fact_retry().is_none());
    assert_eq!(
        source.record_fact().await,
        GuestSourceCallPhase::FactRecorded
    );
    assert_eq!(
        source.publish_source_consumed(),
        GuestSourceCallPhase::SourceConsumed
    );
    let GuestSerialEvent::ExecutionObserved(observed) = worker.receive_serial_event().unwrap()
    else {
        panic!("actual final required after one consumed source");
    };
    assert_eq!(observed.sequence(), 1);
    assert_eq!(observed.child_exit(), 0);
    assert!(!observed.launch_qualified());
    let original_intent = if transfer_uncertainty {
        sqlx::query("CREATE TRIGGER refuse_original_guest_unknown BEFORE UPDATE OF status ON attempts WHEN NEW.status='outcome_unknown' BEGIN SELECT RAISE(FAIL,'labeled original guest uncertainty failure'); END")
            .execute(&pool).await.unwrap();
        let before = Utc::now();
        let uncertain = worker
            .prepare_uncertainty("original guest frozen intent before cleanup".into())
            .unwrap();
        let after = Utc::now();
        let first = uncertain.record().await.unwrap_err();
        assert!(!uncertain.recorded());
        assert!(first
            .to_string()
            .contains("labeled original guest uncertainty failure"));
        assert_eq!(
            node.journal()
                .attempt_summary(&attempt)
                .await
                .unwrap()
                .status,
            "dispatched"
        );
        assert!(node
            .journal()
            .host_budget_closure(&scope)
            .await
            .unwrap()
            .is_some());
        Some((before, after, first))
    } else {
        None
    };
    drop(source); // All actual stopped/fact/publication owners retained through final.
    let stopped = worker.finish().unwrap();
    assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
    assert!(!stopped.uncertainty_recorded());
    if let Some((before, after, first)) = original_intent {
        let mut uncertain = stopped.into_uncertain().unwrap();
        assert!(
            !uncertain.recorded(),
            "failed first write stays pending after actual cleanup"
        );
        assert!(first
            .to_string()
            .contains("labeled original guest uncertainty failure"));
        sqlx::query("DROP TRIGGER refuse_original_guest_unknown")
            .execute(&pool)
            .await
            .unwrap();
        uncertain.record().await.unwrap();
        assert!(uncertain.recorded());
        let saved = node.journal().attempt_summary(&attempt).await.unwrap();
        assert_eq!(saved.status, "outcome_unknown");
        let evidence: Value = serde_json::from_str(saved.evidence.as_ref().unwrap()).unwrap();
        assert_eq!(evidence["host_scope_id"], scope);
        assert_eq!(
            evidence["reason"],
            "original guest frozen intent before cleanup"
        );
        let history = node.journal().attempt_history(&attempt).await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].to_status, "outcome_unknown");
        let frozen = chrono::DateTime::parse_from_rfc3339(&history[1].at)
            .unwrap()
            .with_timezone(&Utc);
        assert!(
            frozen >= before && frozen <= after,
            "same original uncertainty time, not cleanup/retry time"
        );
        uncertain.record().await.unwrap();
        assert_eq!(
            node.journal().attempt_history(&attempt).await.unwrap(),
            history
        );
        assert_eq!(
            node.journal().attempt_summary(&attempt).await.unwrap(),
            saved
        );
    } else {
        let returned = stopped.into_uncertain().unwrap_err();
        assert_eq!(returned.exit_status().unwrap().code(), Some(0));
        let active = (*returned).into_turn();
        assert_eq!(active.scope().scope_id, scope);
    }
    let finished = tls.finish();
    let state = &finished["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(
        requests.len(),
        1,
        "metadata retry cannot redispatch provider"
    );
    let request = &requests[0];
    assert_eq!(request["body_sha256"], digest);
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
    let facts = node.journal().host_call_facts(&call).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
    assert!(matches!(facts[1].event, HostCallEvent::Completed { .. }));
    assert_eq!(
        node.journal()
            .host_budget_held(&scope)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(1)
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
    pool.close().await;
    println!("original frozen fact retry and stopped uncertainty transfer={transfer_uncertainty}: actual one Node/VM/source/TLS request, frozen first storage error/time through canceled retry; guest uncertainty first write failure survives actual guest cleanup into same owned intent/root and one unknown edge, or no-intent refusal preserves same stopped owner; full outer/no terminal");
}
