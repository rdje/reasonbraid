//! WP5 budget tests, node side (`PHASE-0.5.2`): the supervisor's dispatch gate — no
//! provider dispatch without an applicable reservation, local headroom enforced,
//! settlement with actual usage, and an indeterminate attempt KEEPING its hold
//! (§14.6: release only amounts not potentially consumed). These are the "denial tests
//! cross both server and node boundaries" node leg; the server leg is
//! `crates/reasonbraid-server/tests/budget.rs`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use reasonbraid_adapter::{
    Adapter, AdapterCapabilities, AttemptEvent, AttemptHandle, AttemptStream, CancellationOutcome,
    CancellationStrength, DispatchAck, FakeAdapter, InvokeOutcome, NormalizedUsage,
    PolicyInjectionMode, RunRequest, ScriptStep, StatusLookupOutcome, StatusLookupSpec,
    UsageConfidence,
};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::{BudgetDimensions, ReservationReference, UtcTimestamp};
use reasonbraid_node::{execute_attempt, CommandInput, Journal, LocalBudget};
use serde_json::{json, Value};

/// A fixture directory for one test, created exclusively on the repository's own
/// volume and REMOVED when the test passes (`SIGNOFF-REPAIR.11.2.1.3.2.2`). A
/// failing test keeps its fixture, and everything in it, as the diagnostic.
///
/// ⚠️ The guard must be BOUND to a local: as a temporary it would be dropped at
/// the end of its statement, taking the journal file with it. Every call site
/// below binds it and reads the journal as `fixture.join("node.db")`.
fn journal_fixture(name: &str) -> Fixture {
    Fixture::create("journal-tests", name).expect("the fixture directory is new")
}

fn run_request() -> RunRequest {
    RunRequest {
        payload: json!({ "prompt": "ok" }),
        deadline: None,
        budget_hint: None,
    }
}

fn reservation(tag: &str, calls: Option<u64>, tokens: Option<u64>) -> ReservationReference {
    held_for(tag, calls, tokens, 600_000)
}

/// The same reservation with an explicit dispatch window. A negative duration
/// closes it; this says nothing about release of potentially consumed allowance.
fn held_for(
    tag: &str,
    calls: Option<u64>,
    tokens: Option<u64>,
    window_ms: i64,
) -> ReservationReference {
    let issued_at = UtcTimestamp::now();
    ReservationReference {
        reservation_id: format!("res_{tag}"),
        dimensions: BudgetDimensions {
            calls,
            input_tokens: tokens,
            output_tokens: tokens,
            wall_clock_seconds: Some(3600),
        },
        issued_at,
        expires_at: issued_at.checked_add_millis(window_ms).unwrap(),
    }
}

fn local(ceiling_calls: u64, ceiling_tokens: u64) -> LocalBudget {
    LocalBudget::new(BudgetDimensions {
        calls: Some(ceiling_calls),
        input_tokens: Some(ceiling_tokens),
        output_tokens: Some(ceiling_tokens),
        wall_clock_seconds: Some(10_000),
    })
}

async fn seed_operation(journal: &Journal, tag: &str) -> String {
    let command_id = format!("cmd_{tag}");
    let payload = json!({ "operation": "contribute" });
    journal
        .record_command(
            &CommandInput {
                command_id: &command_id,
                tenant_id: "ten_00000000-0000-7000-8000-000000000000",
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: None,
                policy_digest: None,
                decided_at: None,
                revocation_epoch: None,
                server_cursor: "1",
            },
            UtcTimestamp::now(),
        )
        .await
        .expect("record command");
    journal
        .ensure_operation(&command_id, UtcTimestamp::now())
        .await
        .expect("ensure operation")
        .operation_id
}

/// A terminal journal failure retains the hold; successful reports keep
/// independent measured dimensions before conservative settlement.
#[tokio::test]
async fn metered_terminal_report_keeps_local_hold_when_journal_commit_fails() {
    use reasonbraid_node::{
        execute_attempt_emitting, execute_attempt_reporting, ExecutionReport, ResultEvent,
        TerminalEventBuilders,
    };
    let fixture = journal_fixture("metered-terminal-collision");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let operation = seed_operation(&journal, "metered-terminal-collision").await;
    let original = json!({"original":"retain this event"});
    journal
        .record_outgoing_event("collision", &operation, &original, UtcTimestamp::now())
        .await
        .unwrap();
    let reference = reservation("metered-terminal-collision", Some(3), Some(20));
    let budget = local(10, 100);
    let adapter = scripted(vec![ScriptStep::Complete {
        usage: Some(json!({"input_tokens":4,"output_tokens":0})),
    }]);
    let event = |_: &ExecutionReport| ResultEvent {
        event_id: "collision".into(),
        payload: json!({"replacement":"must roll back"}),
    };
    let result = execute_attempt_emitting(
        &journal,
        &adapter,
        &operation,
        &run_request(),
        &reference,
        &budget,
        &event,
    )
    .await;
    let error = result.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("UNIQUE constraint failed: outgoing_events.event_id"),
        "{error}"
    );
    let pending = journal.pending_events().await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        serde_json::from_str::<Value>(&pending[0].payload).unwrap(),
        original
    );
    assert_eq!(
        budget.consumed().await,
        reference.dimensions,
        "a failed durable completion must retain its full local hold"
    );
    let attempts = journal.attempts_for_operation(&operation).await.unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "dispatched");

    for (tag, steps, lookup, state, input, output) in [
        (
            "metered-completed",
            vec![ScriptStep::Complete {
                usage: Some(json!({"input_tokens":4,"output_tokens":0})),
            }],
            StatusLookupSpec::Unsupported,
            "completed",
            Some(4),
            Some(0),
        ),
        (
            "metered-failed",
            vec![ScriptStep::FailKnown {
                reason: "failed".into(),
                usage: None,
            }],
            StatusLookupSpec::Unsupported,
            "failed_known",
            None,
            None,
        ),
        (
            "metered-failed-with-partial-usage",
            vec![ScriptStep::FailKnown {
                reason: "failed with a usage receipt".into(),
                usage: Some(NormalizedUsage {
                    input_tokens: Some(24),
                    output_tokens: None,
                    cost: None,
                    confidence: UsageConfidence::Exact,
                }),
            }],
            StatusLookupSpec::Unsupported,
            "failed_known",
            Some(24),
            None,
        ),
        (
            "metered-failed-estimate-keeps-reservation",
            vec![ScriptStep::FailKnown {
                reason: "failed with an estimate".into(),
                usage: Some(NormalizedUsage {
                    input_tokens: Some(5),
                    output_tokens: Some(1),
                    cost: None,
                    confidence: UsageConfidence::Estimated,
                }),
            }],
            StatusLookupSpec::Unsupported,
            "failed_known",
            None,
            None,
        ),
        (
            "metered-proven-completed",
            vec![ScriptStep::LoseResponse],
            StatusLookupSpec::Completed {
                usage: Some(json!({"input_tokens":-5,"output_tokens":7})),
            },
            "completed",
            None,
            Some(7),
        ),
        (
            "metered-proven-failed",
            vec![ScriptStep::LoseResponse],
            StatusLookupSpec::FailedKnown {
                reason: "proven failed".into(),
                usage: None,
            },
            "failed_known",
            None,
            None,
        ),
        (
            "metered-proven-failed-with-zero-output",
            vec![ScriptStep::LoseResponse],
            StatusLookupSpec::FailedKnown {
                reason: "proven failed with a usage receipt".into(),
                usage: Some(NormalizedUsage {
                    input_tokens: Some(6),
                    output_tokens: Some(0),
                    cost: None,
                    confidence: UsageConfidence::Exact,
                }),
            },
            "failed_known",
            Some(6),
            Some(0),
        ),
    ] {
        let fixture = journal_fixture(tag);
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let operation = seed_operation(&journal, tag).await;
        let reference = reservation(tag, Some(3), Some(20));
        let budget = local(10, 100);
        let adapter = FakeAdapter::new(
            steps,
            lookup,
            AdapterCapabilities {
                streaming: true,
                cancellation: CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: true,
                tool_support: false,
                policy_injection: PolicyInjectionMode::None,
            },
        );
        let failure = |report: &ExecutionReport, reason: &str| ResultEvent {
            event_id: format!("failure-{tag}"),
            payload: json!({"reason": reason, "measured_usage": report.measured_usage}),
        };
        let report = execute_attempt_reporting(
            &journal,
            &adapter,
            &operation,
            &run_request(),
            &reference,
            &budget,
            TerminalEventBuilders {
                completed: None,
                failed: Some(&failure),
            },
        )
        .await
        .unwrap();
        assert_eq!(report.final_state.as_str(), state, "{tag}");
        if state == "failed_known" {
            let attempts = journal.attempts_for_operation(&operation).await.unwrap();
            let evidence: Value =
                serde_json::from_str(attempts[0].evidence.as_deref().unwrap()).unwrap();
            assert_eq!(attempts[0].status, "failed_known", "{tag}");
            assert_eq!(
                evidence.get("usage").cloned(),
                report.usage.as_ref().map(|usage| json!(usage)),
                "{tag}"
            );
            if input.is_some()
                || output.is_some()
                || tag == "metered-failed-estimate-keeps-reservation"
            {
                assert!(evidence.get("usage").is_some(), "{tag}");
            }
            let pending = journal.pending_events().await.unwrap();
            assert_eq!(pending.len(), 1, "{tag}");
            let payload = serde_json::from_str::<Value>(&pending[0].payload).unwrap();
            assert_eq!(payload["reason"], evidence["reason"], "{tag}");
            assert_eq!(
                payload["measured_usage"],
                json!(report.measured_usage),
                "{tag}"
            );
        }
        assert_eq!(
            report.measured_usage,
            BudgetDimensions {
                calls: Some(1),
                input_tokens: input,
                output_tokens: output,
                wall_clock_seconds: report.wall_clock_seconds,
            },
            "{tag}"
        );
        assert!(report.wall_clock_seconds.unwrap() >= 1);
        assert_eq!(
            budget.consumed().await,
            report
                .measured_usage
                .unknown_charged_at(&reference.dimensions),
            "{tag}"
        );
    }

    let host = reasonbraid_node::HostMeasuredUsage {
        calls: Some(3),
        input_tokens: Some(7),
        output_tokens: None,
        call_wall_clock_seconds: Some(999),
        request_bytes: Some(100),
        response_bytes: None,
    };
    assert_eq!(
        host.turn_dimensions(2),
        BudgetDimensions {
            calls: Some(3),
            input_tokens: Some(7),
            output_tokens: None,
            wall_clock_seconds: Some(2),
        },
        "inner duration is not whole-turn elapsed"
    );
    assert_eq!(
        reasonbraid_node::HostMeasuredUsage {
            calls: None,
            ..host
        }
        .turn_dimensions(2)
        .calls,
        None
    );
    assert_eq!(
        reasonbraid_node::HostMeasuredUsage {
            calls: Some(u64::MAX),
            ..host
        }
        .turn_dimensions(2)
        .calls,
        Some(u64::MAX)
    );
}

/// The central dispatch window is evaluated in server time; local journal
/// timestamps must not be rebased when either host is ahead of the other.
#[tokio::test]
async fn reservation_clock_domain_follows_measured_server_time_without_rebasing_journal() {
    for (tag, offset_seconds, expires_after_local_seconds, allowed) in [
        ("server-ahead-expired", Some(120), 60, false),
        ("server-behind-live", Some(-120), -60, true),
        ("server-ahead-live", Some(120), 180, true),
        ("server-behind-expired", Some(-120), -180, false),
        ("no-offset-live", None, 60, true),
        ("no-offset-expired", None, -60, false),
    ] {
        let fixture = journal_fixture(tag);
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let operation = seed_operation(&journal, tag).await;
        let anchor = UtcTimestamp::now();
        if let Some(offset) = offset_seconds {
            journal
                .record_server_time(
                    anchor.checked_add_millis(offset * 1_000).unwrap(),
                    anchor,
                    anchor,
                )
                .await
                .unwrap();
        }
        let mut reference = reservation(tag, Some(1), Some(20));
        reference.issued_at = anchor.checked_add_millis(-600_000).unwrap();
        reference.expires_at = anchor
            .checked_add_millis(expires_after_local_seconds * 1_000)
            .unwrap();
        let (adapter, invocations) = CountingAdapter::new();
        let budget = local(10, 1000);
        let report = execute_attempt(
            &journal,
            &adapter,
            &operation,
            &run_request(),
            &reference,
            &budget,
        )
        .await
        .unwrap();
        assert_eq!(
            invocations.load(Ordering::SeqCst),
            u32::from(allowed),
            "{tag}"
        );
        assert_eq!(
            report.final_state.as_str(),
            if allowed {
                "completed"
            } else {
                "failed_before_dispatch"
            },
            "{tag}"
        );
        assert_eq!(
            budget.consumed().await.calls.unwrap_or(0),
            u64::from(allowed),
            "{tag}"
        );
        let stored = journal.attempt_summary(&report.attempt_id).await.unwrap();
        let timestamp = UtcTimestamp::parse_rfc3339(&stored.updated_at).unwrap();
        assert!(
            timestamp.signed_millis_since(anchor).unsigned_abs() < 5_000,
            "local journal time stays local: {tag}"
        );
    }
    // Corrupt offsets cannot turn correction into overflow/panic or permission.
    for offset in [i64::MIN, i64::MAX] {
        let fixture = journal_fixture("unrepresentable-reservation-clock");
        let path = fixture.join("node.db");
        let journal = Journal::open(&path).await.unwrap();
        let operation = seed_operation(&journal, "invalid-offset").await;
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(&path),
        )
        .await
        .unwrap();
        sqlx::query("INSERT INTO channel_state(key,value) VALUES('clock_offset_ms',?)")
            .bind(offset.to_string())
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        let (adapter, invocations) = CountingAdapter::new();
        let budget = local(10, 1000);
        let failure = execute_attempt(
            &journal,
            &adapter,
            &operation,
            &run_request(),
            &reservation("invalid-offset", Some(1), Some(20)),
            &budget,
        )
        .await
        .unwrap_err();
        assert!(matches!(
            failure,
            reasonbraid_node::SupervisorError::Journal(
                reasonbraid_node::JournalError::CorruptState {
                    key: "clock_offset_ms",
                    ..
                }
            )
        ));
        assert_eq!(invocations.load(Ordering::SeqCst), 0);
        assert_eq!(budget.consumed().await.calls.unwrap_or(0), 0);
    }
}

/// An adapter that COUNTS invocations and completes instantly (the "was the adapter
/// ever reached" oracle for the refusal tests).
struct CountingAdapter {
    invocations: Arc<AtomicU32>,
}

impl CountingAdapter {
    fn new() -> (Self, Arc<AtomicU32>) {
        let invocations = Arc::new(AtomicU32::new(0));
        (
            Self {
                invocations: invocations.clone(),
            },
            invocations,
        )
    }
}

impl Adapter for CountingAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            streaming: false,
            cancellation: CancellationStrength::None,
            provider_idempotency: false,
            status_lookup: false,
            tool_support: false,
            policy_injection: PolicyInjectionMode::None,
        }
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        self.invocations.fetch_add(1, Ordering::SeqCst);
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(InstantHandle)),
        )
    }

    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        CancellationOutcome::Confirmed
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        StatusLookupOutcome::Unsupported
    }

    fn normalize_usage(&self, _raw_receipt: &Value) -> NormalizedUsage {
        NormalizedUsage {
            input_tokens: None,
            output_tokens: None,
            cost: None,
            confidence: UsageConfidence::Unknown,
        }
    }
}

struct InstantHandle;

impl AttemptStream for InstantHandle {
    fn next(
        &mut self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<AttemptEvent>> + Send + '_>>
    {
        Box::pin(async { Some(AttemptEvent::Completed { usage: None }) })
    }
}

/// THE node-boundary denial: a reservation that covers no dispatch is refused BEFORE
/// the boundary record — the adapter is never invoked, and the journal says
/// `failed_before_dispatch` (audited).
#[tokio::test]
async fn a_reservation_covering_no_dispatch_is_refused_before_the_boundary() {
    let fixture = journal_fixture("budget-no-res");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "nores").await;
    let (adapter, invocations) = CountingAdapter::new();

    let report = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("nores", None, Some(100)),
        &local(10, 10_000),
    )
    .await
    .expect("a refusal is an audited report, not an error");

    assert_eq!(report.final_state.as_str(), "failed_before_dispatch");
    assert_eq!(
        invocations.load(Ordering::SeqCst),
        0,
        "the adapter was NEVER invoked"
    );
    let history = journal.attempt_history(&report.attempt_id).await.unwrap();
    assert_eq!(history.len(), 1, "no dispatch boundary was recorded");
    assert_eq!(history[0].to_status, "failed_before_dispatch");
}

/// `SIGNOFF-REPAIR.11.24.1.1.2.2` — THE window denial: a work item delivered
/// after its dispatch window lapsed is refused before the boundary.
///
/// The historical missing-window defect let delivery authorize a new dispatch
/// after unused allowance could be re-lent. Offered/unknown allowance is now
/// retained conservatively, but it still cannot authorize a new dispatch outside
/// its window. Delivery never mints a replacement reservation. Drive both sides
/// so a refusal of all work cannot masquerade as an expiry check.
#[tokio::test]
async fn a_reservation_whose_dispatch_window_has_lapsed_is_refused_before_the_boundary() {
    let fixture = journal_fixture("budget-lapsed");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let (adapter, invocations) = CountingAdapter::new();

    let lapsed = seed_operation(&journal, "lapsed").await;
    let report = execute_attempt(
        &journal,
        &adapter,
        &lapsed,
        &run_request(),
        // Its dispatch window closed a minute before this delivery.
        &held_for("lapsed", Some(1), Some(100), -60_000),
        &local(10, 10_000),
    )
    .await
    .expect("a refusal is an audited report, not an error");

    assert_eq!(report.final_state.as_str(), "failed_before_dispatch");
    assert_eq!(
        invocations.load(Ordering::SeqCst),
        0,
        "the adapter was NEVER invoked outside its dispatch window"
    );
    let summary = journal.attempt_summary(&report.attempt_id).await.unwrap();
    let evidence = summary.evidence.clone().unwrap_or_default();
    assert!(
        evidence.contains("lapsed"),
        "the journal must say the dispatch window lapsed, not merely that something refused: {evidence}"
    );
    let history = journal.attempt_history(&report.attempt_id).await.unwrap();
    assert_eq!(history.len(), 1, "no dispatch boundary was recorded");
    assert_eq!(history[0].to_status, "failed_before_dispatch");

    // ⭐ THE POSITIVE ARM: the same shape one minute INSIDE the window runs.
    let live = seed_operation(&journal, "within").await;
    let report = execute_attempt(
        &journal,
        &adapter,
        &live,
        &run_request(),
        &held_for("within", Some(1), Some(100), 60_000),
        &local(10, 10_000),
    )
    .await
    .expect("a held reservation dispatches");
    assert_eq!(report.final_state.as_str(), "completed");
    assert_eq!(
        invocations.load(Ordering::SeqCst),
        1,
        "the adapter WAS invoked inside the window"
    );
}

/// THE second node-boundary denial: local headroom exhausted — refused, not dispatched.
#[tokio::test]
async fn exhausted_local_headroom_refuses_the_dispatch() {
    let fixture = journal_fixture("budget-local");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "local").await;
    let (adapter, invocations) = CountingAdapter::new();

    // The reservation asks for 1000 tokens; the node's local ceiling is 10.
    let report = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("local", Some(1), Some(1000)),
        &local(10, 10),
    )
    .await
    .expect("a refusal is an audited report, not an error");

    assert_eq!(report.final_state.as_str(), "failed_before_dispatch");
    assert_eq!(invocations.load(Ordering::SeqCst), 0);
    let summary = journal.attempt_summary(&report.attempt_id).await.unwrap();
    assert!(
        summary
            .evidence
            .as_deref()
            .unwrap_or_default()
            .contains("local budget"),
        "the reason is journaled: {:?}",
        summary.evidence
    );
}

/// Settlement with ACTUAL usage: the completed attempt leaves the local ledger with
/// the real usage (calls + tokens), not the reservation's hold.
#[tokio::test]
async fn a_completed_attempt_settles_actual_usage_locally() {
    let fixture = journal_fixture("budget-settle");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "settle").await;
    let fake = FakeAdapter::from_spec(
        reasonbraid_adapter::fixtures::corpus()
            .into_iter()
            .find(|f| f.name == "usage_receipt")
            .unwrap(),
    );
    let local = local(10, 10_000);

    let report = execute_attempt(
        &journal,
        &fake,
        &op,
        &run_request(),
        &reservation("settle", Some(1), Some(5000)),
        &local,
    )
    .await
    .expect("completes");

    assert_eq!(report.final_state.as_str(), "completed");
    assert_eq!(report.reservation_id, "res_settle");
    let consumed = local.consumed().await;
    assert_eq!(consumed.calls, Some(1), "one call settled");
    assert_eq!(
        consumed.input_tokens,
        Some(100),
        "ACTUAL usage, not the 5000 hold"
    );
    assert_eq!(consumed.output_tokens, Some(10));
}

/// §14.6: an indeterminate attempt KEEPS its hold — release only amounts not
/// potentially consumed, and an ambiguous attempt may have consumed.
#[tokio::test]
async fn an_indeterminate_attempt_keeps_its_hold() {
    let fixture = journal_fixture("budget-hold");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "hold").await;
    let fake = FakeAdapter::from_spec(
        reasonbraid_adapter::fixtures::corpus()
            .into_iter()
            .find(|f| f.name == "lose_response_no_lookup")
            .unwrap(),
    );
    let local = local(10, 10_000);

    let err = execute_attempt(
        &journal,
        &fake,
        &op,
        &run_request(),
        &reservation("hold", Some(1), Some(1000)),
        &local,
    )
    .await
    .expect_err("indeterminate");

    assert!(err.to_string().contains("outcome_unknown"), "got: {err}");
    let consumed = local.consumed().await;
    assert_eq!(
        consumed.calls,
        Some(1),
        "the hold stays in place until adjudication releases it"
    );
    assert_eq!(consumed.input_tokens, Some(1000));
}

/// `SIGNOFF-REPAIR.11.62` — a COMPLETED attempt whose receipt leaves a token
/// count unknown charges that dimension at the hold, the rule the product
/// already applies to *"completed, by an amount nobody measured"* (an
/// operator's verdict). It used to charge nothing, so the local headroom came
/// back as though the call were free; and a negative count was cast `as u64`
/// and wrapped to about 1.8 × 10¹⁹. A count that IS known is charged as
/// reported. A failed result with no counts uses the same conservative rule.
#[tokio::test]
async fn a_completed_attempt_with_an_unknown_count_charges_the_hold() {
    for (tag, usage, charged) in [
        ("unknown-none", None, (Some(5000), Some(5000))),
        (
            "unknown-negative",
            Some(json!({ "input_tokens": -5, "output_tokens": 7 })),
            (Some(5000), Some(7)),
        ),
    ] {
        let fixture = journal_fixture(tag);
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let op = seed_operation(&journal, tag).await;
        let local = local(10, 100_000);
        let report = execute_attempt(
            &journal,
            &scripted(vec![ScriptStep::Complete { usage }]),
            &op,
            &run_request(),
            &reservation(tag, Some(1), Some(5000)),
            &local,
        )
        .await
        .expect("completes");
        assert_eq!(report.final_state.as_str(), "completed", "{tag}");
        let consumed = local.consumed().await;
        assert_eq!(
            (consumed.input_tokens, consumed.output_tokens),
            charged,
            "{tag}: an unknown count is charged at the hold, a known one as reported"
        );
    }
}

/// A failure proves the result failed, not that the dispatched work used zero
/// tokens. Even output produced before that failure carries no measured count.
#[tokio::test]
async fn a_known_failure_charges_unmeasured_tokens_at_the_hold() {
    failed_charge(
        "known-failure",
        vec![
            ScriptStep::EmitChunk {
                chunk: "work before failure".into(),
            },
            ScriptStep::FailKnown {
                reason: "the provider failed after producing output".into(),
                usage: None,
            },
        ],
        StatusLookupSpec::Unsupported,
    )
    .await;
}

#[tokio::test]
async fn a_proven_failed_lookup_charges_unmeasured_tokens_at_the_hold() {
    failed_charge(
        "failed-lookup",
        vec![ScriptStep::LoseResponse],
        StatusLookupSpec::FailedKnown {
            reason: "the lookup proves failure but reports no usage".into(),
            usage: None,
        },
    )
    .await;
}

#[tokio::test]
async fn a_local_output_failure_charges_unmeasured_tokens_at_the_hold() {
    failed_charge(
        "failed-output-bound",
        vec![ScriptStep::EmitChunk {
            chunk: "x".repeat(reasonbraid_node::MAX_OUTPUT_BYTES + 1),
        }],
        StatusLookupSpec::Unsupported,
    )
    .await;
}

async fn failed_charge(tag: &str, script: Vec<ScriptStep>, lookup: StatusLookupSpec) {
    let fixture = journal_fixture(tag);
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, tag).await;
    let local = local(10, 5000);
    let fake = scripted_with_lookup(script, lookup);
    let invocations = fake.invocation_counter();
    let report = execute_attempt(
        &journal,
        &fake,
        &op,
        &run_request(),
        &reservation(tag, Some(1), Some(5000)),
        &local,
    )
    .await
    .expect("a known failure is a report, not an error");
    assert_eq!(report.final_state.as_str(), "failed_known");
    assert!(report.usage.is_none(), "a hold is not a measured receipt");
    assert!(report.result_event.is_none(), "no completion is invented");
    assert_eq!(invocations.load(Ordering::SeqCst), 1, "no second dispatch");
    let history = journal.attempt_history(&report.attempt_id).await.unwrap();
    assert_eq!(history.last().unwrap().to_status, "failed_known");
    let consumed = local.consumed().await;
    assert_eq!(consumed.calls, Some(1));
    assert_eq!(consumed.wall_clock_seconds, report.wall_clock_seconds);
    assert!(report.wall_clock_seconds.unwrap() >= 1);
    assert_eq!(
        (consumed.input_tokens, consumed.output_tokens),
        (Some(5000), Some(5000)),
        "failure alone cannot release unmeasured token consumption"
    );
    assert!(
        local
            .try_reserve(&BudgetDimensions::attempt_usage(Some(1), Some(1), Some(1)))
            .await
            .is_err(),
        "unmeasured failed work cannot fund another token-consuming dispatch"
    );
}

/// A proven pre-dispatch refusal cannot have consumed the reserved tokens.
#[tokio::test]
async fn a_pre_dispatch_refusal_releases_its_local_hold() {
    let fixture = journal_fixture("failed-before-dispatch-release");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "failed-before-dispatch-release").await;
    let local = local(10, 5000);
    let held = reservation("failed-before-dispatch-release", Some(1), Some(5000));
    let fake = scripted(vec![ScriptStep::FailBeforeDispatch {
        reason: "local request validation refused before provider contact".into(),
    }]);
    let report = execute_attempt(&journal, &fake, &op, &run_request(), &held, &local)
        .await
        .expect("a pre-dispatch refusal is a report");
    assert_eq!(report.final_state.as_str(), "failed_before_dispatch");
    assert!(report.usage.is_none());
    assert!(report.wall_clock_seconds.is_none());
    assert_eq!(
        local.consumed().await,
        BudgetDimensions {
            calls: Some(0),
            input_tokens: Some(0),
            output_tokens: Some(0),
            wall_clock_seconds: Some(0),
        }
    );
    local
        .try_reserve(&held.dimensions)
        .await
        .expect("the unused reservation is available again");
}

fn scripted(script: Vec<ScriptStep>) -> FakeAdapter {
    scripted_with_lookup(script, StatusLookupSpec::Unsupported)
}

fn scripted_with_lookup(script: Vec<ScriptStep>, lookup: StatusLookupSpec) -> FakeAdapter {
    let status_lookup = !matches!(lookup, StatusLookupSpec::Unsupported);
    FakeAdapter::new(
        script,
        lookup,
        AdapterCapabilities {
            streaming: true,
            cancellation: CancellationStrength::BestEffort,
            provider_idempotency: false,
            status_lookup,
            tool_support: false,
            policy_injection: PolicyInjectionMode::None,
        },
    )
}
