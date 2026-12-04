use super::*;
use reasonbraid_core::{
    EventId, MailboxBody, MailboxFailureReason, MailboxOutcome, MailboxReport,
    MailboxUnknownReason, MailboxUsage, ProviderAttemptId, ProviderAttemptState,
    MAX_MAILBOX_REPORT_JSON_BYTES,
};

pub(super) async fn prepared(journal: &Journal, at: UtcTimestamp) -> MailboxReport {
    let command_id = attempts::original(journal).await;
    let attempt_id = ProviderAttemptId::new();
    journal
        .prepare_mailbox_attempt(command_id, attempt_id, at)
        .await
        .unwrap();
    MailboxReport {
        command_id,
        attempt_id,
        outcome: MailboxOutcome::Answer {
            body: MailboxBody::new("\u{1}".repeat(65536)).unwrap(),
        },
        usage: Some(MailboxUsage {
            calls: Some(u64::MAX),
            input_tokens: Some(0),
            output_tokens: None,
            wall_clock_seconds: Some(u64::MAX),
        }),
    }
}

#[tokio::test]
async fn mailbox_saved_report_and_terminal_are_atomic_fixed_and_uncertainty_preserving() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-reports", "terminal").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    let schema: String =
        sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE name='mailbox_outgoing_reports'")
            .fetch_one(&journal.pool)
            .await
            .unwrap();
    assert!(schema.contains(&format!("<= {MAX_MAILBOX_REPORT_JSON_BYTES}")));
    let baseline = journal.counts().await.unwrap();
    let legacy_start = DateTime::from_timestamp(1_800_000_000, 123_456_789).unwrap();
    let legacy_report = legacy_start + chrono::TimeDelta::seconds(1);
    let at = UtcTimestamp::from(legacy_start);
    let later = UtcTimestamp::from(legacy_report);
    let report = prepared(&journal, at).await;
    let command = report.command_id;
    let event = EventId::new();
    assert!(journal.mailbox_report(command).await.unwrap().is_none());
    assert!(matches!(
        journal
            .record_mailbox_report(event, &report, MailboxReportDisposition::Ordinary, at)
            .await,
        Err(MailboxJournalError::InvalidTransition(_))
    ));
    journal
        .record_mailbox_dispatch(command, report.attempt_id, at)
        .await
        .unwrap();
    let before = journal.mailbox_attempt(command).await.unwrap().unwrap();
    sqlx::query("CREATE TRIGGER owned_mailbox_report_fault BEFORE INSERT ON mailbox_outgoing_reports BEGIN SELECT RAISE(ABORT,'owned full report fault'); END")
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal
            .record_mailbox_report(event, &report, MailboxReportDisposition::Ordinary, later)
            .await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert_eq!(
        journal.mailbox_attempt(command).await.unwrap().unwrap(),
        before
    );
    assert!(journal.mailbox_report(command).await.unwrap().is_none());
    sqlx::query("DROP TRIGGER owned_mailbox_report_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    assert_eq!(
        journal
            .record_mailbox_report(event, &report, MailboxReportDisposition::Ordinary, later)
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let saved = journal.mailbox_report(command).await.unwrap().unwrap();
    let terminal = journal.mailbox_attempt(command).await.unwrap().unwrap();
    assert_eq!(saved.event_id, event);
    assert_eq!(saved.report, report);
    assert_eq!(saved.channel_version, 9);
    assert_eq!(saved.recorded_at, later);
    let saved_date: String =
        sqlx::query_scalar("SELECT recorded_at FROM mailbox_outgoing_reports WHERE event_id=?")
            .bind(event.to_string())
            .fetch_one(&journal.pool)
            .await
            .unwrap();
    let legacy_text = legacy_report.to_rfc3339();
    assert_eq!(saved_date, legacy_text);
    assert_eq!(terminal.status, ProviderAttemptState::Completed);
    assert_eq!(terminal.report_event_id, Some(event));
    assert_eq!(terminal.transitions.len(), 3);
    assert!(!format!("{saved:?}").contains("body"));
    let reader = Journal::open_readonly(&path).await.unwrap();
    assert_eq!(
        reader.mailbox_report(command).await.unwrap().unwrap(),
        saved
    );
    assert_eq!(
        reader.mailbox_attempt(command).await.unwrap().unwrap(),
        terminal
    );
    reader.pool.close().await;
    assert_eq!(
        journal
            .record_mailbox_report(
                event,
                &report,
                MailboxReportDisposition::Ordinary,
                DateTime::<Utc>::MAX_UTC.into()
            )
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal.mailbox_report(command).await.unwrap().unwrap(),
        saved
    );
    assert_eq!(
        journal.mailbox_attempt(command).await.unwrap().unwrap(),
        terminal
    );
    assert!(matches!(
        journal
            .record_mailbox_report(
                EventId::new(),
                &report,
                MailboxReportDisposition::Ordinary,
                later
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    assert!(matches!(
        journal
            .record_mailbox_report(
                event,
                &report,
                MailboxReportDisposition::CompletionUncertain,
                later
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let mut changed = report.clone();
    changed.usage.as_mut().unwrap().output_tokens = Some(0);
    assert!(matches!(
        journal
            .record_mailbox_report(event, &changed, MailboxReportDisposition::Ordinary, later)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    changed = report.clone();
    changed.outcome = MailboxOutcome::Answer {
        body: MailboxBody::new("changed").unwrap(),
    };
    assert!(matches!(
        journal
            .record_mailbox_report(event, &changed, MailboxReportDisposition::Ordinary, later)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    changed = report.clone();
    changed.attempt_id = ProviderAttemptId::new();
    assert!(matches!(
        journal
            .record_mailbox_report(event, &changed, MailboxReportDisposition::Ordinary, later)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    // A conflicting event cannot terminalize a different original command.
    let uncertain_report = prepared(&journal, at).await;
    let uncertain_command = uncertain_report.command_id;
    journal
        .record_mailbox_dispatch(uncertain_command, uncertain_report.attempt_id, at)
        .await
        .unwrap();
    let uncertain_before = journal
        .mailbox_attempt(uncertain_command)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        journal
            .record_mailbox_report(
                event,
                &uncertain_report,
                MailboxReportDisposition::Ordinary,
                later
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    assert_eq!(
        journal
            .mailbox_attempt(uncertain_command)
            .await
            .unwrap()
            .unwrap(),
        uncertain_before
    );
    let uncertain_event = EventId::new();
    journal
        .record_mailbox_report(
            uncertain_event,
            &uncertain_report,
            MailboxReportDisposition::CompletionUncertain,
            later,
        )
        .await
        .unwrap();
    let uncertain_saved = journal
        .mailbox_report(uncertain_command)
        .await
        .unwrap()
        .unwrap();
    let uncertain_attempt = journal
        .mailbox_attempt(uncertain_command)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(uncertain_saved.report, uncertain_report);
    assert_eq!(
        uncertain_saved.disposition,
        MailboxReportDisposition::CompletionUncertain
    );
    assert_eq!(
        uncertain_attempt.status,
        ProviderAttemptState::OutcomeUnknown
    );
    assert!(matches!(
        journal
            .record_mailbox_report(
                uncertain_event,
                &uncertain_report,
                MailboxReportDisposition::Ordinary,
                later
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    assert_eq!(
        journal
            .recover_mailbox_attempt(uncertain_command, DateTime::<Utc>::MAX_UTC.into())
            .await
            .unwrap()
            .unwrap(),
        uncertain_attempt
    );
    // Predispatch named refusal and an already-closed prepared record do not
    // become a claim of a completed execution. Usage remains asserted DATA.
    for already_closed in [false, true] {
        let mut refused = prepared(&journal, at).await;
        refused.outcome = MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::ExecutionFailed,
        };
        assert!(matches!(
            journal
                .record_mailbox_report(
                    EventId::new(),
                    &refused,
                    MailboxReportDisposition::Ordinary,
                    later
                )
                .await,
            Err(MailboxJournalError::InvalidContext)
        ));
        refused.outcome = MailboxOutcome::KnownFailure {
            reason: MailboxFailureReason::LocalAdmissionRefused,
        };
        refused.usage = None;
        if already_closed {
            journal
                .close_mailbox_before_dispatch(refused.command_id, refused.attempt_id, at)
                .await
                .unwrap();
        }
        journal
            .record_mailbox_report(
                EventId::new(),
                &refused,
                MailboxReportDisposition::Ordinary,
                later,
            )
            .await
            .unwrap();
        let snapshot = journal
            .mailbox_attempt(refused.command_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(snapshot.status, ProviderAttemptState::FailedBeforeDispatch);
        let expected = if already_closed { at } else { later };
        assert_eq!(snapshot.updated_at, expected);
        assert!(journal
            .mailbox_report(refused.command_id)
            .await
            .unwrap()
            .unwrap()
            .report
            .usage
            .is_none());
    }
    let mut unknown_report = prepared(&journal, at).await;
    unknown_report.outcome = MailboxOutcome::OutcomeUnknown {
        reason: MailboxUnknownReason::RecoveryAmbiguous,
    };
    unknown_report.usage = None;
    journal
        .record_mailbox_dispatch(unknown_report.command_id, unknown_report.attempt_id, at)
        .await
        .unwrap();
    let classified = journal
        .recover_mailbox_attempt(unknown_report.command_id, at)
        .await
        .unwrap()
        .unwrap();
    journal
        .record_mailbox_report(
            EventId::new(),
            &unknown_report,
            MailboxReportDisposition::Ordinary,
            later,
        )
        .await
        .unwrap();
    assert_eq!(
        journal
            .mailbox_attempt(unknown_report.command_id)
            .await
            .unwrap()
            .unwrap()
            .updated_at,
        classified.updated_at
    );
    let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DELETE FROM mailbox_outgoing_reports WHERE event_id=?")
        .bind(event.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    let wire = serde_json::to_string(&report).unwrap();
    sqlx::query("INSERT INTO mailbox_outgoing_reports(event_id,command_id,attempt_id,channel_version,disposition,report_json,report_sha256,recorded_at) VALUES(?,?,?,9,'ordinary',?,?,?)")
        .bind(event.to_string())
        .bind(command.to_string())
        .bind(report.attempt_id.to_string())
        .bind(&wire)
        .bind(Sha256::digest(wire.as_bytes()).to_vec())
        .bind(&legacy_text)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    journal.pool.close().await;
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(
        journal.mailbox_report(command).await.unwrap().unwrap(),
        saved
    );
    assert_eq!(
        journal
            .mailbox_report(uncertain_command)
            .await
            .unwrap()
            .unwrap(),
        uncertain_saved
    );
    assert_eq!(
        journal
            .mailbox_attempt(uncertain_command)
            .await
            .unwrap()
            .unwrap(),
        uncertain_attempt
    );
    assert_eq!(journal.counts().await.unwrap(), baseline);
    assert!(sqlx::query(
        "UPDATE mailbox_outgoing_reports SET disposition='completion_uncertain' WHERE event_id=?"
    )
    .bind(event.to_string())
    .execute(&journal.pool)
    .await
    .is_err());
    assert!(
        sqlx::query("UPDATE mailbox_report_bindings SET event_id=? WHERE attempt_id=?")
            .bind(EventId::new().to_string())
            .bind(report.attempt_id.to_string())
            .execute(&journal.pool)
            .await
            .is_err()
    );
    // Digest corruption is tested inside a rolled-back import, without blessing
    // a repaired production row. The original event marker must remain present.
    let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DELETE FROM mailbox_outgoing_reports WHERE event_id=?")
        .bind(event.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_outgoing_reports(event_id,command_id,attempt_id,channel_version,disposition,report_json,report_sha256,recorded_at) VALUES(?,?,?,9,'ordinary',?,?,?)")
        .bind(event.to_string()).bind(command.to_string()).bind(report.attempt_id.to_string())
        .bind(serde_json::to_string(&report).unwrap()).bind(vec![0_u8;32]).bind(later.to_rfc3339())
        .execute(&mut *tx).await.unwrap();
    assert!(matches!(
        attempt::read(&mut tx, command).await,
        Err(MailboxJournalError::Incomplete)
    ));
    tx.rollback().await.unwrap();
    sqlx::query("DELETE FROM mailbox_outgoing_reports WHERE event_id=?")
        .bind(uncertain_event.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal.mailbox_report(uncertain_command).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal.mailbox_attempt(uncertain_command).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .record_mailbox_report(
                uncertain_event,
                &uncertain_report,
                MailboxReportDisposition::CompletionUncertain,
                later
            )
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .recover_mailbox_attempt(uncertain_command, later)
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert_eq!(journal.counts().await.unwrap(), baseline);
    journal.pool.close().await;
    println!("mailbox report DATA witness: SQLite schema20 fixed event/full64KiB answer/independent u64max-zero-absent usage/version9/disposition, atomic terminal/history/marker/report rollback, second-reader/reopen/replay and conflicts; uncertain Answer remains unknown, prepared refusal has no execution claim, missing/corrupt report refuses repair; no provider/host proof/refund/input ACK/thread work or active transport");
}
