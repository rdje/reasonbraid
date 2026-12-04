//! Isolated terminal SQLite association/replay, not Node or task execution proof.
use super::*;
use crate::CommandInput;
use chrono::DateTime;
use reasonbraid_core::fixture::Fixture;
use std::time::Duration;

#[tokio::test]
async fn task_terminal_checks_original_command_inside_actual_terminal_transaction() {
    let fixture = Fixture::create("task-terminal-storage-tests", "writer-wait").unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let dimensions = BudgetDimensions {
        calls: Some(2),
        input_tokens: Some(20),
        output_tokens: Some(20),
        wall_clock_seconds: Some(30),
    };
    let payload = json!({"kind":"contribute","objective":"original task",
        "reservation":ReservationReference {
            reservation_id:"res_terminal_task".into(),dimensions,
            issued_at: now.into(), expires_at: (now + chrono::Duration::seconds(30)).into(),
        }
    });
    let decided = now.to_rfc3339();
    journal
        .record_command(
            &CommandInput {
                command_id: "cmd_terminal_task",
                tenant_id: "tenant",
                thread_id: "thread",
                payload: &payload,
                authz_ref: Some("original-auth"),
                policy_digest: Some("original-policy"),
                decided_at: Some(&decided),
                revocation_epoch: Some(1),
                server_cursor: "1",
            },
            now.into(),
        )
        .await
        .unwrap();
    let operation = journal
        .ensure_operation("cmd_terminal_task", now.into())
        .await
        .unwrap();
    journal
        .prepare_attempt("att_terminal_task", &operation.operation_id, now.into())
        .await
        .unwrap();
    let limits = super::super::HostBudgetLimits::new(dimensions, 64, 64).unwrap();
    let scope = journal
        .record_host_budget_scope(
            "att_terminal_task",
            limits,
            (now + chrono::Duration::seconds(5)).into(),
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_dispatch(&scope.attempt_id, None, now.into())
        .await
        .unwrap();
    let frozen_at = DateTime::from_timestamp(now.timestamp() + 6, 123_456_789).unwrap();
    journal
        .close_host_budget_scope(&scope.scope_id, frozen_at.into())
        .await
        .unwrap();
    let original: String =
        sqlx::query_scalar("SELECT payload FROM commands WHERE command_id='cmd_terminal_task'")
            .fetch_one(&journal.pool)
            .await
            .unwrap();
    let mut changed = payload;
    changed["objective"] = json!("replacement task");
    let outcome = HostTurnOutcome::Completed {
        content: "original opaque answer".into(),
    };
    let mut writer = journal.pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("UPDATE commands SET payload=? WHERE command_id='cmd_terminal_task'")
        .bind(changed.to_string())
        .execute(&mut *writer)
        .await
        .unwrap();
    // Closure already exists: this exact future waits on the terminal BEGIN,
    // rather than on a preceding closure or a read-only cached precheck.
    let mut terminal = Box::pin(journal.record_bound_host_terminal_v8(
        &scope,
        Some(&original),
        "evt_terminal_task",
        7,
        &outcome,
        frozen_at.into(),
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut terminal)
            .await
            .is_err()
    );
    writer.commit().await.unwrap();
    assert!(terminal
        .await
        .unwrap_err()
        .to_string()
        .contains("original task command payload changed"));
    assert!(journal
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(journal.pending_events().await.unwrap().is_empty());
    sqlx::query("UPDATE commands SET payload=? WHERE command_id='cmd_terminal_task'")
        .bind(&original)
        .execute(&journal.pool)
        .await
        .unwrap();
    let first = journal
        .record_bound_host_terminal_v8(
            &scope,
            Some(&original),
            "evt_terminal_task",
            7,
            &outcome,
            frozen_at.into(),
        )
        .await
        .unwrap();
    assert!(!first.already_known());
    assert_eq!(first.recorded_at(), UtcTimestamp::from(frozen_at));
    assert_eq!(first.whole_turn_seconds(), 7);
    assert_eq!(first.measured().calls, Some(0));
    assert!(first.recorded_at() > scope.deadline);
    let stored_dates: (String, String) = sqlx::query_as(
        "SELECT f.recorded_at, e.emitted_at FROM host_turn_finalizations f \
         JOIN outgoing_events e ON e.event_id = f.event_id WHERE f.scope_id = ?",
    )
    .bind(&scope.scope_id)
    .fetch_one(&journal.pool)
    .await
    .unwrap();
    let expected_date = frozen_at.to_rfc3339();
    assert_eq!(stored_dates, (expected_date.clone(), expected_date.clone()));
    let transitions = journal.attempt_history(&scope.attempt_id).await.unwrap();
    assert_eq!(transitions.last().unwrap().at, expected_date);
    // A committed first association is immutable. Recovery of that receipt is
    // not a new association or fresh-spend gate after later command edits.
    sqlx::query("UPDATE commands SET payload=? WHERE command_id='cmd_terminal_task'")
        .bind(changed.to_string())
        .execute(&journal.pool)
        .await
        .unwrap();
    let replay = journal
        .record_bound_host_terminal_v8(
            &scope,
            Some(&original),
            "evt_terminal_task",
            7,
            &outcome,
            (now + chrono::Duration::seconds(60)).into(),
        )
        .await
        .unwrap();
    assert!(replay.already_known());
    assert_eq!(replay.recorded_at(), first.recorded_at());
    assert_eq!(replay.event().event_id, first.event().event_id);
    assert_eq!(replay.outcome(), first.outcome());
    assert_eq!(journal.pending_events().await.unwrap().len(), 1);
    assert!(journal
        .record_bound_host_terminal_v8(
            &scope,
            Some(&original),
            "evt_different",
            7,
            &outcome,
            frozen_at.into()
        )
        .await
        .is_err());
}
