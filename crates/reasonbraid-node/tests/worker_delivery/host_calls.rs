//! Fresh typed call custody composes existing conservative journal facts.
use super::*;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_node::{ActiveHostTurn, HostBudgetLimits, HostCallEvent, HostCallUsage};
use std::sync::Arc;

pub(super) fn parent() -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(100),
        output_tokens: Some(100),
        wall_clock_seconds: Some(60),
    }
}
fn scope_limits() -> HostBudgetLimits {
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
pub(super) fn one() -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(10),
            output_tokens: Some(10),
            wall_clock_seconds: Some(10),
        },
        32,
        32,
    )
    .unwrap()
}
pub(super) async fn active(
    stub: &StubControlPlane,
    tag: &str,
) -> (Fixture, Node, Arc<LocalBudget>, ActiveHostTurn) {
    active_with_limits(stub, tag, scope_limits()).await
}

pub(super) async fn active_with_limits(
    stub: &StubControlPlane,
    tag: &str,
    limits: HostBudgetLimits,
) -> (Fixture, Node, Arc<LocalBudget>, ActiveHostTurn) {
    active_with_budgets(stub, tag, parent(), limits).await
}

pub(super) async fn active_with_budgets(
    stub: &StubControlPlane,
    tag: &str,
    reservation: BudgetDimensions,
    limits: HostBudgetLimits,
) -> (Fixture, Node, Arc<LocalBudget>, ActiveHostTurn) {
    let (fixture, node, local, prepared) =
        prepared_with_budgets(stub, tag, reservation, limits).await;
    let active = prepared.begin().await.unwrap();
    (fixture, node, local, active)
}

pub(super) async fn prepared_with_budgets(
    stub: &StubControlPlane,
    tag: &str,
    reservation: BudgetDimensions,
    limits: HostBudgetLimits,
) -> (
    Fixture,
    Node,
    Arc<LocalBudget>,
    reasonbraid_node::PreparedHostTurn,
) {
    prepared_with_cut(
        stub,
        tag,
        reservation,
        limits,
        std::time::Duration::from_secs(20),
    )
    .await
}

pub(super) async fn prepared_with_cut(
    stub: &StubControlPlane,
    tag: &str,
    reservation: BudgetDimensions,
    limits: HostBudgetLimits,
    lifetime: std::time::Duration,
) -> (
    Fixture,
    Node,
    Arc<LocalBudget>,
    reasonbraid_node::PreparedHostTurn,
) {
    let (fixture, node) = node_at(stub, tag).await;
    node.reconcile().await.unwrap();
    let command = seed_with_reservation(
        node.journal(),
        tag,
        serde_json::to_value(reservation).unwrap(),
    )
    .await;
    let now = UtcTimestamp::now();
    let operation = node
        .journal()
        .ensure_operation(&command, now)
        .await
        .unwrap()
        .operation_id;
    node.journal()
        .prepare_attempt("patt_bound_calls", &operation, now)
        .await
        .unwrap();
    let local = Arc::new(LocalBudget::new(reservation));
    let prepared = node
        .prepare_host_turn(
            "patt_bound_calls",
            limits,
            now.checked_add_duration(lifetime).unwrap(),
            local.clone(),
        )
        .await
        .unwrap();
    (fixture, node, local, prepared)
}

#[tokio::test]
async fn bound_host_calls_preserve_original_custody_caps_and_fresh_dispatch() {
    let stub = StubControlPlane::start().await;
    let (_fixture, node, local, turn) = active(&stub, "bound-calls-positive").await;
    let first = turn.reserve_call(one()).await.unwrap();
    let second = turn.reserve_call(one()).await.unwrap();
    assert_eq!(first.hold().scope_id, turn.scope().scope_id);
    assert_eq!(first.hold().maximum, one());
    assert_ne!(first.hold().call_id, second.hold().call_id);
    assert!(
        turn.reserve_call(one()).await.is_err(),
        "no third call beyond aggregate cap"
    );
    let dispatched = first.record_dispatch().await.unwrap();
    assert!(std::ptr::eq(dispatched.turn(), &turn));
    assert_eq!(dispatched.dispatch_fact().sequence, 0);
    assert_eq!(dispatched.dispatch_fact().event, HostCallEvent::Dispatch);
    assert_eq!(
        node.journal()
            .host_call_facts(&dispatched.hold().call_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        local.consumed().await,
        parent(),
        "inner allocation/marker does not debit/refund root twice"
    );
    // Low-level marker data is not a source of new typed dispatch custody.
    let second_id = second.hold().call_id.clone();
    node.journal()
        .record_host_call_event(&second_id, &HostCallEvent::Dispatch, UtcTimestamp::now())
        .await
        .unwrap();
    let (_error, second) = second.record_dispatch().await.unwrap_err().into_parts();
    assert_eq!(second.hold().call_id, second_id);
    assert!(std::ptr::eq(second.turn(), &turn));
    assert_eq!(
        node.journal()
            .host_call_facts(&second_id)
            .await
            .unwrap()
            .len(),
        1
    );
    drop(second);
    node.journal()
        .close_host_budget_scope(&turn.scope().scope_id, UtcTimestamp::now())
        .await
        .unwrap();
    node.journal()
        .set_revocation_epoch_for(TENANT, 8)
        .await
        .unwrap();
    assert!(turn.reserve_call(one()).await.is_err());
    // Late trusted data must remain recordable after closure/revocation. This
    // supplies synthetic evidence; no provider-origin qualification is asserted.
    let id = &dispatched.hold().call_id;
    node.journal()
        .record_host_call_event(
            id,
            &HostCallEvent::OutcomeUnknown {
                reason: "waiting for proof".into(),
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    node.journal()
        .record_host_call_event(
            id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(2),
                    ..HostCallUsage::default()
                },
            },
            UtcTimestamp::now(),
        )
        .await
        .unwrap();
    let facts = node.journal().host_call_facts(id).await.unwrap();
    assert_eq!(facts.len(), 3);
    assert!(matches!(facts[2].event, HostCallEvent::Completed { .. }));
    assert!(node
        .journal()
        .record_host_call_event(
            id,
            &HostCallEvent::Unused {
                reason: "not an unused call".into()
            },
            UtcTimestamp::now()
        )
        .await
        .is_err());
    assert_eq!(
        local.consumed().await,
        parent(),
        "late data does not infer parent settlement"
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    drop(dispatched);

    for case in [
        "offline",
        "stale-clock",
        "changed-epoch",
        "changed-binding",
        "closed",
        "outer-unknown",
        "changed-hold",
        "legacy-hold",
        "swapped-scope",
    ] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node, local, turn) = active(&stub, case).await;
        let pending = turn.reserve_call(one()).await.unwrap();
        let original = pending.hold().clone();
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        let command_id = turn.scope().binding["command_id"].as_str().unwrap();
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
            "changed-binding" => {
                sqlx::query(
                    "UPDATE commands SET policy_digest='changed-approval' WHERE command_id=?",
                )
                .bind(command_id)
                .execute(&pool)
                .await
                .unwrap();
            }
            "closed" => {
                node.journal()
                    .close_host_budget_scope(&turn.scope().scope_id, UtcTimestamp::now())
                    .await
                    .unwrap();
            }
            "outer-unknown" => {
                node.journal()
                    .record_outcome_unknown("patt_bound_calls", None, UtcTimestamp::now())
                    .await
                    .unwrap();
            }
            "changed-hold" => {
                sqlx::query(
                    "UPDATE host_call_holds SET input_tokens=input_tokens+1 WHERE call_id=?",
                )
                .bind(&original.call_id)
                .execute(&pool)
                .await
                .unwrap();
            }
            "legacy-hold" => {
                sqlx::query("UPDATE host_call_holds SET boundary_tracked=0 WHERE call_id=?")
                    .bind(&original.call_id)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            "swapped-scope" => {
                let command = seed_with_reservation(
                    node.journal(),
                    "other-scope",
                    serde_json::to_value(parent()).unwrap(),
                )
                .await;
                let now = UtcTimestamp::now();
                let operation = node
                    .journal()
                    .ensure_operation(&command, now)
                    .await
                    .unwrap()
                    .operation_id;
                node.journal()
                    .prepare_attempt("patt_other_scope", &operation, now)
                    .await
                    .unwrap();
                let other = node
                    .journal()
                    .record_host_budget_scope(
                        "patt_other_scope",
                        scope_limits(),
                        now.checked_add_millis(20_000).unwrap(),
                        now,
                    )
                    .await
                    .unwrap();
                sqlx::query("UPDATE host_call_holds SET scope_id=? WHERE call_id=?")
                    .bind(other.scope_id)
                    .bind(&original.call_id)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            _ => unreachable!(),
        }
        if !matches!(case, "changed-hold" | "legacy-hold" | "swapped-scope") {
            assert!(
                turn.reserve_call(one()).await.is_err(),
                "{case} must stop new allocation too"
            );
        }
        let before = node
            .journal()
            .attempt_summary("patt_bound_calls")
            .await
            .unwrap();
        let (_error, custody) = pending
            .record_dispatch()
            .await
            .expect_err(case)
            .into_parts();
        assert_eq!(custody.hold().call_id, original.call_id);
        assert_eq!(custody.hold().scope_id, original.scope_id);
        assert_eq!(custody.hold().maximum, original.maximum);
        assert!(std::ptr::eq(custody.turn(), &turn));
        assert!(node
            .journal()
            .host_call_facts(&original.call_id)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            node.journal()
                .attempt_summary("patt_bound_calls")
                .await
                .unwrap(),
            before
        );
        assert_eq!(
            local.consumed().await,
            parent(),
            "{case} retains original root"
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        if let Some(stub) = stub {
            assert!(stub.events().is_empty());
        }
        drop(custody);
        assert_eq!(
            local.consumed().await,
            parent(),
            "drop is no unused/refund proof"
        );
        pool.close().await;
    }
}
