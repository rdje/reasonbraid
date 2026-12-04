//! Actual original/cleanup custody with controlled acceptance DATA; no Native.
use super::*;

#[cfg(test)]
pub(super) async fn assert_retirement(
    node: &Node,
    host: &crate::MailboxHostAttachment,
    writer: &sqlx::SqlitePool,
    cancel_after_commit: bool,
) {
    let command = host.local_hold().command_id;
    let original_weak = {
        let entries = node.mailbox.entries.lock().unwrap();
        Arc::downgrade(entries.commands.get(&command).unwrap())
    };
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
                accepted_at: server_now().into(),
            },
            server_now().into(),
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
    if cancel_after_commit {
        let (mut arrived, release) = host.pause_controller_retirement_after_commit_for_test();
        let mut observer = Box::pin(node.retire_mailbox_controller(host));
        tokio::time::timeout(Duration::from_secs(5), async {
            tokio::select! {
                result = &mut arrived => result.unwrap(),
                result = &mut observer => panic!("retirement must pause after actual commit: {result:?}"),
            }
        }).await.unwrap();
        assert!(node
            .journal()
            .mailbox_controller_claim()
            .await
            .unwrap()
            .is_none());
        assert!(original_weak.upgrade().is_some());
        assert!(node
            .mailbox
            .entries
            .lock()
            .unwrap()
            .commands
            .contains_key(&command));
        drop(observer);
        assert!(
            release.send(()).is_err(),
            "canceled observer owns no detached pause job"
        );
        assert!(matches!(
            node.poll_mailbox_delivery("target/unopened-retirement/policy.json")
                .await
                .unwrap(),
            crate::MailboxClaimProgress::Deferred
        ));
    } else {
        assert_eq!(
            node.retire_mailbox_controller(host).await.unwrap(),
            crate::MailboxRecorded::New
        );
    }
    assert!(
        original_weak.upgrade().is_none(),
        "actual Original collected without a host backreference cycle"
    );
    assert!(node.pending_mailbox_original(command).is_none());
    assert!(node.pending_mailbox_host(command).await.is_none());
    let crate::MailboxClaimProgress::RecoveryRequired(history) = node
        .claim_mailbox_delivery(request, "target/unopened-retired-history/policy.json")
        .await
        .unwrap()
    else {
        panic!("retired history must not recreate an actual receive");
    };
    assert_eq!(history.request_id, request);
    assert_eq!(history.command_id, Some(command));

    assert!(!node
        .mailbox
        .entries
        .lock()
        .unwrap()
        .requests
        .contains_key(&request));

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
    let legacy_date = first
        .1
        .parse::<chrono::DateTime<chrono::Utc>>()
        .unwrap()
        .to_rfc3339();
    assert_eq!(first.1, legacy_date);
    assert_eq!(
        node.retire_mailbox_controller(host).await.unwrap(),
        crate::MailboxRecorded::Existing
    );
    assert!(
        host.is_retained_by(node),
        "historical provenance remains actual runtime/receive identity"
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
    // Corrupt only this exclusive fixture: lost terminal history plus a restored
    // scheduling row must never turn cached DATA into a new retirement write.
    let retention_sql: String = sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE type='trigger' AND name='mailbox_controller_retirement_retained'")
        .fetch_one(writer).await.unwrap();
    let mut fault = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DROP TRIGGER mailbox_controller_retirement_retained")
        .execute(&mut *fault)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_controller_retirements WHERE request_id=?")
        .bind(request.to_string())
        .execute(&mut *fault)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_controller_claims(request_id) VALUES(?)")
        .bind(request.to_string())
        .execute(&mut *fault)
        .await
        .unwrap();
    fault.commit().await.unwrap();
    let replay = node.retire_mailbox_controller(host).await;
    assert!(matches!(&replay,
        Err(MailboxHostError::Journal(error)) if matches!(**error, crate::MailboxJournalError::Incomplete)),
        "cached retirement must refuse missing first marker instead of creating history; observed={replay:?}");
    let missing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(writer)
    .await
    .unwrap();
    assert_eq!(missing, 0);
    assert!(original_weak.upgrade().is_none());
    let mut restore = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query(
        "INSERT INTO mailbox_controller_retirements(request_id,event_id,retired_at) VALUES(?,?,?)",
    )
    .bind(request.to_string())
    .bind(&first.0)
    .bind(&legacy_date)
    .execute(&mut *restore)
    .await
    .unwrap();
    sqlx::query("DELETE FROM mailbox_controller_claims WHERE request_id=?")
        .bind(request.to_string())
        .execute(&mut *restore)
        .await
        .unwrap();
    sqlx::query(&retention_sql)
        .execute(&mut *restore)
        .await
        .unwrap();
    restore.commit().await.unwrap();
    assert_eq!(
        node.retire_mailbox_controller(host).await.unwrap(),
        crate::MailboxRecorded::Existing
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
    println!("controller terminal storage witness: actual same-Node first unknown and joined original, controlled acceptance DATA, SQLite abort/cancellation preserve original cycle, exact immutable repeat permits next cycle with the first unknown holds/report/settlement; exact live alias removal and first-choice bookkeeping replay");
}
