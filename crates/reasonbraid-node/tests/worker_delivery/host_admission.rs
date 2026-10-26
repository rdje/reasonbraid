//! Fresh preparation is distinct from an actual trusted producer dispatch.
use super::*;
use std::sync::Arc;

use reasonbraid_node::HostBudgetLimits;

fn parent() -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(100),
        output_tokens: Some(100),
        wall_clock_seconds: Some(60),
    }
}

fn limits() -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        },
        64,
        64,
    )
    .unwrap()
}

async fn pool(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn prepared_host_admission_binds_one_parent_or_refuses_without_partial_writes() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node) = node_at(&stub, "host-admission-positive").await;
    node.reconcile().await.unwrap();
    let command = seed_with_reservation(
        node.journal(),
        "host-admission",
        serde_json::to_value(parent()).unwrap(),
    )
    .await;
    let now = Utc::now();
    let operation = node
        .journal()
        .ensure_operation(&command, now)
        .await
        .unwrap()
        .operation_id;
    node.journal()
        .prepare_attempt("patt_admitted", &operation, now)
        .await
        .unwrap();
    let original = node
        .journal()
        .attempt_summary("patt_admitted")
        .await
        .unwrap();
    let local = Arc::new(LocalBudget::new(parent()));
    let deadline = now + chrono::Duration::seconds(20);
    let (left, right) = tokio::join!(
        node.prepare_host_turn("patt_admitted", limits(), deadline, local.clone()),
        node.prepare_host_turn("patt_admitted", limits(), deadline, local.clone())
    );
    assert_eq!(usize::from(left.is_ok()) + usize::from(right.is_ok()), 1);
    let owner = left.or(right).unwrap();
    assert_eq!(owner.node_id(), node.node_id());
    assert_eq!(owner.scope().attempt_id, "patt_admitted");
    assert_eq!(owner.scope().binding["command_id"], command);
    assert_eq!(owner.scope().binding["operation_id"], operation);
    assert_eq!(owner.scope().binding["tenant_id"], TENANT);
    assert_eq!(owner.parent().dimensions, parent());
    assert_eq!(owner.scope().limits, limits());
    assert_eq!(
        local.consumed().await,
        parent(),
        "root held, not smaller inner maxima"
    );
    assert_eq!(
        node.journal()
            .attempt_summary("patt_admitted")
            .await
            .unwrap(),
        original
    );
    node.journal()
        .prepare_attempt("patt_second_prepared", &operation, now)
        .await
        .unwrap();
    assert!(
        node.prepare_host_turn("patt_second_prepared", limits(), deadline, local.clone())
            .await
            .is_err(),
        "another prepared attempt cannot renew the physical operation allowance"
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    drop(owner);
    assert_eq!(
        local.consumed().await,
        parent(),
        "drop does not imply unused/refund"
    );

    for case in [
        "offline",
        "missing-decision",
        "stale",
        "future",
        "epoch-mismatch",
        "missing-epoch",
        "negative-epoch",
        "unbounded-parent",
        "local-cap",
        "unbounded-local",
        "past-deadline",
        "too-large",
        "existing-scope",
        "prior-dispatch",
    ] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node) = node_at(&stub, case).await;
        if case != "offline" {
            node.reconcile().await.unwrap();
        }
        let mut dimensions = serde_json::to_value(parent()).unwrap();
        if case == "unbounded-parent" {
            dimensions.as_object_mut().unwrap().remove("output_tokens");
        }
        let command = seed_with_reservation(node.journal(), case, dimensions).await;
        let now = Utc::now();
        let operation = node
            .journal()
            .ensure_operation(&command, now)
            .await
            .unwrap()
            .operation_id;
        node.journal()
            .prepare_attempt("patt_refused", &operation, now)
            .await
            .unwrap();
        let original = node
            .journal()
            .attempt_summary("patt_refused")
            .await
            .unwrap();
        let history = node
            .journal()
            .attempt_history("patt_refused")
            .await
            .unwrap();
        let pool = pool(&node).await;
        match case {
            "missing-decision" => {
                sqlx::query("UPDATE commands SET policy_digest=NULL WHERE command_id=?")
                    .bind(&command)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "stale" | "future" => {
                let date = if case == "stale" {
                    now - chrono::Duration::seconds(reasonbraid_core::CACHED_ALLOW_TTL_SECONDS + 1)
                } else {
                    now + chrono::Duration::hours(1)
                };
                sqlx::query("UPDATE commands SET decided_at=? WHERE command_id=?")
                    .bind(date.to_rfc3339())
                    .bind(&command)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "epoch-mismatch" => {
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
            "existing-scope" => {
                node.journal()
                    .record_host_budget_scope(
                        "patt_refused",
                        limits(),
                        now + chrono::Duration::seconds(20),
                        now,
                    )
                    .await
                    .unwrap();
            }
            "prior-dispatch" => {
                node.journal()
                    .prepare_attempt("patt_prior", &operation, now)
                    .await
                    .unwrap();
                node.journal()
                    .record_dispatch("patt_prior", None, now)
                    .await
                    .unwrap();
            }
            _ => {}
        }
        let local = Arc::new(LocalBudget::new(match case {
            "local-cap" => BudgetDimensions {
                calls: Some(0),
                ..parent()
            },
            "unbounded-local" => BudgetDimensions {
                output_tokens: None,
                ..parent()
            },
            _ => parent(),
        }));
        let deadline = if case == "past-deadline" {
            now - chrono::Duration::seconds(1)
        } else {
            now + chrono::Duration::seconds(20)
        };
        let requested = if case == "too-large" {
            HostBudgetLimits::new(
                BudgetDimensions {
                    calls: Some(4),
                    ..parent()
                },
                64,
                64,
            )
            .unwrap()
        } else {
            limits()
        };
        let result = node
            .prepare_host_turn("patt_refused", requested, deadline, local.clone())
            .await;
        assert!(result.is_err(), "{case} must refuse, got {result:?}");
        assert_eq!(
            local.consumed().await,
            BudgetDimensions::default(),
            "{case} must not debit local headroom"
        );
        assert_eq!(
            node.journal()
                .attempt_summary("patt_refused")
                .await
                .unwrap(),
            original,
            "{case}"
        );
        assert_eq!(
            node.journal()
                .attempt_history("patt_refused")
                .await
                .unwrap(),
            history,
            "{case}"
        );
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_budget_scopes")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            count,
            if case == "existing-scope" { 1 } else { 0 },
            "{case} has no partial scope"
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        pool.close().await;
    }
}
