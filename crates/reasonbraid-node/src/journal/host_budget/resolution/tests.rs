//! Isolated SQLite evidence selection, not producer or Node authority.
use super::*;
use crate::CommandInput;
use chrono::{DateTime, Duration, Utc};
use reasonbraid_core::{fixture::Fixture, BudgetDimensions, ReservationReference};
use serde_json::json;

fn limits(calls: u64, tokens: u64) -> super::super::HostBudgetLimits {
    super::super::HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(calls),
            input_tokens: Some(tokens),
            output_tokens: Some(tokens),
            wall_clock_seconds: Some(tokens),
        },
        100 * calls,
        100 * calls,
    )
    .unwrap()
}
async fn setup(
    tag: &str,
) -> (
    Fixture,
    Journal,
    HostBudgetScope,
    HostCallHold,
    DateTime<Utc>,
) {
    let fixture = Fixture::create("host-resolution-tests", tag).unwrap();
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let payload = json!({"kind":"contribute","reservation":ReservationReference {
        reservation_id:format!("res_{}",uuid::Uuid::now_v7()),
        dimensions: BudgetDimensions { calls:Some(100),input_tokens:Some(100),output_tokens:Some(100),wall_clock_seconds:Some(300) },
        issued_at: now.into(), expires_at: (now + Duration::seconds(300)).into(),
    }});
    let decided = now.to_rfc3339();
    journal
        .record_command(
            &CommandInput {
                command_id: tag,
                tenant_id: "tenant",
                thread_id: "thread",
                payload: &payload,
                authz_ref: Some("original-authorization"),
                policy_digest: Some("original-policy"),
                decided_at: Some(&decided),
                revocation_epoch: Some(7),
                server_cursor: "1",
            },
            now.into(),
        )
        .await
        .unwrap();
    let operation = journal
        .ensure_operation(tag, now.into())
        .await
        .unwrap()
        .operation_id;
    journal
        .prepare_attempt(tag, &operation, now.into())
        .await
        .unwrap();
    let scope = journal
        .record_host_budget_scope(
            tag,
            limits(3, 30),
            (now + Duration::seconds(5)).into(),
            now.into(),
        )
        .await
        .unwrap();
    journal
        .record_dispatch(tag, None, now.into())
        .await
        .unwrap();
    let call = journal
        .reserve_host_call(&scope.scope_id, limits(1, 10), now.into())
        .await
        .unwrap();
    (fixture, journal, scope, call, now)
}

#[tokio::test]
async fn bound_host_fixture_resolution_storage_unused_unknown_late_counts_and_replay() {
    let (_fixture, journal, scope, call, now) = setup("resolution-unused").await;
    assert!(journal
        .resolve_bound_host_call(&scope, &call, None, false, now.into())
        .await
        .is_err());
    assert!(journal
        .host_call_facts(&call.call_id)
        .await
        .unwrap()
        .is_empty());
    journal
        .close_host_budget_scope(&scope.scope_id, (now + Duration::seconds(6)).into())
        .await
        .unwrap();
    let unused = journal
        .resolve_bound_host_call(
            &scope,
            &call,
            None,
            true,
            (now + Duration::seconds(7)).into(),
        )
        .await
        .unwrap();
    assert!(matches!(unused.event, HostCallEvent::Unused { .. }));
    let replay = journal
        .resolve_bound_host_call(
            &scope,
            &call,
            None,
            true,
            (now + Duration::seconds(20)).into(),
        )
        .await
        .unwrap();
    assert_eq!(replay.recorded_at, unused.recorded_at);
    assert_eq!(replay.sequence, unused.sequence);
    assert_eq!(
        journal.host_call_facts(&call.call_id).await.unwrap().len(),
        1
    );
    assert_eq!(
        journal
            .host_budget_charged(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(0)
    );

    let (_fixture, journal, scope, call, now) = setup("resolution-late-known").await;
    let usage = HostCallUsage {
        input_tokens: Some(2),
        output_tokens: None,
        ..HostCallUsage::default()
    };
    assert!(journal
        .resolve_bound_host_call(&scope, &call, Some(&usage), false, now.into())
        .await
        .is_err());
    journal
        .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    journal
        .close_host_budget_scope(&scope.scope_id, (now + Duration::seconds(6)).into())
        .await
        .unwrap();
    let unknown = journal
        .resolve_bound_host_call(
            &scope,
            &call,
            None,
            true,
            (now + Duration::seconds(7)).into(),
        )
        .await
        .unwrap();
    assert!(matches!(
        unknown.event,
        HostCallEvent::OutcomeUnknown { .. }
    ));
    assert_eq!(
        journal.host_budget_charged(&scope.scope_id).await.unwrap(),
        call.maximum
    );
    let known = journal
        .resolve_bound_host_call(
            &scope,
            &call,
            Some(&usage),
            false,
            (now + Duration::seconds(8)).into(),
        )
        .await
        .unwrap();
    assert_eq!(
        known.event,
        HostCallEvent::Completed {
            usage: usage.clone()
        }
    );
    let replay = journal
        .resolve_bound_host_call(
            &scope,
            &call,
            Some(&usage),
            false,
            (now + Duration::seconds(30)).into(),
        )
        .await
        .unwrap();
    assert_eq!(replay.recorded_at, known.recorded_at);
    assert_eq!(replay.sequence, known.sequence);
    let charge = journal
        .host_budget_charged(&scope.scope_id)
        .await
        .unwrap()
        .dimensions();
    assert_eq!(charge.input_tokens, Some(2));
    assert_eq!(charge.output_tokens, Some(10));
    assert_eq!(
        journal.host_call_facts(&call.call_id).await.unwrap().len(),
        3
    );
}

#[tokio::test]
async fn bound_host_fixture_resolution_storage_refuses_changed_origin_and_keeps_overrun() {
    let (_fixture, journal, scope, call, now) = setup("resolution-origin").await;
    let mut changed = scope.clone();
    changed.binding["policy_digest"] = json!("foreign");
    assert!(journal
        .resolve_bound_host_call(&changed, &call, None, true, now.into())
        .await
        .is_err());
    let mut changed = call.clone();
    changed.maximum = limits(1, 9);
    assert!(journal
        .resolve_bound_host_call(&scope, &changed, None, true, now.into())
        .await
        .is_err());
    let mut changed = call.clone();
    changed.scope_id = "foreign".into();
    assert!(journal
        .resolve_bound_host_call(&scope, &changed, None, true, now.into())
        .await
        .is_err());
    sqlx::query("UPDATE host_call_holds SET boundary_tracked=0 WHERE call_id=?")
        .bind(&call.call_id)
        .execute(&journal.pool)
        .await
        .unwrap();
    assert!(journal
        .resolve_bound_host_call(&scope, &call, None, true, now.into())
        .await
        .is_err());
    assert!(journal
        .host_call_facts(&call.call_id)
        .await
        .unwrap()
        .is_empty());

    let (_fixture, journal, scope, call, now) = setup("resolution-overrun").await;
    journal
        .record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into())
        .await
        .unwrap();
    let usage = HostCallUsage {
        input_tokens: Some(20),
        output_tokens: Some(0),
        ..HostCallUsage::default()
    };
    journal
        .resolve_bound_host_call(&scope, &call, Some(&usage), false, now.into())
        .await
        .unwrap();
    assert_eq!(
        journal
            .host_budget_charged(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .input_tokens,
        Some(20)
    );
    assert_eq!(
        journal
            .host_budget_charged(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .output_tokens,
        Some(0)
    );
}

#[tokio::test]
async fn bound_host_fixture_resolution_storage_serializes_dispatch_race() {
    let (_fixture, journal, scope, call, now) = setup("resolution-race").await;
    let other = Journal::open(journal.path()).await.unwrap();
    let (dispatch, resolution) = tokio::join!(
        other.record_host_call_event(&call.call_id, &HostCallEvent::Dispatch, now.into()),
        journal.resolve_bound_host_call(&scope, &call, None, true, now.into())
    );
    let resolved = resolution.unwrap();
    let facts = journal.host_call_facts(&call.call_id).await.unwrap();
    if matches!(resolved.event, HostCallEvent::Unused { .. }) {
        assert!(dispatch.is_err());
        assert_eq!(facts.len(), 1);
    } else {
        assert!(dispatch.is_ok());
        assert!(matches!(
            resolved.event,
            HostCallEvent::OutcomeUnknown { .. }
        ));
        assert_eq!(facts.len(), 2);
    }
    assert!(
        !(facts
            .iter()
            .any(|f| matches!(f.event, HostCallEvent::Unused { .. }))
            && facts
                .iter()
                .any(|f| matches!(f.event, HostCallEvent::Dispatch)))
    );
}
