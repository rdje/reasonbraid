use super::*;
use reasonbraid_core::{AgentRoleId, NodeId, TenantId};

#[tokio::test]
async fn controller_claim_is_atomic_and_first_empty_is_immutable_across_reopen() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-controller", "journal").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let other = Journal::open(&path).await.unwrap();
    let writer = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let context = MailboxClaimContext {
        tenant_id: TenantId::new(),
        recipient_role: AgentRoleId::new(),
        node_id: NodeId::new().to_string(),
        lease_epoch: 7,
    };
    let now = Utc::now();
    let (a, b) = tokio::join!(
        journal.prepare_mailbox_controller_claim(RequestId::new(), &context, now),
        other.prepare_mailbox_controller_claim(RequestId::new(), &context, now)
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a, b);
    let spare = RequestId::new();
    journal
        .prepare_mailbox_claim(spare, &context, now)
        .await
        .unwrap();
    assert!(
        sqlx::query("INSERT INTO mailbox_controller_claims(request_id) VALUES(?)")
            .bind(spare.to_string())
            .execute(&writer)
            .await
            .is_err()
    );
    let auth = AuthorizationRecordId::new();
    assert_eq!(
        journal
            .record_mailbox_controller_empty(a.request_id, auth, now, false, now)
            .await
            .unwrap(),
        MailboxRecorded::New
    );
    assert_eq!(
        journal
            .record_mailbox_controller_empty(
                a.request_id,
                auth,
                now,
                true,
                now + chrono::TimeDelta::seconds(1)
            )
            .await
            .unwrap(),
        MailboxRecorded::Existing
    );
    assert!(matches!(
        journal
            .record_mailbox_controller_empty(
                a.request_id,
                AuthorizationRecordId::new(),
                now,
                false,
                now
            )
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let stored: (String, i64, String) = sqlx::query_as("SELECT empty_authorization_id,empty_replayed,empty_recorded_at FROM mailbox_controller_claims WHERE request_id=?")
        .bind(a.request_id.to_string()).fetch_one(&writer).await.unwrap();
    assert_eq!(stored, (auth.to_string(), 0, now.to_rfc3339()));
    assert!(sqlx::query(
        "UPDATE mailbox_controller_claims SET empty_replayed=1 WHERE request_id=?"
    )
    .bind(a.request_id.to_string())
    .execute(&writer)
    .await
    .is_err());
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    drop(journal);
    drop(other);
    let journal = Journal::open(&path).await.unwrap();
    assert!(journal.mailbox_controller_claim().await.unwrap().is_none());
    assert!(matches!(
        journal
            .prepare_mailbox_controller_claim(a.request_id, &context, now)
            .await,
        Err(MailboxJournalError::Conflict)
    ));
    let next = journal
        .prepare_mailbox_controller_claim(RequestId::new(), &context, now)
        .await
        .unwrap();
    assert_ne!(next.request_id, a.request_id);
    assert_eq!(
        journal.mailbox_controller_claim().await.unwrap().unwrap(),
        next
    );
    writer.close().await;
}
