use super::*;
use reasonbraid_core::WorkReportV8;
use reasonbraid_node::{HostTurnOutcome, MAX_OUTPUT_BYTES};

async fn known_call(journal: &Journal, scope: &HostBudgetScope, input: u64, now: DateTime<Utc>) {
    let call = journal
        .reserve_host_call(&scope.scope_id, limits([1, 10, 10, 10, 10, 10]), now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &call.call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(input),
                    ..HostCallUsage::default()
                },
            },
            now.into(),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn host_terminal_v8_freezes_one_bound_receipt_or_retains_unresolved_work() {
    let fixture = Fixture::create("host-budget-tests", "terminal-v8").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let outcome = HostTurnOutcome::Completed {
        content: "a\0é\u{FFFD}b".into(),
    };
    let scope = spending_scope(&journal, "host-completed", now).await;
    assert!(journal
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(journal.host_turn_finalization("missing").await.is_err());
    assert!(
        journal
            .record_host_terminal_v8(&scope.scope_id, "host-event", 5, &outcome, now.into())
            .await
            .is_err(),
        "admission must close first"
    );
    known_call(&journal, &scope, 2, now).await;
    let failed = journal
        .reserve_host_call(&scope.scope_id, limits([1, 10, 10, 10, 10, 10]), now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&failed.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &failed.call_id,
            &HostCallEvent::FailedKnown {
                usage: HostCallUsage {
                    input_tokens: Some(5),
                    output_tokens: Some(0),
                    ..HostCallUsage::default()
                },
                reason: "one child failed".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .close_host_budget_scope(&scope.scope_id, now.into())
        .await
        .unwrap();
    let operation = scope.binding["operation_id"].as_str().unwrap().to_owned();
    let original = json!({"kind":"note","content":"original"});
    journal
        .record_outgoing_event("collision", &operation, &original, now.into())
        .await
        .unwrap();
    let original_event = journal.outgoing_event("collision").await.unwrap();
    assert_eq!(
        original_event.channel_version,
        Some(reasonbraid_node::CHANNEL_VERSION)
    );
    let before = journal.attempt_summary(&scope.attempt_id).await.unwrap();
    let history = journal.attempt_history(&scope.attempt_id).await.unwrap();
    assert!(journal
        .record_host_terminal_v8(&scope.scope_id, "collision", 5, &outcome, now.into())
        .await
        .is_err());
    assert_eq!(
        journal.attempt_summary(&scope.attempt_id).await.unwrap(),
        before
    );
    assert_eq!(
        journal.attempt_history(&scope.attempt_id).await.unwrap(),
        history
    );
    assert!(journal
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        journal.outgoing_event("collision").await.unwrap(),
        original_event
    );

    let other = Journal::open(&path).await.unwrap();
    let (left, right) = tokio::join!(
        journal.record_host_terminal_v8(&scope.scope_id, "host-event", 5, &outcome, now.into()),
        other.record_host_terminal_v8(
            &scope.scope_id,
            "host-event",
            5,
            &outcome,
            (now + Duration::seconds(1)).into()
        ),
    );
    let (left, right) = (left.unwrap(), right.unwrap());
    assert_ne!(left.already_known(), right.already_known());
    assert_eq!(left.event(), right.event());
    assert_eq!(left.recorded_at(), right.recorded_at());
    let first = if left.already_known() { right } else { left };
    drop(other);
    assert_eq!(first.scope_id(), scope.scope_id);
    assert_eq!(first.attempt_id(), scope.attempt_id);
    assert_eq!(first.outcome(), &outcome);
    assert_eq!(first.whole_turn_seconds(), 5);
    assert_eq!(
        first.measured(),
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(7),
            output_tokens: None,
            wall_clock_seconds: Some(5)
        }
    );
    assert_eq!(first.charge().output_tokens, Some(100));
    assert_eq!(
        journal
            .attempt_summary(&scope.attempt_id)
            .await
            .unwrap()
            .status,
        "completed"
    );
    assert_eq!(
        journal
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        history.len() + 1
    );
    assert_eq!(
        journal
            .outgoing_event("host-event")
            .await
            .unwrap()
            .channel_version,
        Some(8)
    );
    let WorkReportV8::WorkResult(result) =
        serde_json::from_value(first.event().payload.clone()).unwrap()
    else {
        panic!("counted result")
    };
    assert_eq!(result.command_id, "host-completed");
    assert_eq!(result.attempt_id.as_deref(), Some("host-completed"));
    assert_eq!(result.content, "a\u{FFFD}é\u{FFFD}b");
    assert_eq!(result.nul_positions, Some(json!([[1, 1]])));
    assert_eq!(result.usage.unwrap().dimensions(), first.measured());
    let local = LocalBudget::new(first.parent().dimensions);
    local.try_reserve(&first.parent().dimensions).await.unwrap();
    local
        .settle(&first.parent().dimensions, &first.charge())
        .await;
    assert_eq!(local.consumed().await.calls, Some(2));
    let replay = journal
        .record_host_terminal_v8(
            &scope.scope_id,
            "host-event",
            5,
            &outcome,
            (now + Duration::days(1)).into(),
        )
        .await
        .unwrap();
    assert!(replay.already_known());
    assert_eq!(replay.event(), first.event());
    assert_eq!(replay.recorded_at(), first.recorded_at());
    for (id, seconds, different) in [
        ("other-id", 5, outcome.clone()),
        ("host-event", 6, outcome.clone()),
        (
            "host-event",
            5,
            HostTurnOutcome::FailedKnown {
                reason: "changed".into(),
            },
        ),
    ] {
        assert!(journal
            .record_host_terminal_v8(&scope.scope_id, id, seconds, &different, now.into())
            .await
            .is_err());
    }
    assert!(journal
        .reserve_host_call(&scope.scope_id, limits([1; 6]), now.into())
        .await
        .is_err());
    assert!(journal
        .record_host_call_event(
            &failed.call_id,
            &HostCallEvent::OutcomeUnknown {
                reason: "cannot reopen".into()
            },
            now.into()
        )
        .await
        .is_err());

    let unknown_scope = spending_scope(&journal, "host-late", now).await;
    let call = journal
        .reserve_host_call(
            &unknown_scope.scope_id,
            limits([1, 10, 10, 10, 10, 10]),
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &call.call_id,
            &HostCallEvent::OutcomeUnknown {
                reason: "lost response".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .close_host_budget_scope(&unknown_scope.scope_id, now.into())
        .await
        .unwrap();
    journal
        .record_outcome_unknown(
            &unknown_scope.attempt_id,
            Some("unresolved child"),
            now.into(),
        )
        .await
        .unwrap();
    let held = journal
        .host_budget_charged(&unknown_scope.scope_id)
        .await
        .unwrap();
    assert!(journal
        .record_host_terminal_v8(
            &unknown_scope.scope_id,
            "late-event",
            5,
            &outcome,
            now.into()
        )
        .await
        .is_err());
    assert!(journal
        .host_turn_finalization(&unknown_scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        journal
            .host_budget_charged(&unknown_scope.scope_id)
            .await
            .unwrap(),
        held
    );
    assert_eq!(
        journal
            .attempt_summary(&unknown_scope.attempt_id)
            .await
            .unwrap()
            .status,
        "outcome_unknown"
    );
    journal
        .record_host_call_event(
            &call.call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(3),
                    output_tokens: Some(0),
                    ..HostCallUsage::default()
                },
            },
            (now + Duration::seconds(1)).into(),
        )
        .await
        .unwrap();
    let late = journal
        .record_host_terminal_v8(
            &unknown_scope.scope_id,
            "late-event",
            5,
            &outcome,
            (now + Duration::seconds(2)).into(),
        )
        .await
        .unwrap();
    assert_eq!(late.measured().calls, Some(1));
    assert_eq!(
        journal
            .attempt_summary(&unknown_scope.attempt_id)
            .await
            .unwrap()
            .status,
        "completed"
    );
    assert_eq!(
        journal.host_call_facts(&call.call_id).await.unwrap().len(),
        3
    );

    let failure_scope = spending_scope(&journal, "host-failed", now).await;
    known_call(&journal, &failure_scope, 0, now).await;
    journal
        .close_host_budget_scope(&failure_scope.scope_id, now.into())
        .await
        .unwrap();
    let raw_reason = "€\0".repeat(8000);
    let failure_outcome = HostTurnOutcome::FailedKnown {
        reason: raw_reason.clone(),
    };
    let receipt = journal
        .record_host_terminal_v8(
            &failure_scope.scope_id,
            "failed-event",
            3,
            &failure_outcome,
            now.into(),
        )
        .await
        .unwrap();
    let WorkReportV8::WorkFailed(failure) =
        serde_json::from_value(receipt.event().payload.clone()).unwrap()
    else {
        panic!("counted failure")
    };
    assert_eq!(failure.command_id, "host-failed");
    assert_eq!(failure.attempt_id, "host-failed");
    assert_eq!(failure.usage.unwrap().dimensions().calls, Some(1));
    assert!(!failure.reason.contains('\0'));
    assert!(failure.reason.len() <= 16 * 1024);
    assert!(failure
        .reason
        .ends_with(" [truncated; full reason in node journal]"));
    assert_eq!(receipt.outcome(), &failure_outcome);
    let evidence: serde_json::Value = serde_json::from_str(
        &journal
            .attempt_summary(&failure_scope.attempt_id)
            .await
            .unwrap()
            .evidence
            .unwrap(),
    )
    .unwrap();
    assert_eq!(evidence["outcome"]["reason"], raw_reason);

    let invalid = spending_scope(&journal, "host-invalid", now).await;
    journal
        .close_host_budget_scope(&invalid.scope_id, now.into())
        .await
        .unwrap();
    for seconds in [0, u64::MAX] {
        assert!(journal
            .record_host_terminal_v8(&invalid.scope_id, "invalid", seconds, &outcome, now.into())
            .await
            .is_err());
    }
    assert!(journal
        .record_host_terminal_v8(
            &invalid.scope_id,
            "invalid",
            1,
            &HostTurnOutcome::Completed {
                content: "x".repeat(MAX_OUTPUT_BYTES + 1)
            },
            now.into()
        )
        .await
        .is_err());
    assert!(journal
        .record_host_terminal_v8(
            &invalid.scope_id,
            "invalid",
            1,
            &HostTurnOutcome::FailedKnown {
                reason: String::new()
            },
            now.into()
        )
        .await
        .is_err());
    assert!(journal
        .host_turn_finalization(&invalid.scope_id)
        .await
        .unwrap()
        .is_none());
    let uncountable = spending_scope(&journal, "host-range", now).await;
    known_call(&journal, &uncountable, u64::MAX, now).await;
    journal
        .close_host_budget_scope(&uncountable.scope_id, now.into())
        .await
        .unwrap();
    assert!(journal
        .record_host_terminal_v8(
            &uncountable.scope_id,
            "range-event",
            1,
            &outcome,
            now.into()
        )
        .await
        .is_err());
    assert!(journal
        .host_turn_finalization(&uncountable.scope_id)
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        journal
            .attempt_summary(&uncountable.attempt_id)
            .await
            .unwrap()
            .status,
        "dispatched"
    );
    drop(journal);
    let reopened = Journal::open(&path).await.unwrap();
    let recovered = reopened
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .unwrap();
    assert!(recovered.already_known());
    assert_eq!(recovered.event(), first.event());
    assert_eq!(recovered.measured(), first.measured());
    assert_eq!(recovered.charge(), first.charge());
    assert_eq!(recovered.recorded_at(), first.recorded_at());
}
