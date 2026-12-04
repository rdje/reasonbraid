//! Actual normal Worker, fixed Native two-Call input and strict TLS observations.
use super::*;
use std::collections::BTreeSet;
use std::sync::Mutex;

#[derive(Default)]
struct Flow {
    keys: Mutex<Vec<RequestId>>,
    receipts: AtomicUsize,
    checks: AtomicUsize,
    gated_sources: AtomicUsize,
    source_started: tokio::sync::Notify,
    source_release: tokio::sync::Notify,
    report_started: tokio::sync::Notify,
    report_release: tokio::sync::Notify,
    reports: Mutex<Vec<Value>>,
    polls: AtomicUsize,
}

// Local cfg keeps this loopback fixture outside per-file production censuses.
#[cfg(test)]
#[tokio::test]
#[ignore = "explicit pinned mailbox assets/artifact and 8GiB admission; actual normal Worker known Native cycle"]
async fn known_normal_tick_retains_native_sources_report_and_retirement() {
    run_normal_case(false).await;
}

#[cfg(test)]
#[tokio::test]
#[ignore = "explicit pinned mailbox assets/artifact and 8GiB admission; actual normal Worker unknown Native cycle"]
async fn unknown_normal_tick_preserves_full_hold_first_report_and_retirement() {
    run_normal_case(true).await;
}

// Local cfg preserves the exact production-census exclusion after sharing.
#[cfg(test)]
async fn run_normal_case(unknown: bool) {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    let mut fixture = reasonbraid_core::fixture::Fixture::create(
        "mailbox-native-ready",
        if unknown {
            "normal-worker-unknown"
        } else {
            "normal-worker-known"
        },
    )
    .unwrap();
    fixture.retain();
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let base = relative(fixture.path());
    for name in ["runtime-attempts", "provider-attempts", "credentials"] {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(fixture.join(name))
            .unwrap();
    }
    let mut tls = tls::TlsFixture::start_with_response(fixture.path(), "ordered-two");
    credential::write_key(&fixture.join("credentials/unopened.key"));
    let profile = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1";
    private_json(
        &fixture.join("runtime.json"),
        &json!({
            "version": 1, "profile": profile, "assets": assets,
            "attempts": format!("{base}/runtime-attempts"),
        }),
    );
    private_json(
        &fixture.join("provider.json"),
        &json!({
            "version": 1, "profile": profile,
            "endpoint": "https://provider.example.invalid/v1/responses",
            "model": "reasonbraid-probe-model",
            "credential": {"path": format!("{base}/credentials/unopened.key"), "version": "v1"},
            "attempts": format!("{base}/provider-attempts"),
            "tls": {"minimum": "1.3", "trust": "system"},
        }),
    );
    private_json(
        &fixture.join("startup.json"),
        &json!({
            "version": 1, "profile": "darwin_arm64_serial_mailbox",
            "runtime_profile": format!("{base}/runtime.json"),
            "provider_profile": format!("{base}/provider.json"),
            "artifacts": artifacts, "certificate": format!("{base}/certificate.pem"),
            "host_control_port": 4312, "fixture_port": tls.port(),
            "startup_lifetime_ms": 30000, "call_lifetime_ms": 15000,
        }),
    );
    let (tenant, role, sender, id, command) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        MailboxCommandId::new(),
    );
    let maximum =
        json!({"calls": 2, "input_tokens": 20, "output_tokens": 4096, "wall_clock_seconds": 80});
    let mut policy_data = policy(tenant, role, sender);
    policy_data["limits"]["per_attempt"] = maximum.clone();
    policy_data["limits"]["per_root"] = maximum.clone();
    policy_data["runtime_profile"] = json!(format!("{base}/runtime.json"));
    policy_data["provider_profile"] = json!(format!("{base}/provider.json"));
    private_json(&fixture.join("policy.json"), &policy_data);
    private_json(
        &fixture.join("worker.json"),
        &json!({
            "version": 1, "policy": format!("{base}/policy.json"),
            "startup_profile": format!("{base}/startup.json"), "max_calls": 2,
            "call_maximum": {
                "calls": 1, "input_tokens": 10, "output_tokens": 2048, "wall_clock_seconds": 30,
                "request_bytes": crate::MAX_MAILBOX_SOURCE_REQUEST_BYTES, "response_bytes": 2 * 1024 * 1024,
            },
        }),
    );
    let issued = server_now().checked_add_millis(-500).unwrap();
    let expires = server_now().checked_add_millis(600_000).unwrap();
    let input = json!({
        "command_id": command,
        "input": {
            "tenant_id": tenant, "message_id": "native-normal-worker", "sender_role": sender,
            "recipient_role": role, "kind": "question", "body": if unknown { "Actual normal Worker unknown Native cycle" } else { "Actual normal Worker known Native cycle" },
            "created_at": issued.checked_add_millis(-1_000).unwrap(), "expires_at": expires,
        },
        "root": {"root_message_id": "native-normal-worker", "input_depth": 0, "limits": {
            "per_attempt": maximum, "per_root": maximum, "max_reply_depth": 1, "max_concurrent": 1,
            "issued_at": issued.checked_add_millis(-1_000).unwrap(), "expires_at": expires,
        }},
        "reservation": {"reservation_id": reasonbraid_core::MailboxReservationId::new(),
            "held": maximum, "issued_at": issued, "expires_at": expires},
        "policy_version": 1, "authorization_id": AuthorizationRecordId::new(), "lease_epoch": 7,
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&fixture.join("node.db"), &url, id).await;
    let reader = Journal::open_readonly(fixture.join("node.db"))
        .await
        .unwrap();
    let flow = Arc::new(Flow::default());
    let (control, journal, provider) = (
        flow.clone(),
        reader.clone(),
        fixture.join("provider-attempts"),
    );
    let router = Router::new().route("/v1/nodes/mailbox", post(move |request: Request| {
        let (control, journal, input, provider) = (control.clone(), journal.clone(), input.clone(), provider.clone());
        async move {
            let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().node_id, id.to_string());
            assert_eq!(request.as_parts().fencing_token, TOKEN);
            assert_eq!(request.as_parts().lease_epoch, 7);
            let result = match &request.as_parts().operation {
                MailboxWireOperation::Claim { request_id } => {
                    let active = journal.mailbox_controller_claim().await.unwrap().unwrap();
                    assert_eq!(active.request_id, *request_id);
                    assert!(active.command_id.is_none());
                    let first = { let mut keys = control.keys.lock().unwrap(); keys.push(*request_id); keys.len() == 1 };
                    if first {
                        json!({"kind": "original", "request_id": request_id, "command": input})
                    } else {
                        json!({"kind": "empty", "request_id": request_id,
                            "authorization_id": AuthorizationRecordId::new(), "decided_at": server_now(), "replayed": false})
                    }
                }
                MailboxWireOperation::Receipt { command_id } => {
                    assert_eq!(*command_id, command);
                    assert!(journal.mailbox_command(command).await.unwrap().is_some());
                    control.receipts.fetch_add(1, Ordering::SeqCst);
                    json!({"kind": "received", "command_id": command,
                        "exposed_at": issued, "received_at": server_now(), "replayed": false})
                }
                MailboxWireOperation::CheckStart { command_id } => {
                    assert_eq!(*command_id, command);
                    let index = control.checks.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(journal.mailbox_attempt(command).await.unwrap().unwrap().status,
                        if index == 0 { ProviderAttemptState::Prepared } else { ProviderAttemptState::Dispatched });
                    assert!(journal.mailbox_local_hold(command).await.unwrap().is_some());
                    // Directory counts only schedule this fixture's observation;
                    // they grant no source permission and never choose finality.
                    let count = std::fs::read_dir(&provider).unwrap().filter(|entry| {
                        entry.as_ref().unwrap().path().join("request.json").is_file()
                    }).count();
                    if count > control.gated_sources.load(Ordering::SeqCst) {
                        assert!((1..=2).contains(&count));
                        control.gated_sources.store(count, Ordering::SeqCst);
                        control.source_started.notify_one();
                        control.source_release.notified().await;
                    }
                    json!({"kind": "start_checked", "command_id": command, "tenant_id": tenant,
                        "recipient_role": role, "node_id": id, "lease_epoch": 7, "checked_at": server_now(),
                        "handle_authorization_id": AuthorizationRecordId::new(), "send_authorization_id": AuthorizationRecordId::new()})
                }
                MailboxWireOperation::Report { event_id, report }
                | MailboxWireOperation::ReportUncertain { event_id, report } => {
                    let disposition = if matches!(&request.as_parts().operation, MailboxWireOperation::Report { .. }) {
                        crate::MailboxReportDisposition::Ordinary
                    } else {
                        crate::MailboxReportDisposition::CompletionUncertain
                    };
                    let saved = journal.mailbox_report(command).await.unwrap().unwrap();
                    assert_eq!(saved.event_id, *event_id);
                    assert_eq!(saved.report, *report);
                    assert_eq!(saved.disposition, disposition);
                    if unknown {
                        assert!(matches!(report.outcome, reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }));
                        assert!(report.usage.is_none());
                    } else {
                        assert_eq!(disposition, crate::MailboxReportDisposition::Ordinary);
                        assert!(matches!(report.outcome, reasonbraid_core::MailboxOutcome::Answer { .. }));
                    }
                    control.reports.lock().unwrap().push(serde_json::to_value(&request.as_parts().operation).unwrap());
                    control.report_started.notify_one();
                    control.report_release.notified().await;
                    json!({"kind": "report_accepted", "event_id": event_id, "command_id": command,
                        "channel_version": 9, "accepted_lease_epoch": 7, "state": if unknown { "outcome_unknown" } else { "answered" },
                        "accepted_at": server_now(), "replayed": false})
                }
                _ => panic!("actual normal Worker must choose only its fixed native report"),
            };
            Json(json!({"channel_version": 9, "result": result}))
        }
    }));
    let poll_control = flow.clone();
    let router = router.route(
        "/v1/nodes/poll",
        post(move |Json(body): Json<Value>| {
            let control = poll_control.clone();
            async move {
                assert_eq!(body["fencing_token"], TOKEN);
                assert_eq!(body["lease_epoch"], 7);
                assert_eq!(body["after_cursor"], 0);
                control.polls.fetch_add(1, Ordering::SeqCst);
                Json(
                    json!({"channel_version": 9, "current_cursor": 0, "commands": [],
                "revocation_epochs": {}, "server_time": server_now()}),
                )
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    use reasonbraid_adapter::{
        AdapterCapabilities, CancellationStrength, FakeAdapter, PolicyInjectionMode,
        StatusLookupSpec,
    };
    let adapter = FakeAdapter::new(
        vec![],
        StatusLookupSpec::Unsupported,
        AdapterCapabilities {
            streaming: false,
            cancellation: CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: PolicyInjectionMode::None,
        },
    );
    let worker = crate::Worker::new_mailbox(
        node.clone(),
        adapter,
        crate::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(1),
            output_tokens: Some(1),
            wall_clock_seconds: Some(1),
        }),
        Duration::from_millis(10),
        crate::MailboxWorkerConfig::hold_file(&format!("{base}/worker.json")).unwrap(),
    );
    let mut observer = Box::pin(worker.tick());
    let mut observed_paths = BTreeSet::new();
    let mut deferred_report = None;
    let mut retained_failure = None;
    for sequence in 1..=2 {
        tokio::time::timeout(Duration::from_secs(35), async {
            tokio::select! {
                _=flow.source_started.notified()=>{},
                result=&mut observer=>panic!("normal Native source gate {sequence} required: {result:?}"),
            }
        }).await.unwrap();
        assert_eq!(flow.gated_sources.load(Ordering::SeqCst), sequence);
        if unknown && sequence == 2 {
            // A real current native gate denies continuation after the first
            // actual completed source; this test gate provides no outcome.
            *node.state.write().await = NodeState::Offline;
            flow.source_release.notify_one();
            let error = observer.await.unwrap_err();
            println!("unknown normal native returned error: {error:?}");
            let mut cause = std::error::Error::source(&error);
            while let Some(native) = cause {
                println!("unknown normal native error source: {native}");
                cause = native.source();
            }
            let first_cause = worker
                .mailbox_failure_for_test()
                .await
                .expect("retained native stop cause");
            println!("unknown normal native first cause: {first_cause:?}");
            let mut state_refused = matches!(&*first_cause, MailboxHostError::NotSchedulable);
            let mut cause = std::error::Error::source(first_cause.as_ref());
            while let Some(native) = cause {
                println!("unknown normal native first source: {native}");
                state_refused |= matches!(
                    native.downcast_ref::<MailboxHostError>(),
                    Some(MailboxHostError::NotSchedulable)
                );
                cause = native.source();
            }
            assert!(
                state_refused,
                "actual first native cause must be current-state refusal"
            );
            let actual_host = node.pending_mailbox_host(command).await.unwrap();
            println!(
                "unknown normal native actual cleanup phase: {:?}",
                actual_host.local_startup_cleanup_phase()
            );
            assert!(
                matches!(
                    error,
                    crate::WorkerError::Node(crate::NodeError::NotSchedulable)
                ),
                "actual native stop result: {error:?}"
            );
            assert!(error.calls_for_reconcile());
            assert_eq!(
                worker.mailbox_progress().await,
                Some(crate::MailboxWorkerProgress::ReportDeferred)
            );
            let cleanup_error = actual_host
                .finish_local_startup_cleanup()
                .await
                .unwrap_err();
            assert!(
                matches!(cleanup_error, MailboxHostError::Source(_)),
                "legacy cleanup retains native producer error: {cleanup_error:?}"
            );
            let first = reader.mailbox_report(command).await.unwrap().unwrap();
            assert!(matches!(
                first.report.outcome,
                reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
            ));
            assert!(first.report.usage.is_none());
            let checks = flow.checks.load(Ordering::SeqCst);
            let repeated = worker.tick().await.unwrap_err();
            assert!(repeated.calls_for_reconcile());
            assert_eq!(
                reader.mailbox_report(command).await.unwrap().unwrap(),
                first
            );
            assert_eq!(flow.checks.load(Ordering::SeqCst), checks);
            assert!(flow.reports.lock().unwrap().is_empty());
            assert!(Arc::ptr_eq(
                &worker.mailbox_failure_for_test().await.unwrap(),
                &first_cause
            ));
            retained_failure = Some(first_cause);
            deferred_report = Some(first);
            *node.state.write().await = NodeState::Schedulable;
            observer = Box::pin(worker.tick());
            break;
        }
        let paths: BTreeSet<_> = std::fs::read_dir(fixture.join("provider-attempts"))
            .unwrap()
            .map(|entry| entry.unwrap().path().join("request.json"))
            .collect();
        let added: Vec<_> = paths.difference(&observed_paths).collect();
        assert_eq!(added.len(), 1);
        let raw = std::fs::read(added[0]).unwrap();
        assert!(!raw.is_empty() && raw.len() <= crate::MAX_MAILBOX_SOURCE_REQUEST_BYTES);
        observed_paths = paths;
        tls.expect_ordered_request(sequence as u64, &raw);
        tls.arm_ordered(sequence as u64);
        flow.source_release.notify_one();
        tokio::select! {
            _=tls.post_arrived_ordered_async(sequence as u64)=>{},
            result=&mut observer=>panic!("actual TLS arrival {sequence} required: {result:?}"),
        }
        if sequence == 1 {
            drop(observer);
            assert_eq!(flow.keys.lock().unwrap().len(), 1);
            assert_eq!(flow.receipts.load(Ordering::SeqCst), 1);
            assert!(reader.mailbox_report(command).await.unwrap().is_none());
            tls.release_ordered_first();
            observer = Box::pin(worker.tick());
        }
    }
    let stopped = tls.finish().unwrap();
    assert_eq!(
        stopped["state"]["requests"].as_array().unwrap().len(),
        if unknown { 1 } else { 2 }
    );
    assert_eq!(stopped["state"]["threads_consumed"], true);
    assert_eq!(stopped["state"]["handler_errors"], 0);
    for row in stopped["state"]["requests"].as_array().unwrap() {
        for field in [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
            "body_matches",
            "history_matches",
        ] {
            assert_eq!(row[field], true, "actual TLS {field}");
        }
        assert_eq!(row["credential_in_body"], false);
    }
    tokio::time::timeout(Duration::from_secs(10), async {
        tokio::select! {
            _=flow.report_started.notified()=>{},
            result=&mut observer=>panic!("actual frozen report must wait for receipt: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    let saved = reader.mailbox_report(command).await.unwrap().unwrap();
    if let Some(first) = &deferred_report {
        assert_eq!(&saved, first);
    }
    if unknown {
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
        ));
        assert!(saved.report.usage.is_none());
    } else {
        assert!(
            matches!(&saved.report.outcome, reasonbraid_core::MailboxOutcome::Answer { body }
        if body.as_str() == format!("\r\n{}\t x\r\n", "\u{20ac}".repeat(21843)))
        );
        assert_eq!(
            saved.report.usage,
            Some(reasonbraid_core::MailboxUsage {
                calls: Some(2),
                input_tokens: Some(2),
                output_tokens: Some(2),
                wall_clock_seconds: None,
            })
        );
    }
    let root_ref = reasonbraid_core::MailboxMessageRef::new("native-normal-worker").unwrap();
    let root_before = reader
        .mailbox_local_root(tenant, role, &root_ref)
        .await
        .unwrap()
        .unwrap();
    if unknown {
        let original_hold = reader.mailbox_local_hold(command).await.unwrap().unwrap();
        assert_eq!(root_before.held, original_hold.held);
        assert_eq!(
            (
                root_before.charged.calls,
                root_before.charged.input_tokens,
                root_before.charged.output_tokens,
                root_before.charged.wall_clock_seconds
            ),
            (0, 0, 0, 0)
        );
        assert_eq!(root_before.slots, 1);
    } else {
        assert_eq!(root_before.held.calls, 0);
        assert_eq!(root_before.charged.calls, 2);
        assert_eq!(root_before.slots, 0);
    }
    let host = node.pending_mailbox_host(command).await.unwrap();
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    if unknown {
        assert_eq!(
            node.record_mailbox_host_unknown(&host).await.unwrap(),
            saved
        );
    }
    let (weak, mut arrived, release) = {
        let actual = node.pending_mailbox_original(command).unwrap();
        let (arrived, release) = actual.original.pause_controller_retirement_for_test();
        (Arc::downgrade(&actual.original), arrived, release)
    };
    flow.report_release.notify_one();
    let mut observer = Box::pin(worker.tick());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            result=&mut arrived=>result.unwrap(),
            result=&mut observer=>panic!("actual Native retirement must pause after commit: {result:?}"),
        }
    }).await.unwrap();
    drop(observer);
    assert_eq!(flow.keys.lock().unwrap().len(), 1);
    assert_eq!(flow.reports.lock().unwrap().len(), 1);
    assert!(release.send(()).is_ok());
    worker.tick().await.unwrap();
    assert_eq!(
        worker.mailbox_progress().await,
        Some(crate::MailboxWorkerProgress::Retired)
    );
    assert!(weak.upgrade().is_none());
    if let Some(first) = &retained_failure {
        assert!(Arc::ptr_eq(
            &worker.mailbox_failure_for_test().await.unwrap(),
            first
        ));
    }
    assert!(node.pending_mailbox_original(command).is_none());
    assert!(node.pending_mailbox_host(command).await.is_none());
    assert!(reader.mailbox_controller_claim().await.unwrap().is_none());
    assert_eq!(
        reader.mailbox_report(command).await.unwrap().unwrap(),
        saved
    );
    assert!(reader
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_some());
    assert_eq!(
        reader
            .mailbox_local_root(tenant, role, &root_ref)
            .await
            .unwrap()
            .unwrap(),
        root_before
    );
    worker.tick().await.unwrap();
    assert_eq!(
        worker.mailbox_progress().await,
        Some(crate::MailboxWorkerProgress::Metadata)
    );
    {
        let keys = flow.keys.lock().unwrap();
        assert_eq!(keys.len(), 2);
        assert_ne!(keys[0], keys[1]);
    }
    assert!(reader.mailbox_controller_claim().await.unwrap().is_none());
    assert_eq!(flow.reports.lock().unwrap().len(), 1);
    assert_eq!(flow.polls.load(Ordering::SeqCst), 2);
    assert!(reader.work_items().await.unwrap().is_empty());
    assert_eq!(
        std::fs::read_dir(fixture.join("runtime-attempts"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        std::fs::read_dir(fixture.join("provider-attempts"))
            .unwrap()
            .count(),
        2
    );
    if unknown {
        println!("normal unknown Native witness: actual first TLS Call completes and second Call current-state gate refuses; same original unknown report/usageNone/full holds/slot and root joins survive Offline repeated ticks/native first-report replay, accepted retirement/weak collection/fresh Empty, no producer or report retry replacement");
    } else {
        println!("normal known Native witness: actual two ordered TLS Calls/full65536 answer/private known report/root joins/once accounting; canceled source/report/postcommit tick observers resume same owners, one report acceptance/retirement/weak collection while Worker alive, fresh native Empty; no adapter fallback or owner from fixture DATA");
    }
    drop(worker);
    drop(host);
    drop(reader);
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
