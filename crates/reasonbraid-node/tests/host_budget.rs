//! Isolated SQLite accounting controls; no provider/channel/issuer is invoked.
use chrono::{DateTime, Duration, Utc};
use reasonbraid_core::{
    fixture::Fixture, BudgetDimensions, ReservationReference, UtcTimestamp, WorkUsageV8,
};
use reasonbraid_node::{
    CommandInput, HostBudgetError, HostBudgetLimits, HostBudgetScope, HostCallEvent, HostCallUsage,
    HostMeasuredUsage, Journal, LocalBudget,
};
use serde_json::json;

#[path = "host_budget/terminal_cases.rs"]
mod terminal_cases;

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
    command_at_cursor(journal, tag, now, "1").await
}

async fn command_at_cursor(
    journal: &Journal,
    tag: &str,
    now: DateTime<Utc>,
    server_cursor: &str,
) -> String {
    let payload = json!({
        "kind": "contribute",
        "reservation": ReservationReference {
            reservation_id: format!("res_{}", uuid::Uuid::now_v7()),
            dimensions: BudgetDimensions {
                calls: Some(100), input_tokens: Some(100),
                output_tokens: Some(100), wall_clock_seconds: Some(300),
            },
            issued_at: now.into(), expires_at: (now + Duration::seconds(300)).into(),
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
                server_cursor,
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .ensure_operation(tag, now.into())
        .await
        .unwrap()
        .operation_id
}

async fn prepared(journal: &Journal, tag: &str, now: DateTime<Utc>) {
    let operation = command(journal, tag, now).await;
    journal
        .prepare_attempt(tag, &operation, now.into())
        .await
        .unwrap();
}

async fn spending_scope(journal: &Journal, tag: &str, now: DateTime<Utc>) -> HostBudgetScope {
    prepared(journal, tag, now).await;
    let scope = journal
        .record_host_budget_scope(
            tag,
            limits([3, 30, 30, 30, 30, 30]),
            (now + Duration::seconds(5)).into(),
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_dispatch(tag, None, now.into())
        .await
        .unwrap();
    scope
}

#[tokio::test]
async fn host_turn_accounting_binds_original_parent_without_reporting_held_estimates() {
    let fixture = Fixture::create("host-budget-tests", "turn-accounting").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let maximum = limits([1, 10, 10, 10, 10, 10]);
    assert!(journal.host_turn_accounting("missing", 5).await.is_err());
    let scope = spending_scope(&journal, "turn-partial", now).await;
    assert!(matches!(
        journal.host_turn_accounting(&scope.scope_id, 5).await,
        Err(HostBudgetError::Refused(
            "host scope must be closed before turn accounting"
        ))
    ));
    let mut calls = Vec::new();
    for _ in 0..3 {
        calls.push(
            journal
                .reserve_host_call(&scope.scope_id, maximum, now.into())
                .await
                .unwrap(),
        );
    }
    for call in &calls[..2] {
        journal
            .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
            .await
            .unwrap();
    }
    journal
        .record_host_call_event(
            &calls[0].call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(2),
                    wall_clock_seconds: Some(1),
                    ..HostCallUsage::default()
                },
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &calls[1].call_id,
            &HostCallEvent::FailedKnown {
                usage: HostCallUsage {
                    input_tokens: Some(5),
                    output_tokens: Some(0),
                    wall_clock_seconds: Some(2),
                    ..HostCallUsage::default()
                },
                reason: "known failure".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &calls[2].call_id,
            &HostCallEvent::Unused {
                reason: "never started".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    let closure = journal
        .close_host_budget_scope(&scope.scope_id, (now + Duration::seconds(3)).into())
        .await
        .unwrap();
    let held = journal.host_budget_held(&scope.scope_id).await.unwrap();
    let inner_charge = journal.host_budget_charged(&scope.scope_id).await.unwrap();
    let facts = journal.host_call_facts(&calls[0].call_id).await.unwrap();
    let original_parent = scope.binding["reservation"]["reservation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut altered_copy = scope.clone();
    altered_copy.binding["reservation"]["reservation_id"] = json!("caller-cannot-rebind");
    let view = journal
        .host_turn_accounting(&altered_copy.scope_id, 5)
        .await
        .unwrap();
    assert_eq!(view.command_id(), "turn-partial");
    assert_eq!(view.scope().attempt_id, "turn-partial");
    assert_eq!(view.parent().reservation_id, original_parent);
    assert_eq!(view.closure(), &closure);
    let expected_measured = BudgetDimensions {
        calls: Some(2),
        input_tokens: Some(7),
        output_tokens: None,
        wall_clock_seconds: Some(5),
    };
    let expected_charge = BudgetDimensions {
        output_tokens: Some(100),
        ..expected_measured
    };
    assert_eq!(view.measured(), expected_measured);
    assert_eq!(view.charge(), expected_charge);
    assert_eq!(
        inner_charge.dimensions().output_tokens,
        Some(10),
        "inner held maximum is not a measured receipt or the parent hold"
    );
    assert_eq!(
        inner_charge.dimensions().wall_clock_seconds,
        Some(3),
        "inner time sum is separate"
    );
    let encoded = serde_json::to_value(view.report_usage()).unwrap();
    assert_eq!(
        encoded,
        json!({"calls":2,"input_tokens":7,"wall_clock_seconds":5})
    );
    let decoded: WorkUsageV8 = serde_json::from_value(encoded).unwrap();
    assert_eq!(decoded.dimensions(), expected_measured);
    let local = LocalBudget::new(view.parent().dimensions);
    local.try_reserve(&view.parent().dimensions).await.unwrap();
    local
        .settle(&view.parent().dimensions, &view.charge())
        .await;
    assert_eq!(local.consumed().await, expected_charge);
    assert_eq!(
        journal.host_budget_held(&scope.scope_id).await.unwrap(),
        held
    );
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        inner_charge
    );
    assert_eq!(
        journal.host_call_facts(&calls[0].call_id).await.unwrap(),
        facts
    );

    let unknown_scope = spending_scope(&journal, "turn-unknown", now).await;
    let unknown_call = journal
        .reserve_host_call(&unknown_scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&unknown_call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &unknown_call.call_id,
            &HostCallEvent::OutcomeUnknown {
                reason: "lost result".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .close_host_budget_scope(&unknown_scope.scope_id, now.into())
        .await
        .unwrap();
    let unknown = journal
        .host_turn_accounting(&unknown_scope.scope_id, 5)
        .await
        .unwrap();
    assert_eq!(
        unknown.measured(),
        BudgetDimensions {
            wall_clock_seconds: Some(5),
            ..BudgetDimensions::default()
        }
    );
    assert_eq!(
        serde_json::to_value(unknown.report_usage()).unwrap(),
        json!({"wall_clock_seconds":5})
    );
    let conservative = LocalBudget::new(unknown.parent().dimensions);
    conservative
        .try_reserve(&unknown.parent().dimensions)
        .await
        .unwrap();
    conservative
        .settle(&unknown.parent().dimensions, &unknown.charge())
        .await;
    assert_eq!(
        conservative.consumed().await.calls,
        Some(100),
        "unresolved calls never become one or zero"
    );
    assert!(conservative
        .try_reserve(&BudgetDimensions {
            calls: Some(1),
            ..BudgetDimensions::default()
        })
        .await
        .is_err());
    journal
        .record_host_call_event(
            &unknown_call.call_id,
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
    let later = journal
        .host_turn_accounting(&unknown_scope.scope_id, 5)
        .await
        .unwrap();
    assert_eq!(later.measured().calls, Some(1));
    assert_eq!(
        unknown.measured().calls,
        None,
        "a prior data view does not mutate or become a final receipt"
    );
    assert_eq!(
        conservative.consumed().await.calls,
        Some(100),
        "a later read cannot silently refund a ledger"
    );

    let overrun = spending_scope(&journal, "turn-overrun", now).await;
    let used = journal
        .reserve_host_call(&overrun.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&used.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &used.call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(150),
                    output_tokens: Some(0),
                    ..HostCallUsage::default()
                },
            },
            now.into(),
        )
        .await
        .unwrap();
    journal
        .close_host_budget_scope(&overrun.scope_id, now.into())
        .await
        .unwrap();
    let overrun = journal
        .host_turn_accounting(&overrun.scope_id, 5)
        .await
        .unwrap();
    assert_eq!(overrun.measured().input_tokens, Some(150));
    assert_eq!(overrun.report_usage().input_tokens, Some(json!(150)));
    let full = LocalBudget::new(overrun.parent().dimensions);
    full.try_reserve(&overrun.parent().dimensions)
        .await
        .unwrap();
    full.settle(&overrun.parent().dimensions, &overrun.charge())
        .await;
    assert_eq!(full.consumed().await.input_tokens, Some(150));
    assert!(full
        .try_reserve(&BudgetDimensions {
            calls: Some(1),
            ..BudgetDimensions::default()
        })
        .await
        .is_err());

    let overflow = spending_scope(&journal, "turn-overflow", now).await;
    let mut oversized = Vec::new();
    for _ in 0..2 {
        let call = journal
            .reserve_host_call(&overflow.scope_id, maximum, now.into())
            .await
            .unwrap();
        journal
            .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
            .await
            .unwrap();
        oversized.push(call);
    }
    for (call, input) in oversized.iter().zip([u64::MAX, 1]) {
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
    journal
        .close_host_budget_scope(&overflow.scope_id, now.into())
        .await
        .unwrap();
    assert!(journal
        .host_turn_accounting(&overflow.scope_id, 5)
        .await
        .is_err());
    assert!(journal
        .host_budget_closure(&overflow.scope_id)
        .await
        .unwrap()
        .is_some());
    drop(journal);
    let reopened = Journal::open(&path).await.unwrap();
    let reopened_view = reopened
        .host_turn_accounting(&scope.scope_id, 5)
        .await
        .unwrap();
    assert_eq!(reopened_view.parent().reservation_id, original_parent);
    assert_eq!(reopened_view.measured(), expected_measured);
    assert_eq!(reopened_view.charge(), expected_charge);
}

#[tokio::test]
async fn host_budget_scope_closure_blocks_spending_preserves_late_facts_and_survives_errors() {
    let fixture = Fixture::create("host-budget-tests", "scope-closure").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let maximum = limits([1, 10, 10, 10, 10, 10]);
    assert_eq!(journal.health().await.unwrap().user_version, 20);
    assert!(journal
        .close_host_budget_scope("missing", now.into())
        .await
        .is_err());
    assert!(journal.host_budget_closure("missing").await.is_err());
    let scope = spending_scope(&journal, "closing", now).await;
    assert_eq!(
        journal.host_budget_closure(&scope.scope_id).await.unwrap(),
        None
    );
    let pending = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    let active = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&active.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    let charged = journal.host_budget_charged(&scope.scope_id).await.unwrap();
    let original = journal
        .close_host_budget_scope(&scope.scope_id, now.into())
        .await
        .unwrap();
    assert_eq!(original.closed_at, UtcTimestamp::from(now));
    assert_eq!(
        journal
            .close_host_budget_scope(&scope.scope_id, (now + Duration::days(1)).into())
            .await
            .unwrap(),
        original
    );
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        charged
    );
    assert_eq!(
        journal
            .host_budget_measured(&scope.scope_id)
            .await
            .unwrap()
            .calls,
        None
    );
    assert!(matches!(
        journal
            .reserve_host_call(&scope.scope_id, maximum, now.into())
            .await,
        Err(HostBudgetError::Refused("host budget scope is closed"))
    ));
    assert!(matches!(
        journal
            .record_host_call_event(&pending.call_id, &HostCallEvent::Dispatch, now.into())
            .await,
        Err(HostBudgetError::Refused("host budget scope is closed"))
    ));

    // Emulate pre-closure INSERTs without the new Rust checks, on expanded schema.
    let template_scope = spending_scope(&journal, "closure-old-writer-template", now).await;
    let template = journal
        .reserve_host_call(&template_scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&template.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    let error = sqlx::query("INSERT INTO host_call_holds(call_id,scope_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at) SELECT 'closed-old-writer',scope_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at FROM host_call_holds WHERE call_id=?")
        .bind(&pending.call_id).execute(&pool).await.unwrap_err();
    assert!(
        error.to_string().contains("host budget scope is closed"),
        "{error}"
    );
    let error = sqlx::query("INSERT INTO host_call_facts(call_id,seq,kind,event_json,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,uncountable,recorded_at) SELECT ?,seq,kind,event_json,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,uncountable,recorded_at FROM host_call_facts WHERE call_id=? AND kind='dispatch'")
        .bind(&pending.call_id).bind(&template.call_id).execute(&pool).await.unwrap_err();
    assert!(
        error.to_string().contains("host budget scope is closed"),
        "{error}"
    );
    pool.close().await;
    assert!(journal
        .host_call_facts(&pending.call_id)
        .await
        .unwrap()
        .is_empty());
    journal
        .record_host_call_event(
            &active.call_id,
            &HostCallEvent::OutcomeUnknown {
                reason: "still collecting the producer".into(),
            },
            (now + Duration::seconds(1)).into(),
        )
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &pending.call_id,
            &HostCallEvent::Unused {
                reason: "never started".into(),
            },
            (now + Duration::seconds(1)).into(),
        )
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &active.call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(2),
                    ..HostCallUsage::default()
                },
            },
            (now + Duration::seconds(2)).into(),
        )
        .await
        .unwrap();
    assert_eq!(
        journal
            .host_budget_measured(&scope.scope_id)
            .await
            .unwrap()
            .calls,
        Some(1)
    );
    assert_eq!(
        journal
            .host_budget_measured(&scope.scope_id)
            .await
            .unwrap()
            .input_tokens,
        Some(2)
    );
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        limits([1, 2, 10, 10, 10, 10])
    );
    assert_eq!(
        journal.host_budget_held(&scope.scope_id).await.unwrap(),
        limits([2, 20, 20, 20, 20, 20])
    );

    let race = spending_scope(&journal, "close-reserve-race", now).await;
    let other = Journal::open(&path).await.unwrap();
    let (closed, reserved) = tokio::join!(
        journal.close_host_budget_scope(&race.scope_id, now.into()),
        other.reserve_host_call(&race.scope_id, maximum, now.into()),
    );
    assert!(closed.is_ok());
    match reserved {
        Ok(hold) => {
            assert!(other
                .record_host_call_event(&hold.call_id, &HostCallEvent::Dispatch, now.into())
                .await
                .is_err());
            assert_eq!(
                other.host_budget_charged(&race.scope_id).await.unwrap(),
                maximum
            );
        }
        Err(HostBudgetError::Refused("host budget scope is closed")) => {
            assert_eq!(
                other.host_budget_charged(&race.scope_id).await.unwrap(),
                limits([0; 6])
            );
        }
        Err(error) => panic!("unexpected reserve/closure race result: {error}"),
    }
    assert!(other
        .reserve_host_call(&race.scope_id, maximum, now.into())
        .await
        .is_err());
    drop(other);

    let overflow = spending_scope(&journal, "close-uncountable", now).await;
    let mut calls = Vec::new();
    for _ in 0..2 {
        let call = journal
            .reserve_host_call(&overflow.scope_id, maximum, now.into())
            .await
            .unwrap();
        journal
            .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
            .await
            .unwrap();
        calls.push(call);
    }
    for (call, input) in calls.iter().zip([u64::MAX, 1]) {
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
    assert!(journal
        .host_budget_measured(&overflow.scope_id)
        .await
        .is_err());
    assert!(journal
        .host_budget_charged(&overflow.scope_id)
        .await
        .is_err());
    // Expiry and uncountable usage cannot roll back the stop gate.
    let late = now + Duration::days(1);
    let closed_error = journal
        .close_host_budget_scope(&overflow.scope_id, late.into())
        .await
        .unwrap();
    assert_eq!(closed_error.closed_at, UtcTimestamp::from(late));
    assert!(journal
        .host_budget_measured(&overflow.scope_id)
        .await
        .is_err());
    assert_eq!(
        journal
            .host_budget_closure(&overflow.scope_id)
            .await
            .unwrap(),
        Some(closed_error.clone())
    );
    drop(journal);
    let reopened = Journal::open(&path).await.unwrap();
    assert_eq!(
        reopened.host_budget_closure(&scope.scope_id).await.unwrap(),
        Some(original)
    );
    assert_eq!(
        reopened
            .host_budget_closure(&overflow.scope_id)
            .await
            .unwrap(),
        Some(closed_error)
    );
    assert!(reopened
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .is_err());
    assert!(reopened
        .host_budget_measured(&overflow.scope_id)
        .await
        .is_err());
}

#[tokio::test]
async fn host_budget_measured_keeps_partial_unknown_overflow_and_charges_separate() {
    let fixture = Fixture::create("host-budget-tests", "measured-usage").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let maximum = limits([1, 10, 10, 10, 10, 10]);
    let scope = spending_scope(&journal, "measured", now).await;
    let zero = HostMeasuredUsage {
        calls: Some(0),
        input_tokens: Some(0),
        output_tokens: Some(0),
        call_wall_clock_seconds: Some(0),
        request_bytes: Some(0),
        response_bytes: Some(0),
    };
    let unknown = HostMeasuredUsage {
        calls: None,
        input_tokens: None,
        output_tokens: None,
        call_wall_clock_seconds: None,
        request_bytes: None,
        response_bytes: None,
    };
    assert_eq!(
        journal.host_budget_measured(&scope.scope_id).await.unwrap(),
        zero
    );
    assert!(journal.host_budget_measured("missing").await.is_err());
    let a = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    assert_eq!(
        journal.host_budget_measured(&scope.scope_id).await.unwrap(),
        unknown
    );
    journal
        .record_host_call_event(&a.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    assert_eq!(
        journal.host_budget_measured(&scope.scope_id).await.unwrap(),
        unknown
    );
    let completed = HostCallEvent::Completed {
        usage: HostCallUsage {
            input_tokens: Some(2),
            output_tokens: None,
            wall_clock_seconds: Some(1),
            request_bytes: Some(2),
            response_bytes: Some(3),
        },
    };
    journal
        .record_host_call_event(&a.call_id, &completed, now.into())
        .await
        .unwrap();
    let b = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&b.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &b.call_id,
            &HostCallEvent::FailedKnown {
                usage: HostCallUsage {
                    input_tokens: Some(5),
                    output_tokens: Some(0),
                    wall_clock_seconds: Some(2),
                    request_bytes: Some(4),
                    response_bytes: None,
                },
                reason: "known failure after consumption".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    let unused = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &unused.call_id,
            &HostCallEvent::Unused {
                reason: "producer never started".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    let expected = HostMeasuredUsage {
        calls: Some(2),
        input_tokens: Some(7),
        output_tokens: None,
        call_wall_clock_seconds: Some(3),
        request_bytes: Some(6),
        response_bytes: None,
    };
    let charged = journal.host_budget_charged(&scope.scope_id).await.unwrap();
    let facts = journal.host_call_facts(&a.call_id).await.unwrap();
    assert_eq!(
        journal.host_budget_measured(&scope.scope_id).await.unwrap(),
        expected
    );
    assert_eq!(charged, limits([2, 7, 10, 3, 6, 13]));
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        charged
    );
    assert_eq!(journal.host_call_facts(&a.call_id).await.unwrap(), facts);
    assert_eq!(
        journal.host_budget_held(&scope.scope_id).await.unwrap(),
        limits([3, 30, 30, 30, 30, 30])
    );

    let ambiguous = spending_scope(&journal, "measured-unknown", now).await;
    let call = journal
        .reserve_host_call(&ambiguous.scope_id, maximum, now.into())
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
                reason: "lost completion".into(),
            },
            now.into(),
        )
        .await
        .unwrap();

    let legacy = spending_scope(&journal, "measured-legacy", now).await;
    let template = journal
        .reserve_host_call(&legacy.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &template.call_id,
            &HostCallEvent::Unused {
                reason: "tracked call unused".into(),
            },
            now.into(),
        )
        .await
        .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::query("INSERT INTO host_call_holds(call_id,scope_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at) SELECT 'measured-old-writer',scope_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at FROM host_call_holds WHERE call_id=?")
        .bind(&template.call_id).execute(&pool).await.unwrap();
    pool.close().await;
    assert_eq!(
        journal
            .host_budget_measured(&legacy.scope_id)
            .await
            .unwrap(),
        unknown
    );

    let huge = spending_scope(&journal, "measured-overflow", now).await;
    let mut calls = Vec::new();
    for _ in 0..3 {
        let call = journal
            .reserve_host_call(&huge.scope_id, maximum, now.into())
            .await
            .unwrap();
        journal
            .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
            .await
            .unwrap();
        calls.push(call);
    }
    let oversized = HostCallEvent::Completed {
        usage: HostCallUsage {
            input_tokens: Some(u64::MAX),
            ..HostCallUsage::default()
        },
    };
    journal
        .record_host_call_event(&calls[0].call_id, &oversized, now.into())
        .await
        .unwrap();
    // Unknown calls do not hide a known subtotal's overflow.
    journal
        .record_host_call_event(
            &calls[1].call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(1),
                    ..HostCallUsage::default()
                },
            },
            now.into(),
        )
        .await
        .unwrap();
    assert!(matches!(
        journal.host_budget_measured(&huge.scope_id).await,
        Err(HostBudgetError::Refused(
            "aggregate measured host usage exceeds u64 range"
        ))
    ));
    assert_eq!(
        journal.host_call_facts(&calls[0].call_id).await.unwrap()[1].event,
        oversized
    );

    let full = spending_scope(&journal, "measured-full-u64", now).await;
    let call = journal
        .reserve_host_call(&full.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&call.call_id, &oversized, now.into())
        .await
        .unwrap();
    assert_eq!(
        journal
            .host_budget_measured(&full.scope_id)
            .await
            .unwrap()
            .input_tokens,
        Some(u64::MAX)
    );
    assert!(journal.host_budget_charged(&full.scope_id).await.is_err());
    drop(journal);
    let reopened = Journal::open(&path).await.unwrap();
    assert_eq!(
        reopened
            .host_budget_measured(&scope.scope_id)
            .await
            .unwrap(),
        expected
    );
    assert_eq!(
        reopened
            .host_budget_measured(&ambiguous.scope_id)
            .await
            .unwrap(),
        unknown
    );
    assert_eq!(
        reopened
            .host_budget_charged(&ambiguous.scope_id)
            .await
            .unwrap(),
        maximum
    );
    assert_eq!(
        reopened
            .host_budget_measured(&legacy.scope_id)
            .await
            .unwrap(),
        unknown
    );
    assert!(reopened.host_budget_measured(&huge.scope_id).await.is_err());
}

#[tokio::test]
async fn host_call_facts_keep_unknown_overrun_replay_and_unused_charges_honest() {
    let fixture = Fixture::create("host-budget-tests", "call-facts").unwrap();
    let path = fixture.join("node.db");
    let journal = Journal::open(&path).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let maximum = limits([1, 10, 10, 10, 10, 10]);
    let scope = spending_scope(&journal, "facts", now).await;
    let unused = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    let empty = HostCallEvent::Completed {
        usage: HostCallUsage::default(),
    };
    assert!(journal
        .record_host_call_event(&unused.call_id, &empty, now.into())
        .await
        .is_err());
    let release = HostCallEvent::Unused {
        reason: "producer never started".into(),
    };
    let original = journal
        .record_host_call_event(&unused.call_id, &release, now.into())
        .await
        .unwrap();
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        limits([0; 6])
    );
    assert_eq!(
        journal
            .record_host_call_event(
                &unused.call_id,
                &release,
                (now + Duration::seconds(1)).into()
            )
            .await
            .unwrap(),
        original
    );
    assert!(journal
        .record_host_call_event(&unused.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .is_err());
    assert!(journal
        .record_host_call_event(
            &unused.call_id,
            &HostCallEvent::Unused {
                reason: "different".into()
            },
            now.into()
        )
        .await
        .is_err());

    let used = journal
        .reserve_host_call(&scope.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&used.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    assert!(
        journal
            .record_host_call_event(&used.call_id, &HostCallEvent::Dispatch, now.into())
            .await
            .is_err(),
        "a replay cannot authorize another start"
    );
    let unknown = HostCallEvent::OutcomeUnknown {
        reason: "cancelled after boundary".into(),
    };
    let unknown_fact = journal
        .record_host_call_event(&used.call_id, &unknown, (now + Duration::seconds(1)).into())
        .await
        .unwrap();
    assert!(journal
        .record_host_call_event(&used.call_id, &release, now.into())
        .await
        .is_err());
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        maximum
    );
    let completed = HostCallEvent::Completed {
        usage: HostCallUsage {
            input_tokens: Some(2),
            wall_clock_seconds: Some(1),
            request_bytes: Some(3),
            ..HostCallUsage::default()
        },
    };
    let other = Journal::open(&path).await.unwrap();
    let (left, right) = tokio::join!(
        journal.record_host_call_event(
            &used.call_id,
            &completed,
            (now + Duration::seconds(2)).into()
        ),
        other.record_host_call_event(
            &used.call_id,
            &completed,
            (now + Duration::seconds(3)).into()
        ),
    );
    assert_eq!(
        left.unwrap(),
        right.unwrap(),
        "one immutable fact wins both replays"
    );
    drop(other);
    let partial = limits([1, 2, 10, 1, 3, 10]);
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        partial
    );
    assert_eq!(
        journal
            .record_host_call_event(&used.call_id, &unknown, (now + Duration::seconds(3)).into())
            .await
            .unwrap(),
        unknown_fact
    );
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        partial,
        "replaying old unknown evidence cannot restore a larger/latest charge"
    );
    assert!(
        journal
            .record_host_call_event(&used.call_id, &empty, now.into())
            .await
            .is_err(),
        "contradictory completion cannot overwrite"
    );
    assert_eq!(
        journal.host_call_facts(&used.call_id).await.unwrap().len(),
        3
    );
    let late = journal
        .reserve_host_call(
            &scope.scope_id,
            maximum,
            (now + Duration::seconds(3)).into(),
        )
        .await
        .unwrap();
    assert!(journal
        .record_host_call_event(&late.call_id, &HostCallEvent::Dispatch, scope.deadline)
        .await
        .is_err());
    journal
        .record_host_call_event(&late.call_id, &release, scope.deadline)
        .await
        .unwrap();
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        partial
    );
    assert_eq!(
        journal.host_budget_held(&scope.scope_id).await.unwrap(),
        limits([3, 30, 30, 30, 30, 30]),
        "original maxima were not rewritten"
    );

    let overrun = spending_scope(&journal, "overrun", now).await;
    let a = journal
        .reserve_host_call(&overrun.scope_id, maximum, now.into())
        .await
        .unwrap();
    let b = journal
        .reserve_host_call(&overrun.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&a.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &a.call_id,
            &HostCallEvent::Completed {
                usage: HostCallUsage {
                    input_tokens: Some(40),
                    output_tokens: Some(0),
                    wall_clock_seconds: Some(0),
                    request_bytes: Some(0),
                    response_bytes: Some(0),
                },
            },
            now.into(),
        )
        .await
        .unwrap();
    assert_eq!(
        journal
            .host_budget_charged(&overrun.scope_id)
            .await
            .unwrap(),
        limits([2, 50, 10, 10, 10, 10])
    );
    assert!(
        journal
            .record_host_call_event(&b.call_id, &HostCallEvent::Dispatch, now.into())
            .await
            .is_err(),
        "already-held work must stop after a measured overrun"
    );
    assert!(journal
        .reserve_host_call(&overrun.scope_id, maximum, now.into())
        .await
        .is_err());
    journal
        .record_host_call_event(&b.call_id, &release, now.into())
        .await
        .unwrap();
    assert_eq!(
        journal
            .host_budget_charged(&overrun.scope_id)
            .await
            .unwrap()
            .dimensions()
            .input_tokens,
        Some(40)
    );

    let huge = spending_scope(&journal, "uncountable", now).await;
    let huge_call = journal
        .reserve_host_call(&huge.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(&huge_call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    let huge_fact = HostCallEvent::FailedKnown {
        usage: HostCallUsage {
            input_tokens: Some(u64::MAX),
            ..HostCallUsage::default()
        },
        reason: "measured beyond exact accounting range".into(),
    };
    journal
        .record_host_call_event(&huge_call.call_id, &huge_fact, now.into())
        .await
        .unwrap();
    assert!(journal.host_budget_charged(&huge.scope_id).await.is_err());
    assert!(journal
        .reserve_host_call(&huge.scope_id, maximum, now.into())
        .await
        .is_err());
    assert_eq!(
        journal.host_call_facts(&huge_call.call_id).await.unwrap()[1].event,
        huge_fact
    );

    let ambiguous = spending_scope(&journal, "restart-unknown", now).await;
    let ambiguous_call = journal
        .reserve_host_call(&ambiguous.scope_id, maximum, now.into())
        .await
        .unwrap();
    journal
        .record_host_call_event(
            &ambiguous_call.call_id,
            &HostCallEvent::Dispatch,
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_host_call_event(&ambiguous_call.call_id, &unknown, now.into())
        .await
        .unwrap();

    // The old INSERT omits the new marker, exactly as a migration6 writer does.
    let legacy = spending_scope(&journal, "legacy", now).await;
    let new_hold = journal
        .reserve_host_call(&legacy.scope_id, maximum, now.into())
        .await
        .unwrap();
    let pool =
        sqlx::SqlitePool::connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&path))
            .await
            .unwrap();
    sqlx::query("INSERT INTO host_call_holds(call_id,scope_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at) SELECT 'old-untracked',scope_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes,recorded_at FROM host_call_holds WHERE call_id=?")
        .bind(&new_hold.call_id).execute(&pool).await.unwrap();
    pool.close().await;
    for event in [&HostCallEvent::Dispatch, &release] {
        assert!(journal
            .record_host_call_event("old-untracked", event, now.into())
            .await
            .is_err());
    }
    assert_eq!(
        journal.host_budget_charged(&legacy.scope_id).await.unwrap(),
        limits([2, 20, 20, 20, 20, 20])
    );
    drop(journal);

    let reopened = Journal::open(&path).await.unwrap();
    reopened
        .recover((now + Duration::seconds(4)).into())
        .await
        .unwrap();
    assert_eq!(
        reopened.host_budget_charged(&scope.scope_id).await.unwrap(),
        partial
    );
    assert_eq!(
        reopened
            .host_budget_charged(&ambiguous.scope_id)
            .await
            .unwrap(),
        maximum
    );
    assert!(reopened
        .reserve_host_call(
            &ambiguous.scope_id,
            maximum,
            (now + Duration::seconds(4)).into()
        )
        .await
        .is_err());
    assert!(reopened
        .record_host_call_event(
            &ambiguous_call.call_id,
            &HostCallEvent::Dispatch,
            (now + Duration::seconds(4)).into()
        )
        .await
        .is_err());
    assert_eq!(
        reopened.host_call_facts(&huge_call.call_id).await.unwrap()[1].event,
        huge_fact
    );
    assert!(reopened.host_budget_charged(&huge.scope_id).await.is_err());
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
    let sampled = DateTime::from_timestamp(now.timestamp(), 123_456_789).unwrap();
    let cutoff = sampled + Duration::seconds(1);
    assert!(
        journal
            .record_host_budget_scope(
                "deadline-precision",
                one,
                (cutoff + Duration::nanoseconds(1)).into(),
                sampled.into(),
            )
            .await
            .is_err(),
        "the finite seconds limit must not round down a later deadline"
    );
    let precise_scope = journal
        .record_host_budget_scope("deadline-precision", one, cutoff.into(), sampled.into())
        .await
        .unwrap();
    let reader = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&path)
            .read_only(true),
    )
    .await
    .unwrap();
    let stored_dates: (String, String) =
        sqlx::query_as("SELECT created_at, deadline FROM host_budget_scopes WHERE scope_id = ?")
            .bind(&precise_scope.scope_id)
            .fetch_one(&reader)
            .await
            .unwrap();
    assert_eq!(stored_dates, (sampled.to_rfc3339(), cutoff.to_rfc3339()));
    reader.close().await;

    prepared(&journal, "parent-bound", now).await;
    assert!(journal
        .record_host_budget_scope(
            "parent-bound",
            limits([101, 10, 10, 10, 10, 10]),
            (now + Duration::seconds(1)).into(),
            now.into(),
        )
        .await
        .is_err());
    assert!(journal
        .record_host_budget_scope(
            "parent-bound",
            limits([10; 6]),
            (now + Duration::seconds(301)).into(),
            now.into(),
        )
        .await
        .is_err());
    let bounded = journal
        .record_host_budget_scope(
            "parent-bound",
            limits([10; 6]),
            (now + Duration::seconds(1)).into(),
            now.into(),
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
            (now + Duration::seconds(1)).into(),
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_dispatch("integer-bound", None, now.into())
        .await
        .unwrap();
    let largest = limits([1, 1, 1, 1, i64::MAX as u64, 1]);
    journal
        .reserve_host_call(&integer.scope_id, largest, now.into())
        .await
        .unwrap();
    assert!(journal
        .reserve_host_call(&integer.scope_id, one, now.into())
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
            .record_host_budget_scope(
                &tag,
                limits(caps),
                (now + Duration::milliseconds(500)).into(),
                now.into(),
            )
            .await
            .unwrap();
        assert!(journal
            .reserve_host_call(&scope.scope_id, one, now.into())
            .await
            .is_err());
        assert_eq!(
            journal.host_budget_held(&scope.scope_id).await.unwrap(),
            limits([0; 6])
        );
        journal
            .record_dispatch(&tag, None, now.into())
            .await
            .unwrap();
        let hold = journal
            .reserve_host_call(&scope.scope_id, one, now.into())
            .await
            .unwrap();
        assert_eq!(hold.maximum, one);
        assert!(!hold.call_id.is_empty());
        assert_eq!(hold.scope_id, scope.scope_id);
        assert!(journal
            .reserve_host_call(&scope.scope_id, one, now.into())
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
            (now + Duration::seconds(5)).into(),
            now.into(),
        )
        .await
        .unwrap();
    let original_binding = scope.binding.clone();
    let original_deadline = scope.deadline;
    // A refreshed admission has a new delivery cursor. The existing host scope
    // must retain its original binding and limits despite the new parent data.
    command_at_cursor(&journal, "frozen", now + Duration::seconds(1), "2").await;
    assert!(
        journal
            .record_host_budget_scope(
                "frozen",
                limits([10; 6]),
                (now + Duration::seconds(6)).into(),
                now.into(),
            )
            .await
            .is_err(),
        "a second registration cannot renew or enlarge the scope"
    );
    let frozen = journal.host_budget_scope(&scope.scope_id).await.unwrap();
    assert_eq!(frozen.binding, original_binding);
    assert_eq!(frozen.deadline, original_deadline);
    assert_eq!(frozen.limits, scope.limits);
    journal
        .record_dispatch("frozen", None, now.into())
        .await
        .unwrap();
    journal
        .reserve_host_call(&scope.scope_id, one, now.into())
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
            (now + Duration::seconds(5)).into(),
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_dispatch("race", None, now.into())
        .await
        .unwrap();
    let other = Journal::open(&path).await.unwrap();
    let (left, right) = tokio::join!(
        journal.reserve_host_call(&race.scope_id, one, now.into()),
        other.reserve_host_call(&race.scope_id, one, now.into()),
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
    reopened
        .recover((now + Duration::seconds(1)).into())
        .await
        .unwrap();
    assert!(
        reopened
            .reserve_host_call(&scope.scope_id, one, (now + Duration::seconds(1)).into())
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
