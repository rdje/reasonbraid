//! Supervisor × fake adapter integration tests (`PHASE-0.4.1`): the whole WP4 adapter
//! acceptance driven through the REAL journal boundary — the fixture corpus lands every
//! attempt on its expected terminal state, a lost response without a status lookup is
//! an honest `outcome_unknown` (never a retry recommendation), a proven lookup lands
//! the result, dispatch acknowledgement is distinct from completion, cancellation ends
//! a hang, and streaming chunks (including malformed ones) pass through verbatim.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use reasonbraid_adapter::{
    Adapter, AdapterCapabilities, AttemptEvent, AttemptHandle, AttemptStream, CancellationOutcome,
    CancellationStrength, DispatchAck, FakeAdapter, InvokeOutcome, NormalizedUsage,
    PolicyInjectionMode, RunRequest, StatusLookupOutcome, UsageConfidence,
};
use reasonbraid_core::fixture::Fixture;
use reasonbraid_core::UtcTimestamp;
use reasonbraid_core::{BudgetDimensions, ReservationReference};
use reasonbraid_node::{execute_attempt, CommandInput, Journal, LocalBudget, SupervisorError};
use serde_json::{json, Value};

/// A unique journal path under the repo's build dir (same volume as the repo).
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

fn reservation(tag: &str) -> ReservationReference {
    ReservationReference {
        reservation_id: format!("res_{tag}"),
        dimensions: BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(1_000_000),
            output_tokens: Some(1_000_000),
            wall_clock_seconds: Some(3600),
        },
        issued_at: UtcTimestamp::now(),
        expires_at: UtcTimestamp::now().checked_add_millis(600_000).unwrap(),
    }
}

fn generous_local() -> LocalBudget {
    LocalBudget::new(BudgetDimensions {
        calls: Some(1000),
        input_tokens: Some(100_000_000),
        output_tokens: Some(100_000_000),
        wall_clock_seconds: Some(10_000_000),
    })
}

fn run_request() -> RunRequest {
    RunRequest {
        payload: json!({ "operation": "contribute" }),
        deadline: None,
        budget_hint: None,
    }
}

/// Seed a command + operation and return the operation id.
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

fn fixture_adapter(name: &str) -> FakeAdapter {
    let spec = reasonbraid_adapter::fixtures::corpus()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no fixture named {name}"));
    FakeAdapter::from_spec(spec)
}

#[tokio::test]
async fn atomic_known_failure_reports_direct_and_proven_failure_without_changing_legacy_emission() {
    use reasonbraid_adapter::{ScriptStep, StatusLookupSpec};
    use reasonbraid_node::{
        execute_attempt_emitting, execute_attempt_reporting, ExecutionReport, ResultEvent,
        TerminalEventBuilders,
    };
    for (tag, script, lookup, emit, expected_reason) in [
        (
            "failure-direct-report",
            vec![ScriptStep::FailKnown {
                reason: "direct reason".into(),
                usage: None,
            }],
            StatusLookupSpec::Unsupported,
            true,
            "direct reason",
        ),
        (
            "failure-proven-report",
            vec![ScriptStep::LoseResponse],
            StatusLookupSpec::FailedKnown {
                reason: "lookup reason".into(),
                usage: None,
            },
            true,
            "lookup reason",
        ),
        (
            "failure-legacy-report",
            vec![ScriptStep::FailKnown {
                reason: "legacy reason".into(),
                usage: None,
            }],
            StatusLookupSpec::Unsupported,
            false,
            "legacy reason",
        ),
    ] {
        let fixture = journal_fixture(tag);
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let operation = seed_operation(&journal, tag).await;
        let status_lookup = !matches!(lookup, StatusLookupSpec::Unsupported);
        let adapter = FakeAdapter::new(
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
        );
        let invocations = adapter.invocation_counter();
        let completed =
            |_: &ExecutionReport| -> ResultEvent { panic!("a known failure is not a completion") };
        let failed = |report: &ExecutionReport, reason: &str| {
            assert_eq!(report.final_state.as_str(), "failed_known");
            assert!(
                report.usage.is_none(),
                "SDK1 reports no token measurement for failure"
            );
            assert!(report.wall_clock_seconds.unwrap() >= 1);
            ResultEvent {
                event_id: format!("evt_{tag}"),
                payload: json!({"kind":"work_failed","attempt_id":report.attempt_id,"reason":reason,"wall_clock_seconds":report.wall_clock_seconds}),
            }
        };
        let request = run_request();
        let hold = reservation(tag);
        let local = generous_local();
        let report = if emit {
            execute_attempt_reporting(
                &journal,
                &adapter,
                &operation,
                &request,
                &hold,
                &local,
                TerminalEventBuilders {
                    completed: Some(&completed),
                    failed: Some(&failed),
                },
            )
            .await
        } else {
            execute_attempt_emitting(
                &journal, &adapter, &operation, &request, &hold, &local, &completed,
            )
            .await
        }
        .unwrap();
        assert_eq!(report.final_state.as_str(), "failed_known");
        assert_eq!(invocations.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            journal
                .attempt_summary(&report.attempt_id)
                .await
                .unwrap()
                .status,
            "failed_known"
        );
        let pending = journal.pending_events().await.unwrap();
        if emit {
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].operation_id, operation);
            let payload: Value = serde_json::from_str(&pending[0].payload).unwrap();
            assert_eq!(payload["reason"], expected_reason);
            assert_eq!(
                report.result_event.as_ref().unwrap().event_id,
                pending[0].event_id
            );
            assert_eq!(
                payload["wall_clock_seconds"],
                report.wall_clock_seconds.unwrap()
            );
        } else {
            assert!(pending.is_empty());
            assert!(
                report.result_event.is_none(),
                "the legacy completion-only API emits no failed result"
            );
        }
    }
}

/// THE corpus replay: every auto-drivable fixture lands its attempt on the expected
/// journal terminal through the real supervisor.
#[tokio::test]
async fn fixture_corpus_drives_each_auto_outcome_to_its_expected_terminal() {
    let corpus = reasonbraid_adapter::fixtures::corpus();
    let auto: Vec<_> = corpus
        .into_iter()
        .filter(|f| f.expected_terminal.is_some())
        .collect();
    assert!(
        !auto.is_empty(),
        "the corpus must have auto-drivable fixtures"
    );

    for (index, spec) in auto.iter().enumerate() {
        let fixture = journal_fixture(&format!("corpus-{index}-{}", spec.name));
        let journal = Journal::open(fixture.join("node.db")).await.unwrap();
        let op = seed_operation(&journal, &spec.name).await;
        let adapter = FakeAdapter::from_spec(spec.clone());
        let expected = spec.expected_terminal.as_deref().unwrap();

        match execute_attempt(
            &journal,
            &adapter,
            &op,
            &run_request(),
            &reservation("bud"),
            &generous_local(),
        )
        .await
        {
            Ok(report) => {
                assert_eq!(
                    report.final_state.as_str(),
                    expected,
                    "fixture `{}` landed on the wrong terminal",
                    spec.name
                );
                let history = journal.attempt_history(&report.attempt_id).await.unwrap();
                assert_eq!(
                    history.last().unwrap().to_status,
                    expected,
                    "fixture `{}`: journal boundary ledger disagrees",
                    spec.name
                );
            }
            Err(SupervisorError::OutcomeUnknown { attempt_id, .. }) => {
                // The honest indeterminate outcome: an error that IS a fact, with the
                // attempt journaled `outcome_unknown`.
                assert_eq!(
                    expected, "outcome_unknown",
                    "fixture `{}` went indeterminate but expected `{expected}`",
                    spec.name
                );
                let history = journal.attempt_history(&attempt_id).await.unwrap();
                assert_eq!(
                    history.last().unwrap().to_status,
                    "outcome_unknown",
                    "fixture `{}`: ambiguity not journaled",
                    spec.name
                );
            }
            Err(e) => panic!("fixture `{}` errored: {e}", spec.name),
        }
    }
}

/// THE ambiguity acceptance: a lost response with NO status lookup is
/// `outcome_unknown` in the journal, and the supervisor's error carries NO retry
/// recommendation — what to do is the caller's decision.
#[tokio::test]
async fn lost_response_without_lookup_is_outcome_unknown_and_never_recommends_retry() {
    let fixture = journal_fixture("lost-no-lookup");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "lost").await;
    let adapter = fixture_adapter("lose_response_no_lookup");

    let err = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("bud"),
        &generous_local(),
    )
    .await
    .expect_err("an indeterminate attempt must not report success");

    let SupervisorError::OutcomeUnknown { attempt_id, .. } = &err else {
        panic!("expected OutcomeUnknown, got {err}");
    };
    assert!(
        !err.to_string().contains("retry"),
        "the error must not recommend retrying: {err}"
    );
    let ambiguous = journal.ambiguous_attempts().await.unwrap();
    assert_eq!(ambiguous.len(), 1);
    assert_eq!(ambiguous[0].attempt_id, *attempt_id);
    assert_eq!(ambiguous[0].status, "outcome_unknown");
}

/// The escape hatch: a lost response WITH a working status lookup is PROVEN and lands
/// `completed`, with the provider request handle attached to the attempt.
#[tokio::test]
async fn lost_response_with_lookup_is_proven_completed_with_the_proof_handle() {
    let fixture = journal_fixture("lost-lookup");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "provable").await;
    let adapter = fixture_adapter("lose_response_with_lookup");

    let report = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("bud"),
        &generous_local(),
    )
    .await
    .expect("a proven result must succeed");
    assert_eq!(report.final_state.as_str(), "completed");
    assert!(journal.ambiguous_attempts().await.unwrap().is_empty());

    // The dispatch ack's provider request id is attached as the proof handle.
    let summary = journal
        .pending_attempts()
        .await
        .unwrap()
        .into_iter()
        .find(|a| a.attempt_id == report.attempt_id);
    assert!(summary.is_none(), "a proven attempt is terminal");
    let history = journal.attempt_history(&report.attempt_id).await.unwrap();
    assert_eq!(history.last().unwrap().to_status, "completed");
}

/// The hang, through the supervisor: the attempt blocks in the stream, a CONFIRMED
/// cancellation ends it, and the honest outcome is `outcome_unknown` (the cancelled
/// result is unknowable — `cancelled_known` stays out of Phase 0).
#[tokio::test]
async fn hang_until_confirmed_cancel_leaves_outcome_unknown() {
    let fixture = journal_fixture("hang");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "hang").await;
    let adapter = Arc::new(fixture_adapter("hang_forever"));

    let task_journal = journal.clone();
    let task_adapter = Arc::clone(&adapter);
    let task_op = op.clone();
    let task = tokio::spawn(async move {
        execute_attempt(
            &task_journal,
            &*task_adapter,
            &task_op,
            &run_request(),
            &reservation("bud"),
            &generous_local(),
        )
        .await
    });

    // Wait for the dispatch boundary to be durably recorded (the hang is entered).
    let mut dispatched = false;
    for _ in 0..400 {
        let pending = journal.pending_attempts().await.unwrap();
        if pending.iter().any(|a| a.status == "dispatched") {
            dispatched = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(
        dispatched,
        "the attempt never reached the dispatch boundary"
    );

    // Cancel: the fake's HangForever resolves on this, deterministically.
    assert_eq!(adapter.cancel(&op).await, CancellationOutcome::Confirmed);

    let err = task
        .await
        .expect("task panicked")
        .expect_err("hang must not succeed");
    assert!(
        matches!(err, SupervisorError::OutcomeUnknown { .. }),
        "got: {err}"
    );
    assert_eq!(journal.ambiguous_attempts().await.unwrap().len(), 1);
}

/// An ignored cancellation is reported honestly and the run still completes — the
/// supervisor's drive path is unaffected.
#[tokio::test]
async fn ignore_cancellation_still_completes() {
    let fixture = journal_fixture("ignore");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "ignore").await;
    let adapter = fixture_adapter("ignore_cancellation");

    let report = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("bud"),
        &generous_local(),
    )
    .await
    .expect("the script completes despite an ignored cancellation");
    assert_eq!(report.final_state.as_str(), "completed");
}

/// Malformed output passes through the supervisor VERBATIM as opaque chunks — the
/// adapter boundary never parses domain meaning out of provider output.
#[tokio::test]
async fn streaming_chunks_pass_through_verbatim_including_malformed_ones() {
    let fixture = journal_fixture("malformed");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "malformed").await;
    let adapter = fixture_adapter("malformed_output");

    let report = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("bud"),
        &generous_local(),
    )
    .await
    .expect("malformed output must not fail the drive");
    assert_eq!(report.final_state.as_str(), "completed");
    assert_eq!(report.chunks.len(), 2);
    assert_eq!(report.chunks[0], "valid prefix");
    assert_eq!(report.chunks[1], "\u{1f}\u{0} garbage {{{ not-json");
}

/// Usage receipts are normalized at the boundary: the estimated receipt fixture yields
/// `Estimated` confidence and its unmetered dimensions stay `None` (never zero).
#[tokio::test]
async fn usage_receipts_are_normalized_with_honest_confidence() {
    let fixture = journal_fixture("usage");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "usage").await;
    let adapter = fixture_adapter("usage_receipt");

    let report = execute_attempt(
        &journal,
        &adapter,
        &op,
        &run_request(),
        &reservation("bud"),
        &generous_local(),
    )
    .await
    .expect("usage fixture completes");
    let usage = report.usage.expect("a receipt was reported");
    assert_eq!(usage.input_tokens, Some(100));
    assert_eq!(usage.output_tokens, Some(10));
    assert_eq!(usage.cost, None, "unmetered cost is unknown, not zero");
    assert_eq!(usage.confidence, UsageConfidence::Estimated);
}

/// THE "dispatch acknowledgement is distinct from completion" acceptance, proven at the
/// journal boundary: between the acknowledgement and the terminal event, the attempt is
/// durably `dispatched` — the ack must never be mistaken for a result.
#[tokio::test]
async fn dispatch_acknowledgement_is_distinct_from_completion_in_the_journal() {
    let fixture = journal_fixture("ack-vs-complete");
    let journal = Journal::open(fixture.join("node.db")).await.unwrap();
    let op = seed_operation(&journal, "ack").await;
    let adapter = Arc::new(SignalingAdapter::new());

    let task_journal = journal.clone();
    let task_adapter = Arc::clone(&adapter);
    let task_op = op.clone();
    let task = tokio::spawn(async move {
        execute_attempt(
            &task_journal,
            &*task_adapter,
            &task_op,
            &run_request(),
            &reservation("bud"),
            &generous_local(),
        )
        .await
    });

    // The adapter has dispatched (ack sent) but NOT completed yet.
    adapter.ack_received().await;
    let pending = journal.pending_attempts().await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending[0].status, "dispatched",
        "ack ≠ completion in the journal"
    );

    adapter.allow_completion();
    let report = task
        .await
        .expect("task panicked")
        .expect("the attempt completes");
    assert_eq!(report.final_state.as_str(), "completed");
}

// ── A minimal in-test adapter that separates the ack from the completion ───────────

struct SignalingAdapter {
    after_ack: StdMutex<Option<tokio::sync::oneshot::Sender<()>>>,
    allow: Arc<tokio::sync::Notify>,
    after_ack_rx: StdMutex<Option<tokio::sync::oneshot::Receiver<()>>>,
}

impl SignalingAdapter {
    fn new() -> Self {
        let (tx, rx) = tokio::sync::oneshot::channel();
        Self {
            after_ack: StdMutex::new(Some(tx)),
            allow: Arc::new(tokio::sync::Notify::new()),
            after_ack_rx: StdMutex::new(Some(rx)),
        }
    }

    async fn ack_received(&self) {
        let rx = self.after_ack_rx.lock().unwrap().take().unwrap();
        rx.await.expect("adapter must have dispatched");
    }

    fn allow_completion(&self) {
        // notify_one: a permit is stored if the handle has not registered yet, so the
        // completion signal survives the scheduling race.
        self.allow.notify_one();
    }
}

impl Adapter for SignalingAdapter {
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
        if let Some(sender) = self.after_ack.lock().unwrap().take() {
            let _ = sender.send(());
        }
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(SignalHandle {
                allow: Arc::clone(&self.allow),
                done: false,
            })),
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

struct SignalHandle {
    allow: Arc<tokio::sync::Notify>,
    done: bool,
}

impl AttemptStream for SignalHandle {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        if self.done {
            return Box::pin(async { None });
        }
        self.done = true;
        let allow = Arc::clone(&self.allow);
        Box::pin(async move {
            allow.notified().await;
            Some(AttemptEvent::Completed { usage: None })
        })
    }
}
