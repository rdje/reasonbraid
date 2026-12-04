//! Real SQLite/local custody controls; proof input is explicitly synthetic.
use super::*;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{HostCallEvent, HostCallUsage, HostTurnOutcome};

async fn pool(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn bound_host_turn_uncertainty_rollback_retry_and_late_original_resolution() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) = host_calls::active(&stub, "uncertain-late").await;
    let scope = active.scope().scope_id.clone();
    let attempt = active.scope().attempt_id.clone();
    let call = active
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .record_dispatch()
        .await
        .unwrap();
    let call_id = call.hold().call_id.clone();
    drop(call);
    let mut uncertain = active
        .prepare_uncertainty("cleanup/result remains uncertain".into())
        .unwrap();
    let (_, original) = uncertain
        .prepare_resolution(HostTurnOutcome::Completed {
            content: "not yet recorded".into(),
        })
        .unwrap_err()
        .into_parts();
    uncertain = original;
    assert!(!uncertain.recorded());
    let db = pool(&node).await;
    sqlx::query("CREATE TRIGGER reject_unknown_history BEFORE INSERT ON attempt_transitions WHEN NEW.to_status='outcome_unknown' BEGIN SELECT RAISE(FAIL,'synthetic unknown history fault'); END")
        .execute(&db).await.unwrap();
    let before = node.journal().attempt_history(&attempt).await.unwrap();
    assert!(uncertain.record().await.is_err());
    assert!(!uncertain.recorded());
    assert!(node
        .journal()
        .host_budget_closure(&scope)
        .await
        .unwrap()
        .is_some());
    assert_eq!(
        node.journal()
            .attempt_summary(&attempt)
            .await
            .unwrap()
            .status,
        "dispatched"
    );
    assert_eq!(
        node.journal()
            .attempt_history(&attempt)
            .await
            .unwrap()
            .len(),
        before.len()
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    sqlx::query("DROP TRIGGER reject_unknown_history")
        .execute(&db)
        .await
        .unwrap();
    uncertain.record().await.unwrap();
    assert!(uncertain.recorded());
    let first = node.journal().attempt_summary(&attempt).await.unwrap();
    assert_eq!(first.status, "outcome_unknown");
    let evidence: Value = serde_json::from_str(first.evidence.as_ref().unwrap()).unwrap();
    assert_eq!(evidence["host_scope_id"], scope);
    assert_eq!(evidence["reason"], "cleanup/result remains uncertain");
    uncertain.record().await.unwrap();
    assert_eq!(
        node.journal()
            .attempt_summary(&attempt)
            .await
            .unwrap()
            .evidence,
        first.evidence
    );
    assert_eq!(
        node.journal()
            .attempt_history(&attempt)
            .await
            .unwrap()
            .len(),
        before.len() + 1
    );
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    let (_, mut uncertain) = uncertain
        .prepare_resolution(HostTurnOutcome::FailedKnown {
            reason: String::new(),
        })
        .unwrap_err()
        .into_parts();
    assert!(uncertain.recorded());
    uncertain.record().await.unwrap();
    let mut finishing = uncertain
        .prepare_resolution(HostTurnOutcome::Completed {
            content: "synthetic trusted outer proof after cleanup".into(),
        })
        .unwrap();
    assert!(
        finishing.finish().await.is_err(),
        "unresolved inner call still prevents a known terminal"
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    // Independent synthetic trusted proof, never guessed from the outer label.
    node.journal()
        .record_host_call_event(
            &call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(2),
                    output_tokens: None,
                    ..HostCallUsage::default()
                },
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let receipt = finishing.finish().await.unwrap().clone();
    assert_eq!(receipt.measured().calls, Some(1));
    assert_eq!(receipt.measured().input_tokens, Some(2));
    assert_eq!(receipt.measured().output_tokens, None);
    assert_eq!(
        receipt.charge().output_tokens,
        host_calls::parent().output_tokens
    );
    assert_eq!(local.consumed().await, receipt.charge());
    assert_eq!(
        node.journal()
            .attempt_summary(&attempt)
            .await
            .unwrap()
            .status,
        "completed"
    );
    let history = node.journal().attempt_history(&attempt).await.unwrap();
    assert_eq!(history.last().unwrap().from_status, "outcome_unknown");
    assert_eq!(history.last().unwrap().to_status, "completed");
    finishing.finish().await.unwrap();
    assert_eq!(local.consumed().await, receipt.charge());
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
}

#[tokio::test]
async fn bound_host_turn_uncertainty_reopen_preserves_first_unknown_without_refund() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) = host_calls::active(&stub, "uncertain-reopen").await;
    let scope = active.scope().scope_id.clone();
    let attempt = active.scope().attempt_id.clone();
    let mut uncertain = active
        .prepare_uncertainty("original private reason".into())
        .unwrap();
    // Actual existing crash classifier may get there first. Preserve that fact.
    let reopened = Journal::open(node.journal().path()).await.unwrap();
    let report = reopened.recover(UtcTimestamp::now()).await.unwrap();
    assert!(report.safe_to_redeliver.is_empty());
    assert_eq!(report.now_ambiguous.len(), 1);
    let first = reopened.attempt_summary(&attempt).await.unwrap();
    let history = reopened.attempt_history(&attempt).await.unwrap();
    uncertain.record().await.unwrap();
    assert!(uncertain.recorded());
    let after = reopened.attempt_summary(&attempt).await.unwrap();
    assert_eq!(after.status, "outcome_unknown");
    assert_eq!(after.evidence, first.evidence);
    assert_eq!(after.updated_at, first.updated_at);
    assert_eq!(
        reopened.attempt_history(&attempt).await.unwrap().len(),
        history.len()
    );
    drop(uncertain);
    let again = reopened.recover(UtcTimestamp::now()).await.unwrap();
    assert!(again.safe_to_redeliver.is_empty());
    assert_eq!(again.now_ambiguous.len(), 1);
    assert!(reopened
        .host_budget_closure(&scope)
        .await
        .unwrap()
        .is_some());
    assert!(reopened
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(reopened.pending_events().await.unwrap().is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());
}

#[tokio::test]
async fn bound_host_turn_uncertainty_invalid_input_and_changed_snapshot_retain_root() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, mut active) = host_calls::active(&stub, "uncertain-refusal").await;
    let scope = active.scope().clone();
    for reason in [String::new(), "x".repeat(2 * 1024 * 1024)] {
        let (_, original) = active.prepare_uncertainty(reason).unwrap_err().into_parts();
        active = original;
        assert!(node
            .journal()
            .host_budget_closure(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert_eq!(local.consumed().await, host_calls::parent());
    }
    let mut uncertain = active
        .prepare_uncertainty("waiting for proof".into())
        .unwrap();
    let db = pool(&node).await;
    sqlx::query("UPDATE host_budget_scopes SET deadline=? WHERE scope_id=?")
        .bind(
            scope
                .deadline
                .checked_add_millis(1_000)
                .unwrap()
                .to_rfc3339(),
        )
        .bind(&scope.scope_id)
        .execute(&db)
        .await
        .unwrap();
    assert!(uncertain.record().await.is_err());
    assert!(!uncertain.recorded());
    assert!(node
        .journal()
        .host_budget_closure(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(local.consumed().await, host_calls::parent());
    sqlx::query("UPDATE host_budget_scopes SET deadline=? WHERE scope_id=?")
        .bind(scope.deadline.to_rfc3339())
        .bind(&scope.scope_id)
        .execute(&db)
        .await
        .unwrap();
    // An already-proved terminal can never be regressed to uncertainty.
    node.journal()
        .prove_result(
            &scope.attempt_id,
            reasonbraid_node::ProvenStatus::FailedKnown,
            None,
            Some(&json!({"synthetic":"independent known failure"})),
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    assert!(uncertain.record().await.is_err());
    assert!(!uncertain.recorded());
    assert_eq!(
        node.journal()
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "failed_known"
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
}
