//! Actual original context start, without any guest/provider source.
use super::*;
use reasonbraid_node::GuestTaskPhase;

fn handshake(node: &Node) -> reasonbraid_node::HandshakeRequest {
    reasonbraid_node::HandshakeRequest {
        channel_version: 9,
        node_id: node.node_id().into(),
        last_acked_cursor: 0,
        pending_operations: vec![],
        ambiguous_attempts: vec![],
        cert_der: String::new(),
        proof_signature: String::new(),
        nonce: String::new(),
        extensions: None,
    }
}
async fn journal_db(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}
async fn replace_payload(db: &sqlx::SqlitePool, command: &str, raw: &str) {
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(raw)
        .bind(command)
        .execute(db)
        .await
        .unwrap();
}

#[tokio::test]
async fn original_context_start_keeps_once_cut_session_input_and_real_dispatch_custody() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
    let server = TestServer::start(&pool).await;
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"context-start-owner"}),
    )
    .await;
    let (_fixture, node) = enrolled_node(&http, &server, &owner, true).await;

    for case in ["payload", "fence", "cancel", "cut"] {
        let thread = assigned(&http, &server, &owner, &node).await;
        let (local, mut task) = prepared(
            &node,
            &thread,
            WorkKind::Contribute,
            if case == "cut" { 3 } else { 20 },
        )
        .await;
        task.capture_context().await.unwrap();
        let scope = task.scope().clone();
        let frozen = task.run().unwrap().encoded_payload().to_vec();
        let mut attachment = task.attach().unwrap();
        assert_eq!(attachment.phase(), GuestTaskPhase::Prepared);
        assert!(attachment.start_elapsed().is_none());
        let db = journal_db(&node).await;
        match case {
            "payload" => {
                let command = scope.binding["command_id"].as_str().unwrap();
                let raw: String =
                    sqlx::query_scalar("SELECT payload FROM commands WHERE command_id=?")
                        .bind(command)
                        .fetch_one(&db)
                        .await
                        .unwrap();
                let mut changed: Value = serde_json::from_str(&raw).unwrap();
                changed["objective"] = json!("replace goal after capture");
                replace_payload(&db, command, &changed.to_string()).await;
                assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
                assert!(matches!(
                    attachment.start_error(),
                    Some(Error::Admission(_))
                ));
                replace_payload(&db, command, &raw).await;
                // Repair cannot reset the first failed start or consume a retry.
                assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
                assert!(matches!(
                    attachment.start_error(),
                    Some(Error::Admission(_))
                ));
            }
            "fence" => {
                node.channel().handshake(&handshake(&node)).await.unwrap();
                assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
                assert!(matches!(
                    attachment.start_error(),
                    Some(Error::Context(ThreadContextError::SessionChanged))
                ));
                assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
            }
            "cancel" => {
                let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
                assert!(
                    tokio::time::timeout(Duration::from_millis(40), attachment.begin())
                        .await
                        .is_err()
                );
                assert_eq!(attachment.phase(), GuestTaskPhase::Starting);
                assert!(attachment.start_error().is_none());
                assert!(attachment.start_elapsed().is_some());
                writer.rollback().await.unwrap();
                assert_eq!(attachment.begin().await, GuestTaskPhase::Starting);
                assert!(attachment.start_error().is_none());
            }
            "cut" => {
                let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
                assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
                assert!(matches!(attachment.start_error(), Some(Error::Deadline)));
                writer.rollback().await.unwrap();
                assert_eq!(attachment.begin().await, GuestTaskPhase::StartFailed);
            }
            _ => unreachable!(),
        }
        assert_eq!(attachment.scope().scope_id, scope.scope_id);
        assert_eq!(attachment.run().encoded_payload(), frozen);
        still_prepared(&node, &local, attachment.prepared_task().unwrap()).await;
        let retained = attachment.into_active().unwrap_err();
        assert_eq!(retained.scope().scope_id, scope.scope_id);
        assert!(retained.active_task().is_none());
        db.close().await;
    }

    let thread = assigned(&http, &server, &owner, &node).await;
    let (local, task) = prepared(&node, &thread, WorkKind::Contribute, 20).await;
    let scope = task.scope().clone();
    let (error, mut task) = task.attach().unwrap_err().into_parts();
    assert!(matches!(error, Error::NotCaptured));
    assert_eq!(task.scope().scope_id, scope.scope_id);
    still_prepared(&node, &local, &task).await;
    task.capture_context().await.unwrap();
    let frozen = task.run().unwrap().encoded_payload().to_vec();
    let mut attachment = task.attach().unwrap();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    let elapsed = attachment.start_elapsed().unwrap();
    assert_eq!(attachment.begin().await, GuestTaskPhase::Active);
    assert!(attachment.start_elapsed().unwrap() >= elapsed);
    assert!(attachment.start_error().is_none());
    assert!(attachment.prepared_task().is_none());
    assert_eq!(attachment.scope().scope_id, scope.scope_id);
    assert_eq!(attachment.run().encoded_payload(), frozen);
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "dispatched"
    );
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    let active = attachment.into_active().unwrap();
    active.check_original().await.unwrap();
    assert_eq!(active.scope().scope_id, scope.scope_id);
    assert_eq!(active.run().encoded_payload(), frozen);
    assert_eq!(active.turn().parent().dimensions, local.consumed().await);
    assert!(reasonbraid_node::GuestTaskRun::try_from(&active.run().request()).is_err());

    let db = journal_db(&node).await;
    let command = scope.binding["command_id"].as_str().unwrap();
    let raw: String = sqlx::query_scalar("SELECT payload FROM commands WHERE command_id=?")
        .bind(command)
        .fetch_one(&db)
        .await
        .unwrap();
    let mut changed: Value = serde_json::from_str(&raw).unwrap();
    changed["subject"] = json!("later active replacement");
    replace_payload(&db, command, &changed.to_string()).await;
    assert!(matches!(
        active.check_original().await,
        Err(Error::Admission(_))
    ));
    assert_eq!(active.run().encoded_payload(), frozen);
    replace_payload(&db, command, &raw).await;
    active.check_original().await.unwrap();
    let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(40), active.check_original())
            .await
            .is_err()
    );
    writer.rollback().await.unwrap();
    active.check_original().await.unwrap();
    node.channel().handshake(&handshake(&node)).await.unwrap();
    assert!(matches!(
        active.check_original().await,
        Err(Error::Context(ThreadContextError::SessionChanged))
    ));
    assert_eq!(active.run().encoded_payload(), frozen);
    assert_eq!(active.turn().parent().dimensions, local.consumed().await);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    let returned = active.into_turn();
    assert_eq!(returned.scope().scope_id, scope.scope_id);
    db.close().await;
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
