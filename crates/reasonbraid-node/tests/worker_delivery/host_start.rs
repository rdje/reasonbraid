//! Start the original owned outer turn; no producer/model is launched.
use super::*;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{HostBudgetLimits, PreparedHostTurn};
use std::sync::Arc;

fn parent() -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(100),
        output_tokens: Some(100),
        wall_clock_seconds: Some(60),
    }
}
pub(super) async fn prepared(
    stub: &StubControlPlane,
    tag: &str,
) -> (Fixture, Node, Arc<LocalBudget>, PreparedHostTurn) {
    let (fixture, node) = node_at(stub, tag).await;
    node.reconcile().await.unwrap();
    let command =
        seed_with_reservation(node.journal(), tag, serde_json::to_value(parent()).unwrap()).await;
    let now = Utc::now();
    let operation = node
        .journal()
        .ensure_operation(&command, now.into())
        .await
        .unwrap()
        .operation_id;
    node.journal()
        .prepare_attempt("patt_host_start", &operation, now.into())
        .await
        .unwrap();
    let local = Arc::new(LocalBudget::new(parent()));
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        },
        64,
        64,
    )
    .unwrap();
    let owner = node
        .prepare_host_turn(
            "patt_host_start",
            limits,
            (now + chrono::Duration::seconds(20)).into(),
            local.clone(),
        )
        .await
        .unwrap();
    (fixture, node, local, owner)
}

#[tokio::test]
async fn bound_host_start_commits_original_marker_or_retains_refused_custody() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, owner) = prepared(&stub, "host-start-positive").await;
    let scope = owner.scope().clone();
    let original_parent = owner.parent().clone();
    let active = owner.begin().await.unwrap();
    assert_eq!(active.node_id(), node.node_id());
    assert_eq!(active.scope().scope_id, scope.scope_id);
    assert_eq!(active.scope().binding, scope.binding);
    assert_eq!(active.parent(), &original_parent);
    assert!(!active.elapsed().is_zero());
    assert_eq!(
        local.consumed().await,
        original_parent.dimensions,
        "no second debit or refund"
    );
    let attempt = node
        .journal()
        .attempt_summary("patt_host_start")
        .await
        .unwrap();
    assert_eq!(attempt.status, "dispatched");
    let history = node
        .journal()
        .attempt_history("patt_host_start")
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].to_status, "dispatched");
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    let recovery = node.journal().recover(UtcTimestamp::now()).await.unwrap();
    assert!(recovery
        .now_ambiguous
        .iter()
        .any(|attempt| attempt.attempt_id == "patt_host_start"));
    assert_eq!(
        node.journal()
            .attempt_summary("patt_host_start")
            .await
            .unwrap()
            .status,
        "outcome_unknown"
    );
    assert_eq!(
        local.consumed().await,
        original_parent.dimensions,
        "recovery retains whole parent"
    );
    drop(active);

    for case in [
        "offline",
        "stale-clock",
        "changed-epoch",
        "missing-epoch",
        "negative-epoch",
        "changed-decision",
        "changed-parent",
        "closed",
        "changed-snapshot",
        "already-dispatched",
    ] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, owner) = prepared(&stub, case).await;
        let scope_id = owner.scope().scope_id.clone();
        let original_binding = owner.scope().binding.clone();
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        let command_id = owner.scope().binding["command_id"].as_str().unwrap();
        let mut stub = Some(stub);
        match case {
            "offline" => {
                drop(stub.take());
                assert!(node.reconcile().await.is_err());
            }
            "stale-clock" => {
                sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms','61000') ON CONFLICT(key) DO UPDATE SET value=excluded.value")
                .execute(&pool).await.unwrap();
            }
            "changed-epoch" => {
                node.journal()
                    .set_revocation_epoch_for(TENANT, 8)
                    .await
                    .unwrap();
            }
            "missing-epoch" => {
                sqlx::query("DELETE FROM tenant_epochs")
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "negative-epoch" => {
                sqlx::query("UPDATE tenant_epochs SET epoch=-1")
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "changed-decision" => {
                sqlx::query("UPDATE commands SET policy_digest='new-approval' WHERE command_id=?")
                    .bind(command_id)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "changed-parent" => {
                sqlx::query("UPDATE commands SET payload=json_set(payload,'$.reservation.reservation_id','res_changed') WHERE command_id=?")
                .bind(command_id).execute(&pool).await.unwrap();
            }
            "closed" => {
                node.journal()
                    .close_host_budget_scope(&scope_id, UtcTimestamp::now())
                    .await
                    .unwrap();
            }
            "changed-snapshot" => {
                sqlx::query("UPDATE host_budget_scopes SET calls=calls+1 WHERE scope_id=?")
                    .bind(&scope_id)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "already-dispatched" => {
                node.journal()
                    .record_dispatch("patt_host_start", None, UtcTimestamp::now())
                    .await
                    .unwrap();
            }
            _ => unreachable!(),
        }
        let original = node
            .journal()
            .attempt_summary("patt_host_start")
            .await
            .unwrap();
        let history = node
            .journal()
            .attempt_history("patt_host_start")
            .await
            .unwrap();
        let error = owner.begin().await.expect_err(case);
        let (_error, custody) = error.into_parts();
        assert_eq!(custody.node_id(), node.node_id());
        assert_eq!(custody.scope().scope_id, scope_id);
        assert_eq!(custody.scope().binding, original_binding);
        assert_eq!(custody.parent().dimensions, parent());
        assert_eq!(
            local.consumed().await,
            parent(),
            "{case} must retain original root"
        );
        assert_eq!(
            node.journal()
                .attempt_summary("patt_host_start")
                .await
                .unwrap(),
            original,
            "{case}"
        );
        assert_eq!(
            node.journal()
                .attempt_history("patt_host_start")
                .await
                .unwrap(),
            history,
            "{case}"
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        if let Some(stub) = stub {
            assert!(stub.events().is_empty());
        }
        drop(custody);
        assert_eq!(
            local.consumed().await,
            parent(),
            "drop after {case} is no unused proof"
        );
        pool.close().await;
    }
}
