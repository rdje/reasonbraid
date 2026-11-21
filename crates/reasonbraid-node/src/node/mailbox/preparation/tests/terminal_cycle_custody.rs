//! Actual original/cleanup custody with controlled acceptance DATA; no Native.
use super::*;

#[cfg(test)]
pub(super) async fn assert_retirement(
    node: &Node,
    host: &crate::MailboxHostAttachment,
    writer: &sqlx::SqlitePool,
) {
    let saved = node.record_mailbox_host_unknown(host).await.unwrap();
    let command = saved.report.command_id;
    let request = host.original_data().request_id();
    let parts = host.original_data().command().as_parts();
    let input = parts.input.as_parts();
    let root = node
        .journal()
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &parts.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        node.retire_mailbox_controller(host).await,
        Err(MailboxHostError::ReportAcceptanceIncomplete)
    ));
    // Explicit fixture DATA for storage transitions. Actual channel acceptance
    // and Native cleanup integration are separate in retirement child2.
    node.journal()
        .record_mailbox_report_acceptance(
            &crate::MailboxReportAcceptance {
                event_id: saved.event_id,
                command_id: command,
                channel_version: 9,
                accepted_lease_epoch: 7,
                state: crate::MailboxReportAcceptanceState::OutcomeUnknown,
                accepted_at: server_now(),
            },
            server_now(),
        )
        .await
        .unwrap();
    *node.state.write().await = NodeState::Offline;
    sqlx::query("CREATE TRIGGER terminal_retirement_fault BEFORE INSERT ON mailbox_controller_retirements BEGIN SELECT RAISE(ABORT, 'controlled terminal retirement failure'); END")
        .execute(writer).await.unwrap();
    assert!(matches!(node.retire_mailbox_controller(host).await,
        Err(MailboxHostError::Journal(error)) if matches!(*error, crate::MailboxJournalError::Storage(_))));
    sqlx::query("DROP TRIGGER terminal_retirement_fault")
        .execute(writer)
        .await
        .unwrap();
    assert_eq!(
        node.journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .unwrap()
            .request_id,
        request
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_controller_retirements")
        .fetch_one(writer)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(node.retire_mailbox_controller(host));
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    block.rollback().await.unwrap();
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
        node.retire_mailbox_controller(host).await.unwrap(),
        crate::MailboxRecorded::New
    );
    assert!(node
        .journal()
        .mailbox_controller_claim()
        .await
        .unwrap()
        .is_none());
    let first: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(writer)
    .await
    .unwrap();
    assert_eq!(first.0, saved.event_id.to_string());
    assert_eq!(
        node.retire_mailbox_controller(host).await.unwrap(),
        crate::MailboxRecorded::Existing
    );
    assert!(
        host.is_retained_by(node),
        "runtime eviction remains retirement child2"
    );
    assert!(sqlx::query(
        "UPDATE mailbox_controller_retirements SET retired_at=retired_at WHERE request_id=?"
    )
    .bind(request.to_string())
    .execute(writer)
    .await
    .is_err());
    assert!(
        sqlx::query("DELETE FROM mailbox_controller_retirements WHERE request_id=?")
            .bind(request.to_string())
            .execute(writer)
            .await
            .is_err()
    );
    let context = node
        .journal()
        .mailbox_command(command)
        .await
        .unwrap()
        .unwrap()
        .claim
        .context;
    let next = node
        .journal()
        .prepare_mailbox_controller_claim(RequestId::new(), &context, server_now())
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
    .fetch_one(writer)
    .await
    .unwrap();
    assert_eq!(first, after);
    assert_eq!(
        node.journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .unwrap(),
        saved
    );
    assert_eq!(
        node.journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &parts.root.root_message_id
            )
            .await
            .unwrap()
            .unwrap(),
        root
    );
    let settlements: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements")
        .fetch_one(writer)
        .await
        .unwrap();
    assert_eq!(settlements, 0);
    println!("controller terminal storage witness: actual same-Node recorded first unknown/joined original required, controlled acceptance DATA, SQLite abort/cancellation preserve original cycle, exact immutable repeat permits next cycle without changing unknown holds/report/settlement; runtime alias eviction/Native transport remain later");
}
