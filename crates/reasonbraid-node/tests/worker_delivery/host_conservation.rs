//! Prepared host composition through current node8; no producer/issuer is started.
use super::*;
use reasonbraid_core::WorkReportV8;
use reasonbraid_node::{HostBudgetLimits, HostCallEvent, HostCallUsage, HostTurnOutcome};

fn dimensions(calls: u64, input: u64, output: u64, seconds: u64) -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(calls),
        input_tokens: Some(input),
        output_tokens: Some(output),
        wall_clock_seconds: Some(seconds),
    }
}

#[tokio::test]
async fn counted_host_conservation_keeps_two_calls_and_unknown_parent_charge_through_http() {
    for failed in [false, true] {
        let stub = StubControlPlane::start().await;
        let (_fixture, node) = node_at(&stub, "host-conservation").await;
        node.reconcile().await.unwrap();
        let parent = dimensions(3, 100, 100, 60);
        let command = seed_with_reservation(
            node.journal(),
            "host-conservation",
            serde_json::to_value(parent).unwrap(),
        )
        .await;
        let now = Utc::now();
        let operation = node
            .journal()
            .ensure_operation(&command, now.into())
            .await
            .unwrap()
            .operation_id;
        let attempt = "patt_host_conservation";
        node.journal()
            .prepare_attempt(attempt, &operation, now.into())
            .await
            .unwrap();
        // This test owns one legitimate local hold. A recovered data object is
        // never used to manufacture local credit or a second settlement.
        let local = LocalBudget::new(parent);
        local.try_reserve(&parent).await.unwrap();
        let scope = node
            .journal()
            .record_host_budget_scope(
                attempt,
                HostBudgetLimits::new(dimensions(3, 30, 30, 30), 96, 96).unwrap(),
                (now + chrono::Duration::seconds(30)).into(),
                now.into(),
            )
            .await
            .unwrap();
        node.journal()
            .record_dispatch(attempt, None, now.into())
            .await
            .unwrap();
        let one = HostBudgetLimits::new(dimensions(1, 10, 10, 10), 32, 32).unwrap();
        let mut calls = Vec::new();
        for _ in 0..3 {
            calls.push(
                node.journal()
                    .reserve_host_call(&scope.scope_id, one, now.into())
                    .await
                    .unwrap(),
            );
        }
        assert!(
            node.journal()
                .reserve_host_call(&scope.scope_id, one, now.into())
                .await
                .is_err(),
            "aggregate finite cap refuses another hold"
        );
        for (index, call) in calls.iter().take(2).enumerate() {
            node.journal()
                .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
                .await
                .unwrap();
            let fact = if index == 0 {
                HostCallEvent::Completed {
                    usage: HostCallUsage {
                        input_tokens: Some(2),
                        ..HostCallUsage::default()
                    },
                }
            } else {
                HostCallEvent::FailedKnown {
                    reason: "known child failure".into(),
                    usage: HostCallUsage {
                        input_tokens: Some(5),
                        output_tokens: Some(0),
                        ..HostCallUsage::default()
                    },
                }
            };
            node.journal()
                .record_host_call_event(&call.call_id, &fact, now.into())
                .await
                .unwrap();
        }
        node.journal()
            .close_host_budget_scope(&scope.scope_id, now.into())
            .await
            .unwrap();
        let outcome = if failed {
            HostTurnOutcome::FailedKnown {
                reason: "host turn failed".into(),
            }
        } else {
            HostTurnOutcome::Completed {
                content: "host answer".into(),
            }
        };
        assert!(
            node.journal()
                .record_host_terminal_v8(
                    &scope.scope_id,
                    "evt_host_conservation",
                    5,
                    &outcome,
                    now.into()
                )
                .await
                .is_err(),
            "a pending third call has no proven terminal count"
        );
        assert_eq!(local.consumed().await, parent, "no inferred local refund");
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(
            node.journal()
                .reserve_host_call(&scope.scope_id, one, now.into())
                .await
                .is_err(),
            "closure never reopens admission"
        );
        // This hold's tracked lifecycle never crossed Dispatch, so explicit
        // unused evidence is legal. No timestamp or failure invented that proof.
        node.journal()
            .record_host_call_event(
                &calls[2].call_id,
                &HostCallEvent::Unused {
                    reason: "never dispatched".into(),
                },
                now.into(),
            )
            .await
            .unwrap();
        let receipt = node
            .journal()
            .record_host_terminal_v8(
                &scope.scope_id,
                "evt_host_conservation",
                5,
                &outcome,
                now.into(),
            )
            .await
            .unwrap();
        assert!(!receipt.already_known());
        assert_eq!(receipt.parent().dimensions, parent);
        let measured = BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(7),
            output_tokens: None,
            wall_clock_seconds: Some(5),
        };
        let charge = dimensions(2, 7, 100, 5);
        assert_eq!(receipt.measured(), measured);
        assert_eq!(
            receipt.charge(),
            charge,
            "unknown output retains original root100, not inner30"
        );
        local.settle(&parent, &receipt.charge()).await;
        assert_eq!(local.consumed().await, charge);
        assert!(local.try_reserve(&dimensions(2, 0, 0, 0)).await.is_err());
        assert!(local.try_reserve(&dimensions(0, 0, 1, 0)).await.is_err());
        assert_eq!(
            local.consumed().await,
            charge,
            "refused spend preserves consumption"
        );
        let event = receipt.event();
        assert_eq!(
            node.deliver_journaled_event(&operation, &event.event_id, &event.payload)
                .await
                .unwrap(),
            EventDelivery::Delivered
        );
        let sent = stub.events();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].channel_version, HOST_TERMINAL_REPORT_VERSION);
        assert_eq!(sent[0].operation_id, operation);
        assert_eq!(sent[0].event_id, event.event_id);
        assert_eq!(sent[0].payload, event.payload);
        let typed: WorkReportV8 = serde_json::from_value(sent[0].payload.clone()).unwrap();
        let wire_usage = match typed {
            WorkReportV8::WorkResult(result) if !failed => {
                assert_eq!(result.command_id, command);
                assert_eq!(result.attempt_id.as_deref(), Some(attempt));
                result.usage.unwrap()
            }
            WorkReportV8::WorkFailed(failure) if failed => {
                assert_eq!(failure.command_id, command);
                assert_eq!(failure.attempt_id, attempt);
                failure.usage.unwrap()
            }
            other => panic!("wrong host terminal report: {other:?}"),
        };
        assert_eq!(wire_usage.dimensions(), measured);
        // This is the exact shared core policy the central own-row settlement
        // calls. It qualifies arithmetic, not a server/PG/HTTP accounting fold.
        assert_eq!(wire_usage.dimensions().unknown_charged_at(&parent), charge);
        assert!(
            serde_json::from_value::<reasonbraid_core::WorkReportV7>(sent[0].payload.clone())
                .is_err()
        );
        let replay = node
            .journal()
            .record_host_terminal_v8(
                &scope.scope_id,
                "evt_host_conservation",
                5,
                &outcome,
                (now + chrono::Duration::seconds(1)).into(),
            )
            .await
            .unwrap();
        assert!(replay.already_known());
        assert_eq!(replay.event(), receipt.event());
        assert_eq!(replay.recorded_at(), receipt.recorded_at());
        assert_eq!(
            local.consumed().await,
            charge,
            "test owner never settles a replay again"
        );
        assert_eq!(
            stub.events().len(),
            1,
            "journal replay alone has no HTTP side effect"
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
    }
}
