//! Actual controller entrypoint with controlled HTTP replies; no producer starts.
use super::*;
use axum::{http::StatusCode, response::IntoResponse};

// Keep this loopback route inside the local compiler-enforced test boundary
// used by the source route census as well as its parent test module.
#[cfg(test)]
#[tokio::test]
async fn controller_claim_reuses_key_after_cancel_reopen_and_refuses_unknown_history() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "durable-claim").unwrap();
    let path = fixture.join("node.db");
    let policy_path = fixture.join("policy.json");
    let policy_name = policy_path
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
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
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let node = open(&path, &url, id).await;
    let reader = Journal::open_readonly(&path).await.unwrap();
    let mode = Arc::new(AtomicUsize::new(0));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let started = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let (control, requests, signal, resume, journal) = (
        mode.clone(),
        seen.clone(),
        started.clone(),
        release.clone(),
        reader.clone(),
    );
    let decided = UtcTimestamp::now();
    let app = Router::new().route("/v1/nodes/mailbox", post(move |request: Request| {
        let (control, requests, signal, resume, journal) = (control.clone(), requests.clone(), signal.clone(), resume.clone(), journal.clone());
        async move {
            let bytes = to_bytes(request.into_body(), crate::MAX_MAILBOX_WIRE_REQUEST_JSON_BYTES).await.unwrap();
            let request = MailboxWireRequest::from_json_slice(&bytes).unwrap();
            let operation = &request.as_parts().operation;
            if let MailboxWireOperation::Receipt { command_id } = operation {
                assert_eq!(*command_id, command);
                return Json(json!({"channel_version":9,"result":{"kind":"received","command_id":command,"exposed_at":T0,"received_at":T1,"replayed":false}})).into_response();
            }
            let MailboxWireOperation::Claim { request_id } = operation else { panic!("Claim required"); };
            let active = journal.mailbox_controller_claim().await.unwrap().unwrap();
            assert_eq!(*request_id, active.request_id); // durable before network
            assert_eq!(active.context.lease_epoch, 7);
            requests.lock().unwrap().push(*request_id);
            let result = match control.load(Ordering::SeqCst) {
                0 => {
                    signal.notify_one(); resume.notified().await;
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                },
                1 => json!({"kind":"empty","request_id":request_id,"authorization_id":auth,"decided_at":decided,"replayed":true}),
                2 => json!({"kind":"not_admitted","scanned":0}),
                3 => return Json(frame(*request_id, command, tenant, role, sender, auth)).into_response(),
                4 => json!({"kind":"empty","request_id":RequestId::new(),"authorization_id":auth,"decided_at":decided,"replayed":true}),
                _ => unreachable!(),
            };
            Json(json!({"channel_version":9,"result":result})).into_response()
        }
    }));
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    assert!(matches!(
        node.poll_mailbox_delivery(&policy_name).await.unwrap(),
        MailboxClaimProgress::Disabled
    ));
    assert!(reader.mailbox_controller_claim().await.unwrap().is_none());
    let bytes = serde_json::to_vec(&policy(tenant, role, sender)).unwrap();
    std::fs::write(&policy_path, bytes).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&policy_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    *node.state.write().await = NodeState::Offline;
    assert!(matches!(
        node.poll_mailbox_delivery(&policy_name).await.unwrap(),
        MailboxClaimProgress::Deferred
    ));
    assert!(reader.mailbox_controller_claim().await.unwrap().is_none());
    *node.state.write().await = NodeState::Schedulable;
    let (first_node, name) = (node.clone(), policy_name.clone());
    let first = tokio::spawn(async move { first_node.poll_mailbox_delivery(&name).await });
    tokio::time::timeout(Duration::from_secs(5), started.notified())
        .await
        .unwrap();
    let original = reader.mailbox_controller_claim().await.unwrap().unwrap();
    let (second_node, name) = (node.clone(), policy_name.clone());
    let (entered, observed) = tokio::sync::oneshot::channel();
    let mut second = tokio::spawn(async move {
        entered.send(()).unwrap();
        second_node.poll_mailbox_delivery(&name).await
    });
    observed.await.unwrap();
    assert!(tokio::time::timeout(Duration::from_millis(50), &mut second)
        .await
        .is_err());
    assert_eq!(seen.lock().unwrap().as_slice(), &[original.request_id]);
    second.abort();
    assert!(second.await.unwrap_err().is_cancelled());
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    release.notify_one();
    drop(node);
    let node = open(&path, &url, id).await;
    assert_eq!(
        reader.mailbox_controller_claim().await.unwrap().unwrap(),
        original
    );
    mode.store(4, Ordering::SeqCst);
    assert!(node.poll_mailbox_delivery(&policy_name).await.is_err());
    assert_eq!(
        reader.mailbox_controller_claim().await.unwrap().unwrap(),
        original
    );
    mode.store(1, Ordering::SeqCst);
    assert!(
        matches!(node.poll_mailbox_delivery(&policy_name).await.unwrap(), MailboxClaimProgress::Metadata(ref metadata) if matches!(metadata.result(), MailboxWireMetadataResult::Empty { request_id, .. } if *request_id == original.request_id))
    );
    assert!(reader.mailbox_controller_claim().await.unwrap().is_none());
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .all(|key| *key == original.request_id));
    mode.store(2, Ordering::SeqCst);
    node.poll_mailbox_delivery(&policy_name).await.unwrap();
    let next = reader.mailbox_controller_claim().await.unwrap().unwrap();
    assert_ne!(next.request_id, original.request_id);
    node.poll_mailbox_delivery(&policy_name).await.unwrap();
    assert_eq!(
        reader.mailbox_controller_claim().await.unwrap().unwrap(),
        next
    );
    let before = seen.lock().unwrap().len();
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 8);
    assert!(
        matches!(node.poll_mailbox_delivery(&policy_name).await.unwrap(), MailboxClaimProgress::RecoveryRequired(ref history) if **history == next)
    );
    assert_eq!(seen.lock().unwrap().len(), before);
    node.channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    mode.store(3, Ordering::SeqCst);
    assert!(matches!(
        node.poll_mailbox_delivery(&policy_name).await.unwrap(),
        MailboxClaimProgress::Original { .. }
    ));
    assert_eq!(
        reader
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap()
            .command_id,
        Some(command)
    );
    assert!(matches!(
        node.journal()
            .record_mailbox_controller_empty(
                next.request_id,
                auth,
                decided,
                false,
                UtcTimestamp::now(),
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let before = seen.lock().unwrap().len();
    assert!(matches!(
        node.poll_mailbox_delivery(&policy_name).await.unwrap(),
        MailboxClaimProgress::Original { .. }
    ));
    assert_eq!(seen.lock().unwrap().len(), before);
    drop(node);
    let node = open(&path, &url, id).await;
    assert!(
        matches!(node.poll_mailbox_delivery(&policy_name).await.unwrap(), MailboxClaimProgress::RecoveryRequired(ref history) if history.command_id == Some(command))
    );
    assert_eq!(seen.lock().unwrap().len(), before);
    drop(node);
    drop(reader);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
