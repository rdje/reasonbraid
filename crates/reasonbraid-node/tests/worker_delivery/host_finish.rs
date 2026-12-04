//! Actual Node/SQLite/local ledger; no producer/model or central issuer.
use super::*;
use reasonbraid_node::{HostCallEvent, HostTurnOutcome};

async fn pool(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn bound_host_turn_finish_durable_before_local_and_exact_retry() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) = host_calls::active(&stub, "finish-durable").await;
    let scope = active.scope().scope_id.clone();
    let operation = active.scope().binding["operation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let db = pool(&node).await;
    sqlx::query("CREATE TRIGGER reject_host_terminal_link BEFORE INSERT ON host_turn_finalizations BEGIN SELECT RAISE(FAIL,'synthetic late terminal fault'); END")
        .execute(&db).await.unwrap();
    let mut finishing = active
        .prepare_finish(HostTurnOutcome::Completed {
            content: "host\0done".into(),
        })
        .unwrap();
    let seconds = finishing.whole_turn_seconds();
    assert!(seconds >= 1);
    assert!(finishing.finish().await.is_err());
    assert!(!finishing.locally_settled());
    assert!(finishing.receipt().is_none());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node
        .journal()
        .host_budget_closure(&scope)
        .await
        .unwrap()
        .is_some());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    sqlx::query("DROP TRIGGER reject_host_terminal_link")
        .execute(&db)
        .await
        .unwrap();
    let first = finishing.finish().await.unwrap().clone();
    assert_eq!(first.whole_turn_seconds(), seconds);
    assert_eq!(first.measured().calls, Some(0));
    assert_eq!(first.measured().input_tokens, Some(0));
    assert_eq!(first.measured().output_tokens, Some(0));
    assert_eq!(first.measured().wall_clock_seconds, Some(seconds));
    assert!(finishing.locally_settled());
    assert_eq!(local.consumed().await, first.charge());
    assert_eq!(first.event().payload["content"], "host\u{fffd}done");
    assert_eq!(first.event().payload["nul_positions"], json!([[4, 1]]));
    assert_eq!(first.event().payload["usage"]["calls"], 0);
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    let other = BudgetDimensions {
        calls: Some(1),
        input_tokens: Some(5),
        output_tokens: Some(5),
        wall_clock_seconds: Some(5),
    };
    local.try_reserve(&other).await.unwrap();
    let before = local.consumed().await;
    let replay = finishing.finish().await.unwrap();
    assert_eq!(replay.event().event_id, first.event().event_id);
    assert_eq!(replay.event().payload, first.event().payload);
    assert_eq!(replay.recorded_at(), first.recorded_at());
    assert_eq!(
        local.consumed().await,
        before,
        "duplicate finish must not subtract a second original hold"
    );
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    node.deliver_journaled_event(&operation, &first.event().event_id, &first.event().payload)
        .await
        .unwrap();
    assert_eq!(stub.events().len(), 1);
    assert_eq!(
        stub.events()[0].channel_version,
        HOST_TERMINAL_REPORT_VERSION
    );
    assert_eq!(stub.events()[0].payload, first.event().payload);
}

#[tokio::test]
async fn bound_host_turn_finish_unresolved_refusal_then_late_unused_proof() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, active) = host_calls::active(&stub, "finish-unresolved").await;
    let pending = active.reserve_call(host_calls::one()).await.unwrap();
    let id = pending.hold().call_id.clone();
    drop(pending);
    let scope = active.scope().scope_id.clone();
    let mut finishing = active
        .prepare_finish(HostTurnOutcome::FailedKnown {
            reason: "known outer refusal".into(),
        })
        .unwrap();
    let seconds = finishing.whole_turn_seconds();
    assert!(finishing.finish().await.is_err());
    assert!(node
        .journal()
        .host_budget_closure(&scope)
        .await
        .unwrap()
        .is_some());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    // Synthetic independent trusted storage proof, not a caller override on the finisher.
    node.journal()
        .record_host_call_event(
            &id,
            &HostCallEvent::Unused {
                reason: "synthetic independent unused proof".into(),
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let receipt = finishing.finish().await.unwrap().clone();
    assert_eq!(receipt.whole_turn_seconds(), seconds);
    assert_eq!(receipt.measured().calls, Some(0));
    assert_eq!(local.consumed().await, receipt.charge());
    assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
}

#[tokio::test]
async fn bound_host_turn_finish_input_and_snapshot_refusal_preserve_original_root() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, mut active) = host_calls::active(&stub, "finish-refusal").await;
    let scope = active.scope().clone();
    for outcome in [
        HostTurnOutcome::FailedKnown {
            reason: String::new(),
        },
        HostTurnOutcome::Completed {
            content: "x".repeat(2 * 1024 * 1024),
        },
    ] {
        let (_error, original) = active.prepare_finish(outcome).unwrap_err().into_parts();
        active = original;
        assert_eq!(active.scope().scope_id, scope.scope_id);
        assert!(node
            .journal()
            .host_budget_closure(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert_eq!(local.consumed().await, host_calls::parent());
    }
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
    let mut finishing = active
        .prepare_finish(HostTurnOutcome::Completed {
            content: "done".into(),
        })
        .unwrap();
    assert!(finishing.finish().await.is_err());
    assert!(node
        .journal()
        .host_budget_closure(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    sqlx::query("UPDATE host_budget_scopes SET deadline=? WHERE scope_id=?")
        .bind(scope.deadline.to_rfc3339())
        .bind(&scope.scope_id)
        .execute(&db)
        .await
        .unwrap();
    let receipt = finishing.finish().await.unwrap().clone();
    assert_eq!(local.consumed().await, receipt.charge());
}
