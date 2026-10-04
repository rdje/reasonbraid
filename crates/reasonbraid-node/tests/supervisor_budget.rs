//! WP5 budget tests, node side (`PHASE-0.5.2`): the supervisor's dispatch gate — no
//! provider dispatch without an applicable reservation, local headroom enforced,
//! settlement with actual usage, and an indeterminate attempt KEEPING its hold
//! (§14.6: release only amounts not potentially consumed). These are the "denial tests
//! cross both server and node boundaries" node leg; the server leg is
//! `crates/reasonbraid-server/tests/budget.rs`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use chrono::Utc;
use reasonbraid_adapter::{
    Adapter, AdapterCapabilities, AttemptEvent, AttemptHandle, AttemptStream, CancellationOutcome,
    CancellationStrength, DispatchAck, FakeAdapter, InvokeOutcome, NormalizedUsage,
    PolicyInjectionMode, RunRequest, ScriptStep, StatusLookupOutcome, StatusLookupSpec,
    UsageConfidence,
};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::{BudgetDimensions, ReservationReference};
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
    held_for(tag, calls, tokens, chrono::Duration::minutes(10))
}

/// The same reservation with an explicit hold window, so a control can place the
/// dispatch on either side of the instant the ISSUING LEDGER stops counting it
/// (`SIGNOFF-REPAIR.11.24.1.1.2.2`). A negative duration is an already-lapsed hold.
fn held_for(
    tag: &str,
    calls: Option<u64>,
    tokens: Option<u64>,
    window: chrono::Duration,
) -> ReservationReference {
    let issued_at = Utc::now();
    ReservationReference {
        reservation_id: format!("res_{tag}"),
        dimensions: BudgetDimensions {
            calls,
            input_tokens: tokens,
            output_tokens: tokens,
            wall_clock_seconds: Some(3600),
        },
        issued_at,
        expires_at: issued_at + window,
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
            Utc::now(),
        )
        .await
        .expect("record command");
    journal
        .ensure_operation(&command_id, Utc::now())
        .await
        .expect("ensure operation")
        .operation_id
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
/// after its reservation's hold lapsed is refused before the boundary.
///
/// 🔴 **The defect this drives.** The server creates a work item's reservation
/// with a ten-minute hold and the ledger stops counting it the instant
/// `expires_at` passes — deliberately, and the server suite's
/// `expired_reservations_stop_holding` is that decision's control. Nothing bound
/// DELIVERY to the same window: a node polling at minute eleven received a work
/// item whose allowance the ceiling had already re-lent to other work, and §14.3's
/// *reservations prevent two concurrent threads from each assuming the same
/// remaining budget* was defeated by the one thread that assumed it twice.
///
/// ⛔ The refusal is §14.4's answer — *surface partial result and missing work
/// instead of consuming an unauthorized overrun* — and not a delivery-time
/// re-reservation, which would make the node's poll a budget authority minting a
/// hold outside the transaction that admitted the dispatch.
///
/// ⭐ Both sides of the boundary are driven, because a check that refuses
/// everything is not a window: the same reservation one minute INSIDE its hold
/// dispatches and completes.
#[tokio::test]
async fn a_reservation_whose_hold_has_lapsed_is_refused_before_the_boundary() {
    let fixture = journal_fixture("budget-lapsed");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let (adapter, invocations) = CountingAdapter::new();

    let lapsed = seed_operation(&journal, "lapsed").await;
    let report = execute_attempt(
        &journal,
        &adapter,
        &lapsed,
        &run_request(),
        // Issued eleven minutes ago for ten: the ledger stopped holding it a
        // minute before this delivery.
        &held_for("lapsed", Some(1), Some(100), chrono::Duration::minutes(-1)),
        &local(10, 10_000),
    )
    .await
    .expect("a refusal is an audited report, not an error");

    assert_eq!(report.final_state.as_str(), "failed_before_dispatch");
    assert_eq!(
        invocations.load(Ordering::SeqCst),
        0,
        "the adapter was NEVER invoked under a lapsed hold"
    );
    let summary = journal.attempt_summary(&report.attempt_id).await.unwrap();
    let evidence = summary.evidence.clone().unwrap_or_default();
    assert!(
        evidence.contains("lapsed"),
        "the journal must say the hold lapsed, not merely that something refused: {evidence}"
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
        &held_for("within", Some(1), Some(100), chrono::Duration::minutes(1)),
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
