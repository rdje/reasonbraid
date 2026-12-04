use super::*;
use reasonbraid_core::{ProviderAttemptId, ProviderAttemptState};

pub(super) async fn original(journal: &Journal) -> MailboxCommandId {
    let mut data = serde_json::to_value(maximum_command()).unwrap();
    data["command_id"] = json!(MailboxCommandId::new());
    let data: MailboxCommandData = serde_json::from_value(data).unwrap();
    let p = data.as_parts();
    let context = MailboxClaimContext {
        tenant_id: p.input.as_parts().tenant_id,
        recipient_role: p.input.as_parts().recipient_role,
        node_id: reasonbraid_core::NodeId::new().to_string(),
        lease_epoch: p.lease_epoch,
    };
    let request = RequestId::new();
    journal
        .prepare_mailbox_claim(request, &context, UtcTimestamp::now())
        .await
        .unwrap();
    journal
        .record_mailbox_original(request, &data, UtcTimestamp::now())
        .await
        .unwrap();
    p.command_id
}

#[tokio::test]
async fn mailbox_attempt_boundary_and_recovery_are_atomic_sticky_data() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-node-attempts", "boundary").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    let baseline = journal.counts().await.unwrap();
    let previous_created = DateTime::from_timestamp(1_800_000_000, 123_456_789).unwrap();
    let previous_dispatch = previous_created + chrono::TimeDelta::seconds(1);
    let at = UtcTimestamp::from(previous_created);
    let later = UtcTimestamp::from(previous_dispatch);
    let attempt = ProviderAttemptId::new();
    let missing = MailboxCommandId::new();
    assert!(journal.mailbox_attempt(missing).await.unwrap().is_none());
    assert!(journal
        .recover_mailbox_attempt(missing, at)
        .await
        .unwrap()
        .is_none());
    assert!(matches!(
        journal.prepare_mailbox_attempt(missing, attempt, at).await,
        Err(MailboxJournalError::Incomplete)
    ));
    let command = original(&journal).await;
    sqlx::query("CREATE TRIGGER owned_mailbox_attempt_fault BEFORE INSERT ON mailbox_attempt_transitions BEGIN SELECT RAISE(ABORT,'owned attempt history fault'); END")
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal.prepare_mailbox_attempt(command, attempt, at).await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert!(journal.mailbox_attempt(command).await.unwrap().is_none());
    let operations: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_operations")
        .fetch_one(&journal.pool)
        .await
        .unwrap();
    assert_eq!(operations, 0);
    sqlx::query("DROP TRIGGER owned_mailbox_attempt_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    assert_eq!(
        journal
            .prepare_mailbox_attempt(command, attempt, at)
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let prepared = journal.mailbox_attempt(command).await.unwrap().unwrap();
    assert_eq!(prepared.status, ProviderAttemptState::Prepared);
    assert_eq!(prepared.transitions.len(), 1);
    assert_eq!(prepared.created_at, at);
    assert_eq!(
        journal
            .prepare_mailbox_attempt(command, attempt, later)
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal.mailbox_attempt(command).await.unwrap().unwrap(),
        prepared
    );
    assert!(matches!(
        journal
            .prepare_mailbox_attempt(command, ProviderAttemptId::new(), at)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    assert!(matches!(
        journal
            .record_mailbox_dispatch(command, ProviderAttemptId::new(), at)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let other = original(&journal).await;
    assert!(matches!(
        journal.prepare_mailbox_attempt(other, attempt, at).await,
        Err(MailboxJournalError::Conflict)
    ));
    // A late history fault must undo the boundary projection as well.
    sqlx::query("CREATE TRIGGER owned_mailbox_dispatch_fault BEFORE INSERT ON mailbox_attempt_transitions WHEN NEW.seq=2 BEGIN SELECT RAISE(ABORT,'owned dispatch history fault'); END")
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal
            .record_mailbox_dispatch(command, attempt, later)
            .await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert_eq!(
        journal.mailbox_attempt(command).await.unwrap().unwrap(),
        prepared
    );
    sqlx::query("DROP TRIGGER owned_mailbox_dispatch_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    assert_eq!(
        journal
            .record_mailbox_dispatch(command, attempt, later)
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let dispatched = journal.mailbox_attempt(command).await.unwrap().unwrap();
    assert_eq!(dispatched.status, ProviderAttemptState::Dispatched);
    assert_eq!(dispatched.transitions.len(), 2);
    assert_eq!(dispatched.updated_at, later);
    let reader = Journal::open_readonly(&path).await.unwrap();
    assert_eq!(
        reader.mailbox_attempt(command).await.unwrap().unwrap(),
        dispatched
    );
    reader.pool.close().await;
    assert_eq!(
        journal
            .record_mailbox_dispatch(command, attempt, later.checked_add_millis(1_000).unwrap())
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal.mailbox_attempt(command).await.unwrap().unwrap(),
        dispatched
    );
    assert!(matches!(
        journal
            .close_mailbox_before_dispatch(command, attempt, later)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    // Recovery works after reopen, including for an expired original command.
    journal.pool.close().await;
    let journal = Journal::open(&path).await.unwrap();
    let recovery_at = UtcTimestamp::from(DateTime::<Utc>::MAX_UTC);
    sqlx::query("CREATE TRIGGER owned_mailbox_recovery_fault BEFORE INSERT ON mailbox_attempt_transitions WHEN NEW.seq=3 BEGIN SELECT RAISE(ABORT,'owned recovery history fault'); END")
        .execute(&journal.pool).await.unwrap();
    assert!(matches!(
        journal.recover_mailbox_attempt(command, recovery_at).await,
        Err(MailboxJournalError::Storage(_))
    ));
    assert_eq!(
        journal.mailbox_attempt(command).await.unwrap().unwrap(),
        dispatched
    );
    sqlx::query("DROP TRIGGER owned_mailbox_recovery_fault")
        .execute(&journal.pool)
        .await
        .unwrap();
    let unknown = journal
        .recover_mailbox_attempt(command, recovery_at)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unknown.status, ProviderAttemptState::OutcomeUnknown);
    assert_eq!(unknown.transitions.len(), 3);
    assert_eq!(unknown.updated_at, recovery_at);
    assert_eq!(unknown.attempt_id, attempt);
    assert_eq!(
        unknown
            .transitions
            .iter()
            .map(|row| row.at)
            .collect::<Vec<_>>(),
        [at, later, recovery_at]
    );
    let dates: (String, String, String) = sqlx::query_as(
        "SELECT o.created_at,a.created_at,a.updated_at FROM mailbox_operations o JOIN mailbox_attempts a ON a.attempt_id=o.attempt_id WHERE o.command_id=?",
    )
    .bind(command.to_string())
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    let previous_recovery = DateTime::<Utc>::MAX_UTC.to_rfc3339();
    let previous_creation = previous_created.to_rfc3339();
    assert_eq!(
        dates,
        (
            previous_creation.clone(),
            previous_creation.clone(),
            previous_recovery.clone()
        )
    );
    let history: Vec<String> = sqlx::query_scalar(
        "SELECT at FROM mailbox_attempt_transitions WHERE attempt_id=? ORDER BY seq",
    )
    .bind(attempt.to_string())
    .fetch_all(&journal.pool)
    .await
    .unwrap();
    assert_eq!(
        history,
        [
            previous_creation,
            previous_dispatch.to_rfc3339(),
            previous_recovery
        ]
    );
    assert!(matches!(
        journal
            .record_mailbox_dispatch(command, attempt, later)
            .await,
        Err(MailboxJournalError::InvalidTransition(_))
    ));
    assert!(matches!(
        journal
            .close_mailbox_before_dispatch(command, attempt, later)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    assert_eq!(
        journal
            .prepare_mailbox_attempt(command, attempt, later)
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert!(matches!(
        journal
            .prepare_mailbox_attempt(command, ProviderAttemptId::new(), later)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    assert_eq!(
        journal
            .recover_mailbox_attempt(command, later)
            .await
            .unwrap()
            .unwrap(),
        unknown
    );
    let other_attempt = ProviderAttemptId::new();
    let legacy_date = previous_created.to_rfc3339();
    let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("INSERT INTO mailbox_operations(command_id,attempt_id,created_at) VALUES(?,?,?)")
        .bind(other.to_string())
        .bind(other_attempt.to_string())
        .bind(&legacy_date)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_attempts(attempt_id,command_id,status,created_at,updated_at) VALUES(?,?,'prepared',?,?)")
        .bind(other_attempt.to_string())
        .bind(other.to_string())
        .bind(&legacy_date)
        .bind(&legacy_date)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO mailbox_attempt_transitions(attempt_id,seq,from_status,event,to_status,at) VALUES(?,1,NULL,NULL,'prepared',?)")
        .bind(other_attempt.to_string())
        .bind(&legacy_date)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        journal
            .prepare_mailbox_attempt(other, other_attempt, later)
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    let untouched = journal.mailbox_attempt(other).await.unwrap().unwrap();
    assert_eq!(untouched.created_at, at);
    assert_eq!(untouched.updated_at, at);
    assert_eq!(untouched.transitions[0].at, at);
    assert_eq!(
        journal
            .recover_mailbox_attempt(other, recovery_at)
            .await
            .unwrap()
            .unwrap(),
        untouched
    );
    assert_eq!(
        journal
            .close_mailbox_before_dispatch(other, other_attempt, later)
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    let closed = journal.mailbox_attempt(other).await.unwrap().unwrap();
    assert_eq!(closed.status, ProviderAttemptState::FailedBeforeDispatch);
    assert_eq!(
        journal
            .close_mailbox_before_dispatch(other, other_attempt, recovery_at)
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert_eq!(
        journal
            .recover_mailbox_attempt(other, recovery_at)
            .await
            .unwrap()
            .unwrap(),
        closed
    );
    assert!(matches!(
        journal
            .record_mailbox_dispatch(other, other_attempt, later)
            .await,
        Err(MailboxJournalError::InvalidTransition(_))
    ));
    assert_eq!(journal.counts().await.unwrap(), baseline);
    // A valid-looking terminal projection without its transition is corruption.
    let mut tx = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("UPDATE mailbox_attempts SET status='completed' WHERE attempt_id=?")
        .bind(attempt.to_string())
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(matches!(
        attempt::read(&mut tx, command).await,
        Err(MailboxJournalError::Incomplete)
    ));
    tx.rollback().await.unwrap();
    // Direct SQL cannot rewrite identity or history. Removing history is detected
    // on every public boundary method; re-presenting the same IDs never repairs it.
    assert!(
        sqlx::query("UPDATE mailbox_operations SET attempt_id=? WHERE command_id=?")
            .bind(ProviderAttemptId::new().to_string())
            .bind(command.to_string())
            .execute(&journal.pool)
            .await
            .is_err()
    );
    assert!(sqlx::query(
        "UPDATE mailbox_attempt_transitions SET event='dispatch' WHERE attempt_id=? AND seq=1"
    )
    .bind(attempt.to_string())
    .execute(&journal.pool)
    .await
    .is_err());
    sqlx::query("DELETE FROM mailbox_attempt_transitions WHERE attempt_id=? AND seq=2")
        .bind(attempt.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal.mailbox_attempt(command).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .prepare_mailbox_attempt(command, attempt, later)
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .record_mailbox_dispatch(command, attempt, later)
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal.recover_mailbox_attempt(command, later).await,
        Err(MailboxJournalError::Incomplete)
    ));
    // The operation marker also makes a missing attempt an error, never fresh work.
    sqlx::query("DELETE FROM mailbox_attempt_transitions WHERE attempt_id=?")
        .bind(other_attempt.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mailbox_attempts WHERE attempt_id=?")
        .bind(other_attempt.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(matches!(
        journal.mailbox_attempt(other).await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert!(matches!(
        journal
            .prepare_mailbox_attempt(other, ProviderAttemptId::new(), later)
            .await,
        Err(MailboxJournalError::Incomplete)
    ));
    assert_eq!(journal.counts().await.unwrap(), baseline);
    journal.pool.close().await;
    println!("mailbox attempt DATA witness: SQLite schema20, atomic original binding and boundary/history rollback; second read-only connection observes committed possible dispatch before any external action; reopen converts once to sticky unknown, prepared stays unchanged, no replacement attempt/redispatch/usage/refund/input ACK/owner/provider/thread work; missing attempt/history refuses without repair");
}
