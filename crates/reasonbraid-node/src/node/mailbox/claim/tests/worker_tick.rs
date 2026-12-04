//! Real normal Worker ticks retain the original mailbox across observer loss.
use super::*;
use crate::{MailboxHostError, MailboxWorkerConfig, MailboxWorkerProgress};
use axum::{http::StatusCode, response::IntoResponse};
use std::sync::atomic::AtomicBool;

#[derive(Default)]
struct Flow {
    mode: AtomicUsize,
    keys: Mutex<Vec<RequestId>>,
    receipts: AtomicUsize,
    reports: Mutex<Vec<Value>>,
    claim_started: tokio::sync::Notify,
    claim_release: tokio::sync::Notify,
    pause_report: AtomicBool,
    report_started: tokio::sync::Notify,
    report_release: tokio::sync::Notify,
}

// This local cfg also keeps loopback routing out of per-file product censuses.
#[cfg(test)]
#[tokio::test]
async fn normal_tick_retains_mailbox_serializes_cancellation_and_preserves_defaults() {
    use std::os::unix::fs::PermissionsExt;
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "normal-tick").unwrap();
    let path = fixture.join("node.db");
    let root = reasonbraid_core::repository_root().unwrap();
    let policy_path = fixture.join("policy.json");
    let settings_path = fixture.join("worker.json");
    let policy_name = policy_path.strip_prefix(&root).unwrap().to_str().unwrap();
    let settings_name = settings_path.strip_prefix(&root).unwrap().to_str().unwrap();
    let (tenant, role, sender, id, command, auth) = (
        TenantId::new(),
        AgentRoleId::new(),
        AgentRoleId::new(),
        NodeId::new(),
        MailboxCommandId::new(),
        AuthorizationRecordId::new(),
    );
    std::fs::write(
        &policy_path,
        serde_json::to_vec(&policy(tenant, role, sender)).unwrap(),
    )
    .unwrap();
    std::fs::set_permissions(&policy_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let settings = json!({
        "version": 1,
        "policy": policy_name,
        "startup_profile": "target/unopened-normal-tick/startup.json",
        "max_calls": 1,
        "call_maximum": {
            "calls": 1,
            "input_tokens": 1,
            "output_tokens": 1,
            "wall_clock_seconds": 1,
            "request_bytes": 1024,
            "response_bytes": 1024,
        },
    });
    std::fs::write(&settings_path, serde_json::to_vec(&settings).unwrap()).unwrap();
    std::fs::set_permissions(&settings_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let journal = Journal::open_readonly(&path).await.unwrap();
    let flow = Arc::new(Flow::default());
    let (control, reader, state) = (flow.clone(), journal.clone(), node.state.clone());
    let app = Router::new().route("/v1/nodes/mailbox", post(move |request: Request| {
        let (control, reader, state) = (control.clone(), reader.clone(), state.clone());
        async move {
            let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES)
                .await.unwrap();
            let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token, TOKEN);
            assert_eq!(request.as_parts().lease_epoch, 7);
            let result = match &request.as_parts().operation {
                MailboxWireOperation::Claim { request_id } => {
                    let active = reader.mailbox_controller_claim().await.unwrap().unwrap();
                    assert_eq!(active.request_id, *request_id);
                    assert!(active.command_id.is_none());
                    assert_eq!(active.context.node_id, request.as_parts().node_id);
                    control.keys.lock().unwrap().push(*request_id);
                    match control.mode.load(Ordering::SeqCst) {
                        0 => {
                            control.claim_started.notify_one();
                            control.claim_release.notified().await;
                            return StatusCode::SERVICE_UNAVAILABLE.into_response();
                        }
                        1 => return Json(frame(*request_id, command, tenant, role, sender, auth))
                            .into_response(),
                        2 => json!({
                            "kind": "empty",
                            "request_id": request_id,
                            "authorization_id": auth,
                            "decided_at": UtcTimestamp::now(),
                            "replayed": false,
                        }),
                        _ => unreachable!(),
                    }
                }
                MailboxWireOperation::Receipt { command_id } => {
                    assert_eq!(*command_id, command);
                    assert!(reader.mailbox_command(command).await.unwrap().is_some());
                    control.receipts.fetch_add(1, Ordering::SeqCst);
                    // Actual current state refuses preparation before any
                    // CheckStart, hold or producer; closure remains available.
                    *state.write().await = NodeState::Offline;
                    json!({
                        "kind": "received", "command_id": command,
                        "exposed_at": T0, "received_at": T1, "replayed": false,
                    })
                }
                MailboxWireOperation::Report { event_id, report } => {
                    let saved = reader.mailbox_report(command).await.unwrap().unwrap();
                    assert_eq!(report.command_id, command);
                    assert_eq!(*event_id, saved.event_id);
                    assert_eq!(*report, saved.report);
                    assert_eq!(saved.disposition, crate::MailboxReportDisposition::Ordinary);
                    assert!(matches!(report.outcome, reasonbraid_core::MailboxOutcome::KnownFailure {
                        reason: reasonbraid_core::MailboxFailureReason::LocalAdmissionRefused,
                    }));
                    assert_eq!(report.usage.as_ref().unwrap().calls, Some(0));
                    control.reports.lock().unwrap()
                        .push(serde_json::to_value(&request.as_parts().operation).unwrap());
                    if control.pause_report.load(Ordering::SeqCst) {
                        control.report_started.notify_one();
                        control.report_release.notified().await;
                    }
                    json!({
                        "kind": "report_accepted",
                        "event_id": event_id, "command_id": command,
                        "channel_version": 9, "accepted_lease_epoch": 7,
                        "state": "closed_no_reply", "accepted_at": UtcTimestamp::now(), "replayed": false,
                    })
                }
                _ => panic!("current Offline preparation must start no CheckStart or producer"),
            };
            Json(json!({"channel_version": 9, "result": result})).into_response()
        }
    }));
    let polls = Arc::new(AtomicUsize::new(0));
    let poll_counter = polls.clone();
    let fail_poll = Arc::new(AtomicBool::new(false));
    let poll_failure = fail_poll.clone();
    let app = app.route(
        "/v1/nodes/poll",
        post(move |Json(body): Json<Value>| {
            let (poll_counter, poll_failure) = (poll_counter.clone(), poll_failure.clone());
            async move {
                assert_eq!(body["fencing_token"], TOKEN);
                assert_eq!(body["lease_epoch"], 7);
                assert_eq!(body["after_cursor"], 0);
                poll_counter.fetch_add(1, Ordering::SeqCst);
                if poll_failure.load(Ordering::SeqCst) {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                }
                Json(json!({"channel_version":9,"current_cursor":0,"commands":[],
                "revocation_epochs":{},"server_time":UtcTimestamp::now()}))
                .into_response()
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    use reasonbraid_adapter::{
        AdapterCapabilities, CancellationStrength, FakeAdapter, PolicyInjectionMode,
        StatusLookupSpec,
    };
    let adapter = || {
        FakeAdapter::new(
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
        )
    };
    let local = || {
        crate::LocalBudget::new(reasonbraid_core::BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(1),
            output_tokens: Some(1),
            wall_clock_seconds: Some(1),
        })
    };
    let worker = crate::Worker::new_mailbox(
        node.clone(),
        adapter(),
        local(),
        Duration::from_secs(1),
        MailboxWorkerConfig::hold_file(settings_name).unwrap(),
    );
    assert!(worker.mailbox_progress().await.is_none());
    let mut observer = Box::pin(worker.tick());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=flow.claim_started.notified()=>{},
            result=&mut observer=>panic!("normal tick must pause in actual Claim: {result:?}"),
        }
    })
    .await
    .unwrap();
    let mut competing = Box::pin(worker.tick());
    tokio::select! {
        biased;
        result=&mut competing=>panic!("second mailbox tick must serialize: {result:?}"),
        _=std::future::ready(())=>{},
    }
    drop(competing);
    drop(observer);
    assert_eq!(flow.keys.lock().unwrap().len(), 1);
    assert_eq!(polls.load(Ordering::SeqCst), 0);
    let key = journal
        .mailbox_controller_claim()
        .await
        .unwrap()
        .unwrap()
        .request_id;
    flow.claim_release.notify_one();
    let error = worker.tick().await.unwrap_err();
    assert!(error.calls_for_reconcile());
    let crate::WorkerError::Mailbox(cause) = error else {
        panic!("native mailbox error")
    };
    assert!(matches!(&*cause, MailboxHostError::Claim(_)));
    assert!(std::error::Error::source(cause.as_ref()).is_some());
    flow.mode.store(1, Ordering::SeqCst);
    let error = worker.tick().await.unwrap_err();
    assert!(matches!(
        error,
        crate::WorkerError::Node(crate::NodeError::NotSchedulable)
    ));
    assert!(error.calls_for_reconcile());
    assert_eq!(
        worker.mailbox_progress().await,
        Some(MailboxWorkerProgress::ReportDeferred)
    );
    assert_eq!(flow.keys.lock().unwrap().as_slice(), &[key, key]);
    assert_eq!(flow.receipts.load(Ordering::SeqCst), 1);
    assert_eq!(polls.load(Ordering::SeqCst), 0);
    assert!(journal.mailbox_local_hold(command).await.unwrap().is_none());
    let saved = journal.mailbox_report(command).await.unwrap().unwrap();
    let (weak, mut arrived, release) = {
        let actual = node.pending_mailbox_original(command).unwrap();
        let (arrived, release) = actual.original.pause_controller_retirement_for_test();
        (Arc::downgrade(&actual.original), arrived, release)
    };
    *node.state.write().await = NodeState::Schedulable;
    flow.pause_report.store(true, Ordering::SeqCst);
    let mut observer = Box::pin(worker.tick());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=flow.report_started.notified()=>{},
            result=&mut observer=>panic!("normal tick must retain actual report: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert_eq!(
        worker.mailbox_progress().await,
        Some(MailboxWorkerProgress::ReportDeferred)
    );
    assert_eq!(flow.reports.lock().unwrap().len(), 1);
    flow.report_release.notify_one();
    let mut observer = Box::pin(worker.tick());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            result=&mut arrived=>result.unwrap(),
            result=&mut observer=>panic!("native retirement must pause after commit: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert_eq!(polls.load(Ordering::SeqCst), 0);
    assert_eq!(flow.keys.lock().unwrap().len(), 2);
    assert!(release.send(()).is_ok());
    fail_poll.store(true, Ordering::SeqCst);
    let error = worker.tick().await.unwrap_err();
    assert!(matches!(error, crate::WorkerError::Channel(_)) && error.calls_for_reconcile());
    assert_eq!(
        worker.mailbox_progress().await,
        Some(MailboxWorkerProgress::Retired)
    );
    assert!(weak.upgrade().is_none());
    assert!(node.pending_mailbox_original(command).is_none());
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    assert_eq!(
        journal.mailbox_report(command).await.unwrap().unwrap(),
        saved
    );
    assert!(journal
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_some());
    fail_poll.store(false, Ordering::SeqCst);
    flow.mode.store(2, Ordering::SeqCst);
    worker.tick().await.unwrap();
    assert_eq!(
        worker.mailbox_progress().await,
        Some(MailboxWorkerProgress::Metadata)
    );
    assert_eq!(flow.keys.lock().unwrap().len(), 3);
    assert_ne!(flow.keys.lock().unwrap()[2], key);
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    assert!(
        journal.work_items().await.unwrap().is_empty(),
        "mailbox Original never becomes adapter work"
    );
    let ordinary = crate::Worker::new(node.clone(), adapter(), local(), Duration::from_secs(1));
    ordinary.tick().await.unwrap();
    assert!(ordinary.mailbox_progress().await.is_none());
    assert_eq!(
        flow.keys.lock().unwrap().len(),
        3,
        "ordinary defaults start no mailbox poll"
    );
    assert_eq!(polls.load(Ordering::SeqCst), 3);
    let replacement = fixture.join("replacement.json");
    std::fs::copy(&settings_path, &replacement).unwrap();
    std::fs::set_permissions(&replacement, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::rename(replacement, &settings_path).unwrap();
    let error = worker.tick().await.unwrap_err();
    assert!(matches!(error, crate::WorkerError::Mailbox(_)) && !error.calls_for_reconcile());
    assert_eq!(flow.keys.lock().unwrap().len(), 3);
    for exchange in [
        crate::MailboxExchangeError::RequiresChannel9,
        crate::MailboxExchangeError::WrongChannel,
        crate::MailboxExchangeError::InvalidResponseHeaders,
    ] {
        assert!(
            !crate::WorkerError::Mailbox(Arc::new(MailboxHostError::Exchange(exchange)))
                .calls_for_reconcile()
        );
    }
    println!("normal Worker witness: serialized canceled Claim/report/postcommit ticks retain same native operations; actual transport reconcile/same key; current Offline refusal and fixed report defer; accepted retirement before ordinary poll failure and fresh Claim; defaults remain ordinary, equal-byte source replacement stops, no hold/CheckStart/VM");
    drop(ordinary);
    drop(worker);
    drop(journal);
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
