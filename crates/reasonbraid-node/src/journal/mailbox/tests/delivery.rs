use super::*;
use reasonbraid_core::{EventId, MailboxOutcome, MailboxUnknownReason};

#[tokio::test]
async fn mailbox_report_receipt_preserves_conservative_unknown_without_rewriting_known_intent() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-delivery", "known-unknown-replay")
            .unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let at = Utc::now();
    let report = reports::prepared(&journal, at.into()).await;
    journal
        .record_mailbox_dispatch(report.command_id, report.attempt_id, at.into())
        .await
        .unwrap();
    let event = EventId::new();
    journal
        .record_mailbox_report(
            event,
            &report,
            MailboxReportDisposition::Ordinary,
            at.into(),
        )
        .await
        .unwrap();
    let saved = journal
        .mailbox_report(report.command_id)
        .await
        .unwrap()
        .unwrap();
    let attempt = journal
        .mailbox_attempt(report.command_id)
        .await
        .unwrap()
        .unwrap();
    let receipt = MailboxReportAcceptance {
        event_id: event,
        command_id: report.command_id,
        channel_version: 9,
        accepted_lease_epoch: 7,
        state: MailboxReportAcceptanceState::OutcomeUnknown,
        accepted_at: at.into(),
    };
    assert_eq!(
        journal
            .record_mailbox_report_acceptance(&receipt, at.into())
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    assert_eq!(
        journal
            .record_mailbox_report_acceptance(&receipt, at.into())
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal
            .mailbox_report(report.command_id)
            .await
            .unwrap()
            .unwrap(),
        saved
    );
    assert_eq!(
        journal
            .mailbox_attempt(report.command_id)
            .await
            .unwrap()
            .unwrap(),
        attempt
    );
    assert!(journal
        .pending_mailbox_reports(None, 16)
        .await
        .unwrap()
        .reports
        .is_empty());
    journal.pool.close().await;
}

#[tokio::test]
async fn mailbox_receipts_are_fixed_and_pending_pages_validate_before_omission() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-delivery", "receipt").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    let baseline = journal.counts().await.unwrap();
    let at = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let later = at + chrono::TimeDelta::seconds(1);
    let mut saved = Vec::new();
    for n in 1..=3 {
        let mut report = reports::prepared(&journal, at.into()).await;
        let event: EventId = format!("evt_00000000-0000-7000-8000-{n:012}")
            .parse()
            .unwrap();
        let mode = if n == 2 {
            MailboxReportDisposition::CompletionUncertain
        } else {
            MailboxReportDisposition::Ordinary
        };
        if n == 3 {
            report.outcome = MailboxOutcome::OutcomeUnknown {
                reason: MailboxUnknownReason::RecoveryAmbiguous,
            };
            report.usage = None;
        }
        journal
            .record_mailbox_dispatch(report.command_id, report.attempt_id, at.into())
            .await
            .unwrap();
        journal
            .record_mailbox_report(event, &report, mode, at.into())
            .await
            .unwrap();
        saved.push(
            journal
                .mailbox_report(report.command_id)
                .await
                .unwrap()
                .unwrap(),
        );
    }
    let all = journal.pending_mailbox_reports(None, 16).await.unwrap();
    assert_eq!(all.reports, saved);
    assert!(all.next_after.is_none());
    for limit in [0, 17, u32::MAX] {
        assert!(matches!(
            journal.pending_mailbox_reports(None, limit).await,
            Err(MailboxJournalError::InvalidContext)
        ));
    }
    let acceptance = MailboxReportAcceptance {
        event_id: saved[0].event_id,
        command_id: saved[0].report.command_id,
        channel_version: 9,
        accepted_lease_epoch: 7,
        state: MailboxReportAcceptanceState::Answered,
        accepted_at: DateTime::<Utc>::MAX_UTC.into(),
    };
    for altered in 0..3 {
        let mut invalid = acceptance.clone();
        match altered {
            0 => invalid.channel_version = 8,
            1 => invalid.accepted_lease_epoch = 0,
            _ => invalid.event_id = EventId::new(),
        }
        assert!(matches!(
            journal
                .record_mailbox_report_acceptance(&invalid, at.into())
                .await,
            Err(MailboxJournalError::InvalidContext)
        ));
        assert_eq!(
            journal.pending_mailbox_reports(None, 16).await.unwrap(),
            all
        );
    }
    let mut wrong_command = acceptance.clone();
    wrong_command.command_id = saved[1].report.command_id;
    assert!(matches!(
        journal
            .record_mailbox_report_acceptance(&wrong_command, at.into())
            .await,
        Err(MailboxJournalError::InvalidContext)
    ));
    assert!(journal
        .mailbox_report_acceptance(acceptance.command_id)
        .await
        .unwrap()
        .is_none());
    sqlx::query("CREATE TRIGGER owned_mailbox_acceptance_fault BEFORE INSERT ON mailbox_report_acceptances BEGIN SELECT RAISE(ABORT,'owned receipt fault'); END")
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal
            .record_mailbox_report_acceptance(&acceptance, at.into())
            .await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert_eq!(
        journal.pending_mailbox_reports(None, 16).await.unwrap(),
        all
    );
    sqlx::query("DROP TRIGGER owned_mailbox_acceptance_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    let reader = Journal::open_readonly(&path).await.unwrap();
    assert!(matches!(
        reader
            .record_mailbox_report_acceptance(&acceptance, at.into())
            .await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert_eq!(
        journal
            .record_mailbox_report_acceptance(&acceptance, at.into())
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let receipt = journal
        .mailbox_report_acceptance(acceptance.command_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(receipt.acceptance, acceptance);
    assert_eq!(receipt.recorded_at, UtcTimestamp::from(at));
    let stored_encoding: (String, String) = sqlx::query_as(
        "SELECT accepted_at,recorded_at FROM mailbox_report_acceptances WHERE event_id=?",
    )
    .bind(acceptance.event_id.to_string())
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    assert_eq!(
        stored_encoding,
        (DateTime::<Utc>::MAX_UTC.to_rfc3339(), at.to_rfc3339())
    );
    assert_eq!(
        reader
            .mailbox_report_acceptance(acceptance.command_id)
            .await
            .unwrap()
            .unwrap(),
        receipt
    );
    reader.pool.close().await;
    assert_eq!(
        journal
            .record_mailbox_report_acceptance(&acceptance, later.into())
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal
            .mailbox_report_acceptance(acceptance.command_id)
            .await
            .unwrap()
            .unwrap(),
        receipt
    );
    for altered in 0..3 {
        let mut conflict = acceptance.clone();
        match altered {
            0 => conflict.accepted_lease_epoch = 8,
            1 => conflict.accepted_at = at.into(),
            _ => conflict.state = MailboxReportAcceptanceState::ClosedNoReply,
        }
        assert!(matches!(
            journal
                .record_mailbox_report_acceptance(&conflict, later.into())
                .await,
            Err(MailboxJournalError::Conflict)
        ));
    }
    // Acknowledged first marker consumes a scan slot even when no pending item
    // is returned; the continuation is the last scanned original event.
    let first = journal.pending_mailbox_reports(None, 1).await.unwrap();
    assert!(first.reports.is_empty());
    assert_eq!(first.next_after, Some(saved[0].event_id));
    let second = journal
        .pending_mailbox_reports(first.next_after, 1)
        .await
        .unwrap();
    assert_eq!(second.reports, vec![saved[1].clone()]);
    assert_eq!(second.next_after, Some(saved[1].event_id));
    let mut unknown_acceptance = acceptance.clone();
    unknown_acceptance.event_id = saved[2].event_id;
    unknown_acceptance.command_id = saved[2].report.command_id;
    assert!(matches!(
        journal
            .record_mailbox_report_acceptance(&unknown_acceptance, at.into())
            .await,
        Err(MailboxJournalError::InvalidContext)
    ));
    unknown_acceptance.state = MailboxReportAcceptanceState::OutcomeUnknown;
    sqlx::query("INSERT INTO mailbox_report_acceptances(event_id,command_id,channel_version,accepted_lease_epoch,state,accepted_at,recorded_at) VALUES(?,?,?,?,?,?,?)")
        .bind(unknown_acceptance.event_id.to_string())
        .bind(unknown_acceptance.command_id.to_string())
        .bind(unknown_acceptance.channel_version)
        .bind(unknown_acceptance.accepted_lease_epoch)
        .bind("outcome_unknown")
        .bind(DateTime::<Utc>::MAX_UTC.to_rfc3339())
        .bind(at.to_rfc3339())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert_eq!(
        journal
            .record_mailbox_report_acceptance(&unknown_acceptance, later.into())
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    let last = journal
        .pending_mailbox_reports(second.next_after, 1)
        .await
        .unwrap();
    assert!(last.reports.is_empty());
    assert!(last.next_after.is_none());
    let mut uncertain_acceptance = unknown_acceptance.clone();
    uncertain_acceptance.event_id = saved[1].event_id;
    uncertain_acceptance.command_id = saved[1].report.command_id;
    uncertain_acceptance.state = MailboxReportAcceptanceState::Answered;
    assert!(matches!(
        journal
            .record_mailbox_report_acceptance(&uncertain_acceptance, at.into())
            .await,
        Err(MailboxJournalError::InvalidContext)
    ));
    assert_eq!(
        journal
            .mailbox_report(saved[1].report.command_id)
            .await
            .unwrap()
            .unwrap(),
        saved[1]
    );
    assert_eq!(journal.counts().await.unwrap(), baseline);
    journal.pool.close().await;
    let journal = Journal::open(&path).await.unwrap();
    let legacy_receipt = journal
        .mailbox_report_acceptance(unknown_acceptance.command_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(legacy_receipt.acceptance, unknown_acceptance);
    assert_eq!(legacy_receipt.recorded_at, UtcTimestamp::from(at));
    assert_eq!(
        journal
            .mailbox_report_acceptance(acceptance.command_id)
            .await
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(
        journal
            .pending_mailbox_reports(None, 16)
            .await
            .unwrap()
            .reports,
        vec![saved[1].clone()]
    );
    assert!(sqlx::query(
        "UPDATE mailbox_report_acceptances SET accepted_lease_epoch=8 WHERE event_id=?"
    )
    .bind(acceptance.event_id.to_string())
    .execute(&journal.pool)
    .await
    .is_err());
    // A malformed stored receipt must not hide an event as acknowledged.
    let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DELETE FROM mailbox_report_acceptances WHERE event_id=?")
        .bind(acceptance.event_id.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_report_acceptances(event_id,command_id,channel_version,accepted_lease_epoch,state,accepted_at,recorded_at) VALUES(?,?,9,7,'answered','not-a-date',?)")
        .bind(acceptance.event_id.to_string()).bind(acceptance.command_id.to_string()).bind(at.to_rfc3339()).execute(&mut *tx).await.unwrap();
    assert!(matches!(
        super::super::delivery::pending_in_connection(&mut tx, None, 1).await,
        Err(MailboxJournalError::Incomplete)
    ));
    tx.rollback().await.unwrap();
    // Starting from the immutable marker also notices a missing pending body.
    sqlx::query("DELETE FROM mailbox_outgoing_reports WHERE event_id=?")
        .bind(saved[1].event_id.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal
            .pending_mailbox_reports(Some(saved[0].event_id), 1)
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert_eq!(journal.counts().await.unwrap(), baseline);
    journal.pool.close().await;
    println!("mailbox delivery DATA witness: SQLite schema20 exact receipt epoch/version/state/server time distinct from local first record; invalid/conflicting/readonly/fault writes cannot drop pending intent, replay/reopen fixed; bounded marker scan with empty-page continuation validates acknowledged receipts and missing payload before omission; no network/provider/domain success/input ACK/refund/thread work or recreated owner");
}
