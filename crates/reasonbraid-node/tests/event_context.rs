//! Original event identity and channel context, without a network/provider.
use chrono::{Duration, Utc};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{CommandInput, Journal, JournalError, ResultEvent};
use serde_json::{json, Value};

async fn operation(journal: &Journal, tag: &str) -> String {
    journal
        .record_command(
            &CommandInput {
                command_id: tag,
                tenant_id: "tenant",
                thread_id: "thread",
                payload: &json!({}),
                authz_ref: None,
                policy_digest: None,
                decided_at: None,
                revocation_epoch: None,
                server_cursor: "1",
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    journal
        .ensure_operation(tag, UtcTimestamp::now())
        .await
        .unwrap()
        .operation_id
}

#[tokio::test]
async fn event_context_preserves_original_emission_and_refuses_conflicting_replay() {
    let fixture = Fixture::create("journal-tests", "event-context").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    let op = operation(&journal, "context").await;
    let now = Utc::now();
    let original = json!({"kind":"work_result","command_id":"context","content":"original"});
    assert!(
        !journal
            .record_outgoing_event("event-context", &op, &original, now.into())
            .await
            .unwrap()
            .already_known
    );
    assert!(
        journal
            .record_outgoing_event(
                "event-context",
                &op,
                &json!({"kind":"work_result","command_id":"context","content":"changed"}),
                (now + Duration::seconds(1)).into()
            )
            .await
            .is_err(),
        "a changed payload is not an idempotent replay of the original event"
    );
    let other_op = operation(&journal, "other-context").await;
    assert!(matches!(
        journal
            .record_outgoing_event("event-context", &other_op, &original, now.into())
            .await,
        Err(JournalError::EventConflict { .. })
    ));
    let saved = journal.outgoing_event("event-context").await.unwrap();
    assert_eq!(
        saved.channel_version,
        Some(reasonbraid_node::CHANNEL_VERSION)
    );
    assert_eq!(saved.operation_id, op);
    assert_eq!(
        serde_json::from_str::<Value>(&saved.payload).unwrap(),
        original
    );
    assert!(
        journal
            .record_outgoing_event(
                "event-context",
                &op,
                &original,
                (now + Duration::days(1)).into()
            )
            .await
            .unwrap()
            .already_known
    );
    assert_eq!(
        journal.outgoing_event("event-context").await.unwrap(),
        saved
    );
    assert!(matches!(
        journal.outgoing_event("missing").await,
        Err(JournalError::NotFound { what: "event", .. })
    ));

    // Independent writers serialize one original emission, not two conflicting successes.
    let other = Journal::open(&path).await.unwrap();
    let left_body = json!({"note":"left"});
    let right_body = json!({"note":"right"});
    let (left, right) = tokio::join!(
        journal.record_outgoing_event("raced-context", &op, &left_body, now.into()),
        other.record_outgoing_event("raced-context", &op, &right_body, now.into()),
    );
    let winner = match (left, right) {
        (Ok(record), Err(JournalError::EventConflict { .. })) => {
            assert!(!record.already_known);
            left_body
        }
        (Err(JournalError::EventConflict { .. }), Ok(record)) => {
            assert!(!record.already_known);
            right_body
        }
        result => panic!("unexpected collision result: {result:?}"),
    };
    assert_eq!(
        serde_json::from_str::<Value>(
            &journal
                .outgoing_event("raced-context")
                .await
                .unwrap()
                .payload
        )
        .unwrap(),
        winner
    );
    drop(other);

    for (tag, completed) in [
        ("atomic-completed-context", true),
        ("atomic-failed-context", false),
    ] {
        let op = operation(&journal, tag).await;
        journal.prepare_attempt(tag, &op, now.into()).await.unwrap();
        journal
            .record_dispatch(tag, None, now.into())
            .await
            .unwrap();
        let event = ResultEvent {
            event_id: tag.into(),
            payload: json!({"kind":if completed {"work_result"} else {"work_failed"},"attempt_id":tag}),
        };
        if completed {
            journal
                .record_completed_with_event(tag, None, &event, now.into())
                .await
                .unwrap();
        } else {
            journal
                .record_failed_known_with_event(tag, None, &event, now.into())
                .await
                .unwrap();
        }
        let recorded = journal.outgoing_event(tag).await.unwrap();
        assert_eq!(recorded.operation_id, op);
        assert_eq!(
            recorded.channel_version,
            Some(reasonbraid_node::CHANNEL_VERSION)
        );
        assert_eq!(
            serde_json::from_str::<Value>(&recorded.payload).unwrap(),
            event.payload
        );
    }

    // Exact old-writer INSERT shape on expanded schema, not an old-binary claim.
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::query("INSERT INTO outgoing_events(event_id,operation_id,payload,emitted_at) SELECT 'unversioned-context',operation_id,payload,emitted_at FROM outgoing_events WHERE event_id='event-context'")
        .execute(&pool).await.unwrap();
    pool.close().await;
    let unversioned = journal.outgoing_event("unversioned-context").await.unwrap();
    assert_eq!(unversioned.channel_version, None);
    assert!(
        journal
            .record_outgoing_event("unversioned-context", &op, &original, now.into())
            .await
            .unwrap()
            .already_known
    );
    assert_eq!(
        journal.outgoing_event("unversioned-context").await.unwrap(),
        unversioned,
        "replay cannot manufacture missing original channel context"
    );
    journal
        .acknowledge_event("event-context", "c1", now.into())
        .await
        .unwrap();
    assert!(!journal
        .pending_events()
        .await
        .unwrap()
        .iter()
        .any(|event| event.event_id == "event-context"));
    assert_eq!(
        journal
            .emitted_events()
            .await
            .unwrap()
            .into_iter()
            .find(|event| event.event_id == "event-context")
            .unwrap(),
        saved
    );
    drop(journal);
    let reopened = Journal::open(&path).await.unwrap();
    assert_eq!(
        reopened.outgoing_event("event-context").await.unwrap(),
        saved
    );
    assert_eq!(
        reopened
            .outgoing_event("unversioned-context")
            .await
            .unwrap(),
        unversioned
    );
    assert!(reopened
        .record_outgoing_event("event-context", &other_op, &original, now.into())
        .await
        .is_err());
}
