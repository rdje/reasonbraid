//! Actual retained poll/receive/receipt/cycle custody; no producer is started.
use super::*;
use crate::{MailboxCyclePhase, MailboxHostError, MailboxPollProgress, MailboxWorkerConfig};
use std::sync::atomic::AtomicBool;

#[cfg(test)]
#[tokio::test]
async fn retained_poll_keeps_actual_handoff_source_refusal_and_recovery() {
    for (empty, replace) in [(false, false), (false, true), (true, false)] {
        exercise(empty, replace).await;
    }
}

// Keep the loopback route inside the local test scope used by route censuses.
#[cfg(test)]
async fn exercise(empty: bool, replace: bool) {
    use std::os::unix::fs::PermissionsExt;
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "poll-custody").unwrap();
    let path = fixture.join("node.db");
    let root = reasonbraid_core::repository_root().unwrap();
    let policy_path = fixture.join("policy.json");
    let settings_path = fixture.join("worker.json");
    let policy_name = policy_path
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let settings_name = settings_path
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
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
    let settings = serde_json::to_vec(&json!({
        "version":1,"policy":policy_name,"startup_profile":"target/unopened-poll/startup.json",
        "max_calls":1,"call_maximum":{"calls":1,"input_tokens":1,"output_tokens":1,
        "wall_clock_seconds":1,"request_bytes":1024,"response_bytes":1024}
    }))
    .unwrap();
    std::fs::write(&settings_path, &settings).unwrap();
    std::fs::set_permissions(&settings_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let journal = Journal::open_readonly(&path).await.unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let receipts = Arc::new(AtomicUsize::new(0));
    let paused = Arc::new(AtomicBool::new(true));
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (requests, received, wait, signal, resume, reader) = (
        seen.clone(),
        receipts.clone(),
        paused.clone(),
        started.clone(),
        release.clone(),
        journal.clone(),
    );
    let app=Router::new().route("/v1/nodes/mailbox",post(move |request:Request| {
        let (requests,received,wait,signal,resume,reader)=(requests.clone(),received.clone(),wait.clone(),signal.clone(),resume.clone(),reader.clone());
        async move {
            let bytes=to_bytes(request.into_body(),crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request=MailboxWireRequest::from_json_slice(&bytes).unwrap();
            assert_eq!(request.as_parts().fencing_token,TOKEN);assert_eq!(request.as_parts().lease_epoch,7);
            let result=match request.as_parts().operation {
                MailboxWireOperation::Claim {request_id}=>{
                    let active=reader.mailbox_controller_claim().await.unwrap().unwrap();
                    assert_eq!(active.request_id,request_id);assert_eq!(active.context.node_id,request.as_parts().node_id);
                    assert!(active.command_id.is_none());requests.lock().unwrap().push(request_id);
                    if wait.load(Ordering::SeqCst) {signal.notify_one();resume.notified().await;}
                    if empty {json!({"channel_version":9,"result":{"kind":"empty","request_id":request_id,"authorization_id":auth,"decided_at":UtcTimestamp::now(),"replayed":false}})}
                    else {frame(request_id,command,tenant,role,sender,auth)}
                }
                MailboxWireOperation::Receipt {command_id}=>{
                    assert!(!empty);assert_eq!(command_id,command);
                    assert!(reader.mailbox_command(command).await.unwrap().is_some());
                    received.fetch_add(1,Ordering::SeqCst);
                    json!({"channel_version":9,"result":{"kind":"received","command_id":command,"exposed_at":T0,"received_at":T1,"replayed":false}})
                }
                _=>panic!("poll/controller handoff starts no producer or report transport"),
            };Json(result)
        }
    }));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut poll =
        node.mailbox_poll_controller(MailboxWorkerConfig::hold_file(&settings_name).unwrap());
    assert!(poll.result().is_none() && poll.cycle().is_none());
    let mut observer = Box::pin(poll.poll());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=started.notified()=>{},
            result=&mut observer=>panic!("actual poll must pause at original HTTP: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert!(poll.result().is_none() && poll.cycle().is_none());
    let active = journal.mailbox_controller_claim().await.unwrap().unwrap();
    assert_eq!(seen.lock().unwrap().as_slice(), &[active.request_id]);
    if replace {
        let replacement = fixture.join("replacement.json");
        std::fs::write(&replacement, &settings).unwrap();
        std::fs::set_permissions(&replacement, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::rename(replacement, &settings_path).unwrap();
    }
    paused.store(false, Ordering::SeqCst);
    release.notify_one();
    let progress = poll.poll().await.unwrap();
    assert_eq!(poll.poll().await.unwrap(), progress);
    assert_eq!(seen.lock().unwrap().as_slice(), &[active.request_id]);
    if empty {
        assert_eq!(progress, MailboxPollProgress::Metadata);
        assert!(
            matches!(poll.metadata().unwrap().result(),MailboxWireMetadataResult::Empty {request_id,..} if *request_id==active.request_id)
        );
        let first = poll.metadata().unwrap() as *const _ as usize;
        assert!(
            poll.cycle().is_none() && poll.recovery().is_none() && poll.delivery_result().is_none()
        );
        assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
        assert_eq!(receipts.load(Ordering::SeqCst), 0);
        let mut next =
            node.mailbox_poll_controller(MailboxWorkerConfig::hold_file(&settings_name).unwrap());
        assert_eq!(next.poll().await.unwrap(), MailboxPollProgress::Metadata);
        {
            let keys = seen.lock().unwrap();
            assert_eq!(keys.len(), 2);
            assert_ne!(keys[0], keys[1]);
        }
        assert_eq!(poll.poll().await.unwrap(), progress);
        assert_eq!(poll.metadata().unwrap() as *const _ as usize, first);
    } else {
        assert_eq!(progress, MailboxPollProgress::Cycle);
        assert_eq!(receipts.load(Ordering::SeqCst), 1);
        assert!(matches!(
            poll.delivery_result(),
            Some(crate::MailboxDeliveryProgress::Recorded(_))
        ));
        assert!(
            poll.metadata().is_none()
                && poll.recovery().is_none()
                && poll.rejected_original().is_none()
        );
        let cycle = poll.cycle().unwrap();
        assert_eq!(cycle.request_id(), active.request_id);
        assert_eq!(cycle.command_id(), command);
        assert_eq!(
            cycle.phase(),
            if replace {
                MailboxCyclePhase::Refused
            } else {
                MailboxCyclePhase::Preparing
            }
        );
        if replace {
            assert!(matches!(
                cycle.setup_failure(),
                Some(MailboxHostError::Source(_))
            ));
        }
        assert!(journal.mailbox_attempt(command).await.unwrap().is_none());
        let actual = node.pending_mailbox_original(command).unwrap();
        let mut duplicate =
            node.mailbox_poll_controller(MailboxWorkerConfig::hold_file(&settings_name).unwrap());
        assert!(matches!(
            duplicate.poll().await,
            Err(MailboxHostError::CycleControllerClaimed)
        ));
        let first = duplicate.result().unwrap().unwrap_err() as *const _ as usize;
        assert!(Arc::ptr_eq(
            &duplicate.rejected_original().unwrap().original,
            &actual.original
        ));
        assert_eq!(
            duplicate.poll().await.unwrap_err() as *const _ as usize,
            first
        );
        let reopened = open(&path, &url, id).await;
        let mut recovery = reopened
            .mailbox_poll_controller(MailboxWorkerConfig::hold_file(&settings_name).unwrap());
        assert_eq!(
            recovery.poll().await.unwrap(),
            MailboxPollProgress::RecoveryRequired
        );
        assert_eq!(recovery.recovery().unwrap().command_id, Some(command));
        assert!(recovery.cycle().is_none() && recovery.rejected_original().is_none());
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(receipts.load(Ordering::SeqCst), 1);
        let cycle = poll.cycle_mut().unwrap();
        if !replace {
            assert!(cycle.stop_preparation());
        }
        let first = cycle.setup_failure().unwrap() as *const _ as usize;
        let saved = cycle.progress().await.unwrap().clone();
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::KnownFailure { .. }
        ));
        assert_eq!(saved.report.usage.as_ref().unwrap().calls, Some(0));
        assert_eq!(cycle.setup_failure().unwrap() as *const _ as usize, first);
        assert!(cycle.closed_original().is_some());
        assert!(journal.mailbox_local_hold(command).await.unwrap().is_none());
        assert!(node.pending_mailbox_host(command).await.is_none());
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(receipts.load(Ordering::SeqCst), 1);
    }
    println!("retained poll witness: empty={empty}, equal-byte settings replacement={replace}, same pending HTTP/first result, durable key before network/full body before one receipt, actual cycle or metadata DATA, duplicate input retained/reopen recovery never constructs owner; no producer/CheckStart and source refusal closes only actual original");
    drop(poll);
    drop(journal);
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
