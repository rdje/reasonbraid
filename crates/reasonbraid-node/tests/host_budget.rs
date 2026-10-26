//! Isolated SQLite accounting controls; no provider/channel/issuer is invoked.
use chrono::{DateTime, Duration, Utc};
use reasonbraid_core::{fixture::Fixture, BudgetDimensions, ReservationReference};
use reasonbraid_node::{CommandInput, HostBudgetError, HostBudgetLimits, Journal};
use serde_json::json;

fn limits(amounts: [u64; 6]) -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(amounts[0]),
            input_tokens: Some(amounts[1]),
            output_tokens: Some(amounts[2]),
            wall_clock_seconds: Some(amounts[3]),
        },
        amounts[4],
        amounts[5],
    )
    .unwrap()
}

async fn command(journal: &Journal, tag: &str, now: DateTime<Utc>) -> String {
    let payload = json!({
        "kind": "contribute",
        "reservation": ReservationReference {
            reservation_id: format!("res_{}", uuid::Uuid::now_v7()),
            dimensions: BudgetDimensions {
                calls: Some(100), input_tokens: Some(100),
                output_tokens: Some(100), wall_clock_seconds: Some(300),
            },
            issued_at: now, expires_at: now + Duration::seconds(300),
        },
    });
    let decided_at = now.to_rfc3339();
    journal
        .record_command(
            &CommandInput {
                command_id: tag,
                tenant_id: "tenant",
                thread_id: "thread",
                payload: &payload,
                authz_ref: Some("original-authorization"),
                policy_digest: Some("original-policy"),
                decided_at: Some(&decided_at),
                revocation_epoch: Some(7),
                server_cursor: "1",
            },
            now,
        )
        .await
        .unwrap();
    journal
        .ensure_operation(tag, now)
        .await
        .unwrap()
        .operation_id
}

async fn prepared(journal: &Journal, tag: &str, now: DateTime<Utc>) {
    let operation = command(journal, tag, now).await;
    journal.prepare_attempt(tag, &operation, now).await.unwrap();
}

#[tokio::test]
async fn host_budget_holds_are_finite_atomic_frozen_and_restart_conservative() {
    let fixture = Fixture::create("host-budget-tests", "aggregate-holds").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    assert!(HostBudgetLimits::new(BudgetDimensions::default(), 1, 1).is_err());
    assert!(HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(u64::MAX),
            input_tokens: Some(1),
            output_tokens: Some(1),
            wall_clock_seconds: Some(1),
        },
        1,
        1
    )
    .is_err());
    let one = limits([1; 6]);

    prepared(&journal, "deadline-precision", now).await;
    assert!(
        journal
            .record_host_budget_scope(
                "deadline-precision",
                one,
                now + Duration::seconds(1) + Duration::nanoseconds(1),
                now,
            )
            .await
            .is_err(),
        "the finite seconds limit must not round down a later deadline"
    );
    journal
        .record_host_budget_scope("deadline-precision", one, now + Duration::seconds(1), now)
        .await
        .unwrap();

    prepared(&journal, "parent-bound", now).await;
    assert!(journal
        .record_host_budget_scope(
            "parent-bound",
            limits([101, 10, 10, 10, 10, 10]),
            now + Duration::seconds(1),
            now,
        )
        .await
        .is_err());
    assert!(journal
        .record_host_budget_scope(
            "parent-bound",
            limits([10; 6]),
            now + Duration::seconds(301),
            now,
        )
        .await
        .is_err());
    let bounded = journal
        .record_host_budget_scope(
            "parent-bound",
            limits([10; 6]),
            now + Duration::seconds(1),
            now,
        )
        .await
        .unwrap();
    assert_eq!(
        journal.host_budget_held(&bounded.scope_id).await.unwrap(),
        limits([0; 6])
    );

    // The exact SQLite boundary stays counted without wrapping or allocating
    // those bytes. A second hold cannot overflow the aggregate into new room.
    prepared(&journal, "integer-bound", now).await;
    let integer = journal
        .record_host_budget_scope(
            "integer-bound",
            limits([2, 10, 10, 10, i64::MAX as u64, 10]),
            now + Duration::seconds(1),
            now,
        )
        .await
        .unwrap();
    journal
        .record_dispatch("integer-bound", None, now)
        .await
        .unwrap();
    let largest = limits([1, 1, 1, 1, i64::MAX as u64, 1]);
    journal
        .reserve_host_call(&integer.scope_id, largest, now)
        .await
        .unwrap();
    assert!(journal
        .reserve_host_call(&integer.scope_id, one, now)
        .await
        .is_err());
    assert_eq!(
        journal.host_budget_held(&integer.scope_id).await.unwrap(),
        largest
    );

    // Each independent dimension binds, not merely the calls column.
    for dimension in 0..6 {
        let tag = format!("cap-{dimension}");
        prepared(&journal, &tag, now).await;
        let mut caps = [10; 6];
        caps[dimension] = 1;
        let scope = journal
            .record_host_budget_scope(&tag, limits(caps), now + Duration::milliseconds(500), now)
            .await
            .unwrap();
        assert!(journal
            .reserve_host_call(&scope.scope_id, one, now)
            .await
            .is_err());
        assert_eq!(
            journal.host_budget_held(&scope.scope_id).await.unwrap(),
            limits([0; 6])
        );
        journal.record_dispatch(&tag, None, now).await.unwrap();
        let hold = journal
            .reserve_host_call(&scope.scope_id, one, now)
            .await
            .unwrap();
        assert_eq!(hold.maximum, one);
        assert!(!hold.call_id.is_empty());
        assert_eq!(hold.scope_id, scope.scope_id);
        assert!(journal
            .reserve_host_call(&scope.scope_id, one, now)
            .await
            .is_err());
        assert_eq!(
            journal.host_budget_held(&scope.scope_id).await.unwrap(),
            one
        );
    }

    prepared(&journal, "frozen", now).await;
    let scope = journal
        .record_host_budget_scope(
            "frozen",
            limits([3, 3, 3, 10, 3, 3]),
            now + Duration::seconds(5),
            now,
        )
        .await
        .unwrap();
    let original_binding = scope.binding.clone();
    let original_deadline = scope.deadline;
    command(&journal, "frozen", now + Duration::seconds(1)).await;
    assert!(
        journal
            .record_host_budget_scope("frozen", limits([10; 6]), now + Duration::seconds(6), now,)
            .await
            .is_err(),
        "a second registration cannot renew or enlarge the scope"
    );
    let frozen = journal.host_budget_scope(&scope.scope_id).await.unwrap();
    assert_eq!(frozen.binding, original_binding);
    assert_eq!(frozen.deadline, original_deadline);
    assert_eq!(frozen.limits, scope.limits);
    journal.record_dispatch("frozen", None, now).await.unwrap();
    journal
        .reserve_host_call(&scope.scope_id, one, now)
        .await
        .unwrap();
    assert!(journal
        .reserve_host_call(&scope.scope_id, one, original_deadline)
        .await
        .is_err());

    // Two independent pools contend on the same last call; neither assumes the
    // other's uncommitted room is available. The rejected call inserts no row.
    prepared(&journal, "race", now).await;
    let race = journal
        .record_host_budget_scope(
            "race",
            limits([1, 10, 10, 10, 10, 10]),
            now + Duration::seconds(5),
            now,
        )
        .await
        .unwrap();
    journal.record_dispatch("race", None, now).await.unwrap();
    let other = Journal::open(&path).await.unwrap();
    let (left, right) = tokio::join!(
        journal.reserve_host_call(&race.scope_id, one, now),
        other.reserve_host_call(&race.scope_id, one, now),
    );
    assert_eq!(usize::from(left.is_ok()) + usize::from(right.is_ok()), 1);
    let refused = if left.is_err() { left } else { right };
    assert!(matches!(
        refused,
        Err(HostBudgetError::Refused("aggregate host limit exhausted"))
    ));
    assert_eq!(other.host_budget_held(&race.scope_id).await.unwrap(), one);
    drop(other);
    drop(journal);

    let reopened = Journal::open(&path).await.unwrap();
    assert_eq!(
        reopened.host_budget_held(&scope.scope_id).await.unwrap(),
        one
    );
    reopened.recover(now + Duration::seconds(1)).await.unwrap();
    assert!(
        reopened
            .reserve_host_call(&scope.scope_id, one, now + Duration::seconds(1))
            .await
            .is_err(),
        "outcome_unknown cannot spend otherwise available scope room"
    );
    assert_eq!(
        reopened.host_budget_held(&scope.scope_id).await.unwrap(),
        one
    );
    assert_eq!(
        reopened
            .host_budget_scope(&scope.scope_id)
            .await
            .unwrap()
            .binding,
        original_binding
    );
}
