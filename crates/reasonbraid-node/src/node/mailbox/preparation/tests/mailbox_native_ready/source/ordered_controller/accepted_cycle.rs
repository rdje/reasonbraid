//! Original Native owner + strict outbox acceptance + actual final retirement.
use super::*;

// Borrow only remaining fixture fields: startup consumed its actual intent.
pub(super) struct Acceptance<'a> {
    pub node: &'a Node,
    pub foreign: &'a Node,
    pub writer: &'a sqlx::SqlitePool,
    pub fixture: &'a reasonbraid_core::fixture::Fixture,
    pub outbox: &'a composed_start::ReportOutbox,
}

pub(super) async fn run(
    control: Acceptance<'_>,
    host: &crate::MailboxHostAttachment,
    saved: &crate::MailboxSavedReport,
    unknown: bool,
) {
    let node = control.node;
    let command = saved.report.command_id;
    let request = host.original_data().request_id();
    let original = host.original_data().command().as_parts();
    let input = original.input.as_parts();
    let root = node
        .journal()
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &original.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    let hold = node
        .journal()
        .mailbox_local_hold(command)
        .await
        .unwrap()
        .unwrap();
    let attempt = node
        .journal()
        .mailbox_attempt(command)
        .await
        .unwrap()
        .unwrap();
    let weak = {
        let alias = node.pending_mailbox_original(command).unwrap();
        Arc::downgrade(&alias.original)
    };
    assert_eq!(
        node.journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap()
            .request_id,
        request
    );
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    assert!(matches!(
        control.foreign.retire_mailbox_controller(host).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(matches!(
        node.retire_mailbox_controller(host).await,
        Err(MailboxHostError::ReportAcceptanceIncomplete)
    ));
    let receipt = control
        .outbox
        .accept_for_retirement(node, control.writer, saved, unknown)
        .await;
    let (mut arrived, release) = host.pause_controller_retirement_after_commit_for_test();
    let mut observer = Box::pin(node.retire_mailbox_controller(host));
    tokio::time::timeout(Duration::from_secs(5),async {
        tokio::select! {
            result=&mut arrived=>result.unwrap(),
            result=&mut observer=>panic!("actual Native retirement must pause after commit: {result:?}"),
        }
    }).await.unwrap();
    assert!(node
        .journal()
        .mailbox_controller_claim()
        .await
        .unwrap()
        .is_none());
    assert!(node.pending_mailbox_original(command).is_some());
    drop(observer);
    assert!(release.send(()).is_err());
    assert!(matches!(
        node.poll_mailbox_delivery("target/unopened-native-retirement/policy.json")
            .await
            .unwrap(),
        MailboxClaimProgress::Deferred
    ));
    assert!(node.pending_mailbox_original(command).is_none());
    assert!(node.pending_mailbox_host(command).await.is_none());
    assert!(
        weak.upgrade().is_none(),
        "actual Original collected, closed physical controllers have no backreference cycle"
    );
    let first: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(control.writer)
    .await
    .unwrap();
    assert_eq!(first.0, saved.event_id.to_string());
    assert_eq!(
        node.retire_mailbox_controller(host).await.unwrap(),
        crate::MailboxRecorded::Existing
    );
    assert_eq!(
        node.deliver_mailbox_report(command).await.unwrap(),
        crate::MailboxReportDeliveryProgress::Recorded(receipt.clone())
    );
    let context = node
        .journal()
        .mailbox_claim(request)
        .await
        .unwrap()
        .unwrap()
        .context;
    let next = node
        .journal()
        .prepare_mailbox_controller_claim(RequestId::new(), &context, server_now().into())
        .await
        .unwrap();
    assert_ne!(next.request_id, request);
    assert_eq!(
        node.retire_mailbox_controller(host).await.unwrap(),
        crate::MailboxRecorded::Existing
    );
    assert_eq!(
        node.journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap(),
        next
    );
    let after: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(control.writer)
    .await
    .unwrap();
    assert_eq!(first, after);
    assert_eq!(
        node.journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .as_ref(),
        Some(saved)
    );
    assert_eq!(
        node.journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(
        node.journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .unwrap(),
        attempt
    );
    assert_eq!(
        node.journal()
            .mailbox_local_hold(command)
            .await
            .unwrap()
            .unwrap(),
        hold
    );
    assert_eq!(
        node.journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &original.root.root_message_id
            )
            .await
            .unwrap()
            .unwrap(),
        root
    );
    let settlements: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(control.writer)
            .await
            .unwrap();
    assert_eq!(settlements, i64::from(!unknown));
    let reopened = Node::open(
        control.fixture.join("node.db"),
        "http://127.0.0.1:1",
        context.node_id,
        vec![1, 2],
        rcgen::KeyPair::generate().unwrap(),
    )
    .await
    .unwrap();
    for runtime in [node, &reopened] {
        assert!(runtime.pending_mailbox_original(command).is_none());
        assert!(runtime.pending_mailbox_host(command).await.is_none());
        let MailboxClaimProgress::RecoveryRequired(history) = runtime
            .claim_mailbox_delivery(request, "target/unopened-native-history/policy.json")
            .await
            .unwrap()
        else {
            panic!("retired Native history must not reconstruct custody");
        };
        assert_eq!(history.command_id, Some(command));
        assert_eq!(history.request_id, request);
    }
    let page = node
        .deliver_pending_mailbox_reports(None, 16)
        .await
        .unwrap();
    assert!(page.recorded.is_empty() && page.deferred.is_empty());
    println!("Native accepted retirement witness: unknown={unknown}, actual retained two-Call first report/native joins/strict HTTP/canceled exchange/acceptance SQL rollback/same-id retry/first receipt, real commit loss/Offline poll reconciliation/weak collection/read-only replay/newer cycle/reopen DATA; original accounting unchanged, synthetic loopback only");
}
