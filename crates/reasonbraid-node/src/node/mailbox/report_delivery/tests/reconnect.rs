//! Normal reconnect with controlled peer replies and synthetic journal origins.
//! No signed issuance, original producer or central settlement is qualified.
use super::*;
use std::time::Duration;

#[tokio::test]
async fn reconnect_replays_fixed_mailbox_outbox_before_schedulable_and_retains_canceled_intent() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-tests", "reconnect-outbox").unwrap();
    let path = fixture.join("node.db");
    let (url, state, server) = server().await;
    let node = open(&path, &url, NodeId::new(), 7).await;
    let writes = writer(&path).await;
    let mut items = Vec::new();
    for index in 0..18 {
        items.push(seed(&node, fixture.path(), &writes, index % 2 == 0, true).await);
    }
    items.sort_by_key(|item| item.saved.event_id.to_string());
    // Sixteen acknowledged markers make the first bounded page empty while a
    // continuation still exists. The actual reconciler must follow it.
    *node.state.write().await = NodeState::Schedulable;
    for item in &items[..16] {
        assert!(matches!(
            node.deliver_mailbox_report(item.saved.report.command_id)
                .await
                .unwrap(),
            MailboxReportDeliveryProgress::Recorded(_)
        ));
    }
    *node.state.write().await = NodeState::Offline;
    state.requests.lock().unwrap().clear();
    let page = node
        .journal()
        .pending_mailbox_reports(None, 16)
        .await
        .unwrap();
    assert!(page.reports.is_empty() && page.next_after.is_some());
    let command = items[16].saved.report.command_id;
    assert_eq!(
        node.deliver_mailbox_report(command).await.unwrap(),
        MailboxReportDeliveryProgress::Deferred
    );
    assert!(state.requests.lock().unwrap().is_empty());

    // The peer stores the original receipt but supplies a wrong event in this
    // response. Reconcile remains Offline with the exact report still pending.
    state.fault.store(1, Ordering::SeqCst);
    let refused = node.reconcile().await;
    assert!(
        matches!(refused, Err(crate::NodeError::MailboxReports(ref error))
        if matches!(&**error, MailboxReportDeliveryError::Channel(_)))
    );
    assert_eq!(node.state().await, NodeState::Offline);
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    assert_eq!(state.requests.lock().unwrap().len(), 1);

    state.fault.store(0, Ordering::SeqCst);
    state.pause.store(true, Ordering::SeqCst);
    let first_node = node.clone();
    let first = tokio::spawn(async move { first_node.reconcile().await });
    tokio::time::timeout(Duration::from_secs(5), state.started.notified())
        .await
        .unwrap();
    assert_eq!(node.state().await, NodeState::Reconciling);
    assert!(!node.is_schedulable().await);
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    // A queued clone cannot rotate the lease underneath this reconciliation.
    let second_node = node.clone();
    let (entered, observed) = tokio::sync::oneshot::channel();
    let mut second = tokio::spawn(async move {
        entered.send(()).unwrap();
        second_node.reconcile().await
    });
    observed.await.unwrap();
    assert!(tokio::time::timeout(Duration::from_millis(50), &mut second)
        .await
        .is_err());
    assert_eq!(state.handshakes.load(Ordering::SeqCst), 2);
    second.abort();
    assert!(second.await.unwrap_err().is_cancelled());
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    assert!(!node.is_schedulable().await);
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    state.pause.store(false, Ordering::SeqCst);
    state.release.notify_one();

    node.reconcile().await.unwrap();
    assert_eq!(node.state().await, NodeState::Schedulable);
    assert_eq!(state.handshakes.load(Ordering::SeqCst), 3);
    let acceptance = node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(acceptance.acceptance.accepted_lease_epoch, 8);
    let requests = state.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 4);
    for item in &items {
        unchanged(&node, item).await;
        assert!(node
            .journal()
            .mailbox_report_acceptance(item.saved.report.command_id)
            .await
            .unwrap()
            .is_some());
    }
    let original = requests[0]["operation"].clone();
    for retry in &requests[..3] {
        assert_eq!(retry["operation"], original);
        assert_eq!(retry["channel_version"], 9);
    }
    assert_eq!(requests[0]["lease_epoch"], 8);
    assert_eq!(requests[1]["lease_epoch"], 9);
    assert_eq!(requests[2]["lease_epoch"], 10);
    // A following reconnect starts a fresh bounded scan; acknowledged markers
    // create neither another report exchange nor a producer from journal DATA.
    node.reconcile().await.unwrap();
    assert_eq!(state.requests.lock().unwrap().len(), 4);
    assert_eq!(
        node.journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .unwrap(),
        acceptance
    );
    for item in &items {
        unchanged(&node, item).await;
    }
    writes.close().await;
    drop(node);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
    drop(fixture);
}
