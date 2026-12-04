//! Real public sequential controller: native poll/closure/report/retirement.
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
async fn worker_controller_retains_observers_retires_and_reenters_durable_poll_gates() {
    use std::os::unix::fs::PermissionsExt;
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "worker-flow").unwrap();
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
    std::fs::write(&settings_path,serde_json::to_vec(&json!({
        "version":1,"policy":policy_name,"startup_profile":"target/unopened-worker-flow/startup.json",
        "max_calls":1,"call_maximum":{"calls":1,"input_tokens":1,"output_tokens":1,
        "wall_clock_seconds":1,"request_bytes":1024,"response_bytes":1024}
    })).unwrap()).unwrap();
    std::fs::set_permissions(&settings_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let journal = Journal::open_readonly(&path).await.unwrap();
    let flow = Arc::new(Flow::default());
    let (control, reader, state) = (flow.clone(), journal.clone(), node.state.clone());
    let app=Router::new().route("/v1/nodes/mailbox",post(move |request:Request| {
        let (control,reader,state)=(control.clone(),reader.clone(),state.clone());
        async move {
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request=MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);assert_eq!(request.as_parts().lease_epoch,7);
            let result=match &request.as_parts().operation {
                MailboxWireOperation::Claim {request_id}=>{
                    let active=reader.mailbox_controller_claim().await.unwrap().unwrap();
                    assert_eq!(active.request_id,*request_id);assert!(active.command_id.is_none());
                    assert_eq!(active.context.node_id,request.as_parts().node_id);
                    control.keys.lock().unwrap().push(*request_id);
                    match control.mode.load(Ordering::SeqCst) {
                        0=>{control.claim_started.notify_one();control.claim_release.notified().await;return StatusCode::SERVICE_UNAVAILABLE.into_response();},
                        1=>return Json(frame(*request_id,command,tenant,role,sender,auth)).into_response(),
                        2=>json!({"kind":"empty","request_id":request_id,"authorization_id":auth,"decided_at":UtcTimestamp::now(),"replayed":false}),
                        3=>json!({"kind":"not_admitted","scanned":0}),
                        _=>unreachable!(),
                    }
                }
                MailboxWireOperation::Receipt {command_id}=>{
                    assert_eq!(*command_id,command);assert!(reader.mailbox_command(command).await.unwrap().is_some());
                    control.receipts.fetch_add(1,Ordering::SeqCst);
                    // Current real state makes preparation refuse, before any
                    // budget/startup/producer. Closure remains available Offline.
                    *state.write().await=NodeState::Offline;
                    json!({"kind":"received","command_id":command,"exposed_at":T0,"received_at":T1,"replayed":false})
                }
                MailboxWireOperation::Report {event_id,report}=>{
                    let saved=reader.mailbox_report(command).await.unwrap().unwrap();
                    assert_eq!(report.command_id,command);assert_eq!(*event_id,saved.event_id);assert_eq!(*report,saved.report);
                    assert_eq!(saved.disposition,crate::MailboxReportDisposition::Ordinary);
                    assert!(matches!(report.outcome,reasonbraid_core::MailboxOutcome::KnownFailure {reason:reasonbraid_core::MailboxFailureReason::LocalAdmissionRefused}));
                    assert_eq!(report.usage.as_ref().unwrap().calls,Some(0));
                    control.reports.lock().unwrap().push(serde_json::to_value(&request.as_parts().operation).unwrap());
                    let accepted=json!({"kind":"report_accepted","event_id":event_id,"command_id":command,
                        "channel_version":9,"accepted_lease_epoch":7,"state":"closed_no_reply","accepted_at":UtcTimestamp::now(),"replayed":false});
                    if control.pause_report.load(Ordering::SeqCst) {control.report_started.notify_one();control.report_release.notified().await;}
                    accepted
                }
                _=>panic!("current Offline preparation must start no CheckStart or producer"),
            };
            Json(json!({"channel_version":9,"result":result})).into_response()
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut worker =
        node.mailbox_worker_controller(MailboxWorkerConfig::hold_file(settings_name).unwrap());
    assert!(worker.progress().is_none() && worker.failure().is_none() && worker.cycle().is_none());
    let mut observer = Box::pin(worker.advance());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=flow.claim_started.notified()=>{},
            result=&mut observer=>panic!("actual Claim must pause: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert!(worker.poll_controller().result().is_none());
    let key = journal
        .mailbox_controller_claim()
        .await
        .unwrap()
        .unwrap()
        .request_id;
    assert_eq!(flow.keys.lock().unwrap().as_slice(), &[key]);
    flow.claim_release.notify_one();
    assert!(matches!(
        worker.advance().await,
        Err(MailboxHostError::Claim(_))
    ));
    let first_error = worker.failure().unwrap() as *const _ as usize;
    assert!(std::error::Error::source(worker.last_error().unwrap()).is_some());
    flow.mode.store(1, Ordering::SeqCst);
    assert_eq!(
        worker.advance().await.unwrap(),
        MailboxWorkerProgress::ReportDeferred
    );
    assert_eq!(worker.failure().unwrap() as *const _ as usize, first_error);
    assert!(worker.last_error().is_none());
    assert_eq!(flow.keys.lock().unwrap().as_slice(), &[key, key]);
    assert_eq!(flow.receipts.load(Ordering::SeqCst), 1);
    let saved = worker.cycle().unwrap().result().unwrap().clone();
    assert!(
        matches!(worker.cycle().unwrap().setup_failure(),Some(MailboxHostError::Preparation(error)) if matches!(**error,crate::MailboxPreparationError::NotSchedulable))
    );
    assert!(journal.mailbox_local_hold(command).await.unwrap().is_none());
    assert!(journal
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    let reopened = open(&path, &url, id).await;
    let mut recovery =
        reopened.mailbox_worker_controller(MailboxWorkerConfig::hold_file(settings_name).unwrap());
    assert_eq!(
        recovery.advance().await.unwrap(),
        MailboxWorkerProgress::RecoveryRequired
    );
    assert_eq!(
        recovery.advance().await.unwrap(),
        MailboxWorkerProgress::RecoveryRequired
    );
    assert!(recovery.cycle().is_none());
    assert_eq!(
        recovery.poll_controller().recovery().unwrap().command_id,
        Some(command)
    );
    assert_eq!(flow.keys.lock().unwrap().len(), 2);
    let (weak, mut arrived, release) = {
        let actual = node.pending_mailbox_original(command).unwrap();
        let (arrived, release) = actual.original.pause_controller_retirement_for_test();
        (Arc::downgrade(&actual.original), arrived, release)
    };
    *node.state.write().await = NodeState::Schedulable;
    flow.pause_report.store(true, Ordering::SeqCst);
    let mut observer = Box::pin(worker.advance());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=flow.report_started.notified()=>{},
            result=&mut observer=>panic!("original report must pause: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert_eq!(
        worker.progress(),
        Some(MailboxWorkerProgress::ReportDeferred)
    );
    assert!(worker.last_retired_report().is_none());
    assert_eq!(flow.reports.lock().unwrap().len(), 1);
    flow.pause_report.store(false, Ordering::SeqCst);
    flow.report_release.notify_one();
    let mut observer = Box::pin(worker.advance());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            result=&mut arrived=>result.unwrap(),
            result=&mut observer=>panic!("actual retirement must pause after commit: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert!(weak.upgrade().is_some());
    assert!(worker.last_retired_report().is_none());
    assert_eq!(flow.keys.lock().unwrap().len(), 2);
    assert!(
        release.send(()).is_ok(),
        "advance observer loss retains original commit future"
    );
    assert_eq!(
        worker.advance().await.unwrap(),
        MailboxWorkerProgress::Retired
    );
    assert!(weak.upgrade().is_none());
    assert!(node.pending_mailbox_original(command).is_none());
    assert_eq!(worker.last_retired_report(), Some(&saved));
    assert!(
        matches!(worker.last_retired_cause(),Some(MailboxHostError::Preparation(error)) if matches!(**error,crate::MailboxPreparationError::NotSchedulable))
    );
    assert_eq!(worker.failure().unwrap() as *const _ as usize, first_error);
    assert_eq!(flow.reports.lock().unwrap().len(), 1);
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    flow.mode.store(2, Ordering::SeqCst);
    assert_eq!(
        worker.advance().await.unwrap(),
        MailboxWorkerProgress::Metadata
    );
    let empty_key = flow.keys.lock().unwrap()[2];
    assert_ne!(empty_key, key);
    assert!(
        matches!(worker.poll_controller().metadata().unwrap().result(),MailboxWireMetadataResult::Empty {request_id,..} if *request_id==empty_key)
    );
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    flow.mode.store(3, Ordering::SeqCst);
    assert_eq!(
        worker.advance().await.unwrap(),
        MailboxWorkerProgress::Metadata
    );
    let not_admitted = journal.mailbox_controller_claim().await.unwrap().unwrap();
    assert_ne!(not_admitted.request_id, empty_key);
    assert_eq!(
        worker.advance().await.unwrap(),
        MailboxWorkerProgress::Metadata
    );
    assert_eq!(
        journal.mailbox_controller_claim().await.unwrap().unwrap(),
        not_admitted
    );
    {
        let keys = flow.keys.lock().unwrap();
        assert_eq!(keys.len(), 5);
        assert_eq!(keys[3], keys[4]);
    }
    assert_eq!(worker.last_retired_report(), Some(&saved));
    assert_eq!(worker.failure().unwrap() as *const _ as usize, first_error);
    assert_eq!(flow.receipts.load(Ordering::SeqCst), 1);
    assert_eq!(flow.reports.lock().unwrap().len(), 1);
    assert!(journal.mailbox_local_hold(command).await.unwrap().is_none());
    println!("retained worker progression witness: canceled actual Claim/503 first cause/same durable key, Offline actual original closure/report deferral, fresh-Node recovery DATA, retained canceled report/postcommit observations, one accepted retirement/weak collection, next Empty then repeated same-key non-admission, bounded report/cause/status; no CheckStart/producer/VM or authority from cached DATA");
    drop(recovery);
    drop(reopened);
    drop(worker);
    drop(journal);
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
