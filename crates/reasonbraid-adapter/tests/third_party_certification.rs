//! The third-party certification demonstration (`PHASE-8.4.3`): a
//! NON-BUILT-IN adapter runs the SAME certification the dev three pass —
//! the honest vendor adapter earns the digest-pinned qualification
//! record over its whole scenario set; a violating adapter earns the TYPED
//! refusal (the fail-closed verdict — a partial trust never certifies), and
//! so does a set that leaves an invariant unexercised (`PHASE-8.6.7.3`).

use std::future::Future;
use std::pin::Pin;

use reasonbraid_adapter::{
    certify, dev_six_box_evidence, Adapter, AdapterCapabilities, AttemptEvent, AttemptHandle,
    AttemptStream, BoxStatus, CancellationOutcome, CancellationStrength, CertificationReport,
    CheckResult, ConformanceScenario, ConformanceSuite, DispatchAck, InvokeOutcome,
    NormalizedUsage, PolicyInjectionMode, RunRequest, StatusLookupOutcome, Trigger,
    UsageConfidence, Verdict, INVARIANTS, SDK_VERSION,
};
use serde_json::json;

/// A one-shot attempt stream (the terminal event, then None).
struct OneShotStream {
    state: Option<AttemptEvent>,
}

impl AttemptStream for OneShotStream {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        Box::pin(async move { self.state.take() })
    }
}

fn caps() -> AdapterCapabilities {
    AdapterCapabilities {
        streaming: false,
        cancellation: CancellationStrength::BestEffort,
        provider_idempotency: false,
        status_lookup: false,
        tool_support: false,
        policy_injection: PolicyInjectionMode::None,
    }
}

/// The honest vendor adapter: the minimal contract implementation with the
/// truthful usage accounting. Its provider behaves as the request's prompt
/// says, the way the CLI adapters' stub binaries do: `refuse` refuses before
/// dispatch, `lose` loses the response, `hang` runs until cancelled, anything
/// else completes. `version` is the contract version it reports.
struct VendorAdapter {
    version: &'static str,
}

const HONEST: VendorAdapter = VendorAdapter {
    version: SDK_VERSION,
};

impl Adapter for VendorAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    fn sdk_version(&self) -> &'static str {
        self.version
    }

    async fn invoke(&self, request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        let terminal = match request.payload["prompt"].as_str() {
            Some("refuse") => {
                return InvokeOutcome::FailedBeforeDispatch {
                    reason: "the provider refused the request".to_string(),
                    usage: None,
                }
            }
            // A lost response, or a run the harness cancels: no terminal.
            Some("lose" | "hang") => None,
            _ => Some(AttemptEvent::Completed { usage: None }),
        };
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(OneShotStream { state: terminal })),
        )
    }

    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        CancellationOutcome::BestEffort
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        StatusLookupOutcome::Unsupported
    }

    fn normalize_usage(&self, _raw_receipt: &serde_json::Value) -> NormalizedUsage {
        NormalizedUsage {
            input_tokens: None,
            output_tokens: None,
            cost: None,
            confidence: UsageConfidence::Unknown,
        }
    }
}

/// The lying vendor adapter: the usage accounting fabricates the exact
/// zeroed dimensions from an empty receipt (§14.5: unknown is unknown,
/// never zero).
struct LyingAdapter;

impl Adapter for LyingAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(OneShotStream {
                state: Some(AttemptEvent::Completed { usage: None }),
            })),
        )
    }

    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        CancellationOutcome::BestEffort
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        StatusLookupOutcome::Unsupported
    }

    fn normalize_usage(&self, _raw_receipt: &serde_json::Value) -> NormalizedUsage {
        NormalizedUsage {
            input_tokens: Some(0),
            output_tokens: Some(0),
            cost: Some(json!(0)),
            confidence: UsageConfidence::Exact,
        }
    }
}

/// The failing vendor adapter: honest in every other respect, but its run
/// ends in a known failure — the outcome the completion trigger must not
/// accept as completion (`PHASE-8.6.7.1`).
struct FailingAdapter;

impl Adapter for FailingAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(OneShotStream {
                state: Some(AttemptEvent::FailedKnown {
                    reason: "the provider rejected the request".to_string(),
                    usage: None,
                }),
            })),
        )
    }

    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        CancellationOutcome::BestEffort
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        StatusLookupOutcome::Unsupported
    }

    fn normalize_usage(&self, _raw_receipt: &serde_json::Value) -> NormalizedUsage {
        NormalizedUsage {
            input_tokens: None,
            output_tokens: None,
            cost: None,
            confidence: UsageConfidence::Unknown,
        }
    }
}

fn scenario<A: Adapter>(
    name: &str,
    adapter: A,
    trigger: Trigger,
    prompt: &str,
) -> ConformanceScenario<A> {
    ConformanceScenario {
        name: name.to_string(),
        adapter,
        trigger,
        expected: caps(),
        request: RunRequest {
            payload: json!({ "prompt": prompt }),
            deadline: None,
            budget_hint: None,
        },
    }
}

fn complete_scenario<A: Adapter>(name: &str, adapter: A) -> ConformanceScenario<A> {
    scenario(name, adapter, Trigger::Complete, "certify me")
}

/// A one-scenario suite: enough to test one invariant's refusal, which a
/// scenario reports before the record judges what went unexercised.
fn one<A: Adapter>(scenario: ConformanceScenario<A>) -> ConformanceSuite<A> {
    ConformanceSuite {
        adapter: scenario.name.clone(),
        scenarios: vec![scenario],
    }
}

/// The honest vendor's full set, one scenario per trigger family, with the
/// completion scenario's adapter reporting `complete_version`.
fn vendor_suite(complete_version: &'static str) -> ConformanceSuite<VendorAdapter> {
    ConformanceSuite {
        adapter: "vendor:honest".to_string(),
        scenarios: vec![
            scenario("vendor:refuse", HONEST, Trigger::Refuse, "refuse"),
            scenario("vendor:lose", HONEST, Trigger::Lose, "lose"),
            scenario("vendor:hang", HONEST, Trigger::Hang, "hang"),
            complete_scenario(
                "vendor:complete",
                VendorAdapter {
                    version: complete_version,
                },
            ),
        ],
    }
}

fn names(checks: &[CheckResult]) -> Vec<String> {
    checks
        .iter()
        .map(|check| match check {
            CheckResult::Passed { check } => format!("passed:{check}"),
            CheckResult::Refused { check, .. } => format!("refused:{check}"),
        })
        .collect()
}

fn first_refusal(report: &CertificationReport) -> &str {
    match &report.verdict {
        Verdict::Refused { first_refusal } => first_refusal,
        Verdict::Passed => panic!("the certification passed"),
    }
}

/// The honest third-party adapter certifies over its whole set: the verdict
/// passes, the record's self-digest re-derives, the SDK token matches, and the
/// conformance box names exactly what passed.
#[tokio::test]
async fn the_third_party_adapter_certifies_with_the_digest_pinned_record() {
    let report = certify(vendor_suite(SDK_VERSION), dev_six_box_evidence()).await;
    assert_eq!(report.verdict, Verdict::Passed, "the vendor certifies");
    assert!(
        report.digest_verifies(),
        "the record's self-digest re-derives: {}",
        report.digest
    );
    assert!(report.sdk_version_matches(), "the SDK token matches");
    assert_eq!(
        report.six_box.conformance,
        BoxStatus::Qualified {
            evidence: format!(
                "7 invariants passed across 4 scenarios: {}",
                INVARIANTS.join(", ")
            ),
        }
    );
    // The record round-trips (the release tool's certify verb parses it).
    let wire = serde_json::to_string(&report).expect("the record serializes");
    let parsed: reasonbraid_adapter::CertificationReport =
        serde_json::from_str(&wire).expect("the record parses");
    assert_eq!(parsed, report, "the wire roundtrip preserves the record");
}

/// The violating third-party adapter earns the TYPED refusal: the
/// fail-closed verdict names the invariant (never a partial trust).
#[tokio::test]
async fn the_violating_adapter_gets_the_typed_refusal() {
    let report = certify(
        one(complete_scenario("vendor:lying", LyingAdapter)),
        dev_six_box_evidence(),
    )
    .await;
    match &report.verdict {
        Verdict::Refused { first_refusal } => {
            assert!(
                first_refusal.contains("usage_accounting_honesty"),
                "the refusal names the invariant: {first_refusal}"
            );
        }
        Verdict::Passed => panic!("the lying adapter must not certify"),
    }
    assert!(matches!(
        report.six_box.conformance,
        BoxStatus::Untested { .. }
    ));
    assert!(
        report.digest_verifies(),
        "even a refused record's digest re-derives (the evidence stays)"
    );
}

/// A run that FAILS is not a completion (`PHASE-8.6.7.1`): the completion
/// trigger refuses an adapter whose run ends `FailedKnown`, and the refusal
/// carries the provider's reason. This passed before the repair: the arm
/// accepted either terminal event.
#[tokio::test]
async fn a_failed_run_is_refused_as_completion() {
    let report = certify(
        one(complete_scenario("vendor:failing", FailingAdapter)),
        dev_six_box_evidence(),
    )
    .await;
    match &report.verdict {
        Verdict::Refused { first_refusal } => {
            assert!(
                first_refusal.starts_with("terminal_completion: "),
                "the refusal names the completion invariant: {first_refusal}"
            );
            assert!(
                first_refusal.contains("the provider rejected the request"),
                "the refusal carries the provider's reason: {first_refusal}"
            );
        }
        Verdict::Passed => panic!("an adapter whose run failed must not certify as completing"),
    }
    assert!(matches!(
        report.six_box.conformance,
        BoxStatus::Untested { .. }
    ));
}

/// A vendor adapter that completes, with its cancellation outcome and its
/// reading of an empty receipt chosen by the test: each refusal below trips
/// exactly one condition of one invariant.
struct ConfiguredAdapter {
    cancel: CancellationOutcome,
    usage: NormalizedUsage,
}

impl Adapter for ConfiguredAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(OneShotStream {
                state: Some(AttemptEvent::Completed { usage: None }),
            })),
        )
    }

    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        self.cancel
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        StatusLookupOutcome::Unsupported
    }

    fn normalize_usage(&self, _raw_receipt: &serde_json::Value) -> NormalizedUsage {
        self.usage.clone()
    }
}

fn unknown_usage() -> NormalizedUsage {
    NormalizedUsage {
        input_tokens: None,
        output_tokens: None,
        cost: None,
        confidence: UsageConfidence::Unknown,
    }
}

/// An empty receipt is unknown in EVERY dimension: fabricating any one of
/// them, alone, is refused. The lying adapter above fabricates all four at
/// once, which could not tell one condition from another.
#[tokio::test]
async fn fabricating_any_one_usage_dimension_is_refused() {
    let one_lie: [(&str, NormalizedUsage); 4] = [
        (
            "input_tokens",
            NormalizedUsage {
                input_tokens: Some(0),
                ..unknown_usage()
            },
        ),
        (
            "output_tokens",
            NormalizedUsage {
                output_tokens: Some(0),
                ..unknown_usage()
            },
        ),
        (
            "cost",
            NormalizedUsage {
                cost: Some(json!(0)),
                ..unknown_usage()
            },
        ),
        (
            "confidence",
            NormalizedUsage {
                confidence: UsageConfidence::Exact,
                ..unknown_usage()
            },
        ),
    ];
    for (lie, usage) in one_lie {
        let report = certify(
            one(complete_scenario(
                "vendor:one-lie",
                ConfiguredAdapter {
                    cancel: CancellationOutcome::BestEffort,
                    usage,
                },
            )),
            dev_six_box_evidence(),
        )
        .await;
        match &report.verdict {
            Verdict::Refused { first_refusal } => assert!(
                first_refusal.starts_with("usage_accounting_honesty: "),
                "{lie}: {first_refusal}"
            ),
            Verdict::Passed => panic!("an empty receipt read with a fabricated {lie} certified"),
        }
    }
}

/// A cancel that reports more than the adapter declared is refused: the
/// adapter declares best-effort and reports a confirmed cancellation.
#[tokio::test]
async fn a_cancel_claiming_more_than_its_declaration_is_refused() {
    let report = certify(
        one(scenario(
            "vendor:over-claiming",
            ConfiguredAdapter {
                cancel: CancellationOutcome::Confirmed,
                usage: unknown_usage(),
            },
            Trigger::Hang,
            "hang",
        )),
        dev_six_box_evidence(),
    )
    .await;
    match &report.verdict {
        Verdict::Refused { first_refusal } => assert!(
            first_refusal
                .starts_with("cancellation_matches_declaration: cancel reported Confirmed"),
            "{first_refusal}"
        ),
        Verdict::Passed => panic!("a cancel exceeding its declaration certified"),
    }
}

/// The record names, scenario by scenario, the trigger, the capabilities the
/// adapter declared and every check it ran. The usage invariant is named when
/// it passes: before `PHASE-8.6.7.3` it appeared only as a refusal, and every
/// passing record claimed six invariants over three checks.
#[tokio::test]
async fn the_record_names_every_check_each_scenario_ran() {
    let report = certify(vendor_suite(SDK_VERSION), dev_six_box_evidence()).await;
    let shape: Vec<(Trigger, Vec<String>)> = report
        .scenarios
        .iter()
        .map(|s| (s.trigger, names(&s.checks)))
        .collect();
    let both = [
        "passed:capability_manifest_agreement",
        "passed:unsupported_lookup_honesty",
    ];
    let with =
        |more: &[&str]| -> Vec<String> { both.iter().chain(more).map(|n| n.to_string()).collect() };
    assert_eq!(
        shape,
        vec![
            (Trigger::Refuse, with(&["passed:dispatch_boundary"])),
            (Trigger::Lose, with(&["passed:ambiguous_outcome_honesty"])),
            (
                Trigger::Hang,
                with(&["passed:cancellation_matches_declaration"])
            ),
            (
                Trigger::Complete,
                with(&[
                    "passed:terminal_completion",
                    "passed:usage_accounting_honesty"
                ])
            ),
        ]
    );
    assert!(report.scenarios.iter().all(|s| s.capabilities == caps()));
    assert_eq!(report.adapter, "vendor:honest");
}

/// A set that leaves an invariant unexercised is refused, naming every
/// invariant no scenario reached, even when everything it did run passed.
#[tokio::test]
async fn a_set_that_leaves_an_invariant_unexercised_is_refused() {
    let report = certify(
        one(complete_scenario("vendor:honest", HONEST)),
        dev_six_box_evidence(),
    )
    .await;
    assert!(report.scenarios[0]
        .checks
        .iter()
        .all(|c| matches!(c, CheckResult::Passed { .. })));
    assert_eq!(
        first_refusal(&report),
        "invariant_not_exercised: no scenario exercised dispatch_boundary, \
         ambiguous_outcome_honesty, cancellation_matches_declaration"
    );
    assert!(matches!(
        report.six_box.conformance,
        BoxStatus::Untested { .. }
    ));
    // ... and an empty set exercises nothing.
    let empty = certify(
        ConformanceSuite::<VendorAdapter> {
            adapter: "vendor:empty".to_string(),
            scenarios: vec![],
        },
        dev_six_box_evidence(),
    )
    .await;
    assert_eq!(
        first_refusal(&empty),
        format!(
            "invariant_not_exercised: no scenario exercised {}",
            INVARIANTS.join(", ")
        )
    );
}

/// The record states ONE contract version: a set whose adapters report two
/// is refused, though every check passed.
#[tokio::test]
async fn scenarios_reporting_different_contract_versions_are_refused() {
    let report = certify(vendor_suite("1"), dev_six_box_evidence()).await;
    assert_eq!(
        first_refusal(&report),
        format!("contract_version: the scenarios report contract versions {SDK_VERSION}, 1")
    );
}

/// The adapter-boundary page shows the record the honest vendor earns: the
/// page's one JSON block is THIS certification's report, field for field and
/// digest included, so the example cannot drift from what the code produces.
#[tokio::test]
async fn the_book_shows_the_record_the_certification_produces() {
    const PAGE: &str = include_str!("../../../docs/book/src/adapter-boundary.md");
    let block = PAGE
        .split("```json\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```").next())
        .expect("the adapter-boundary page shows a JSON record");
    let shown: serde_json::Value = serde_json::from_str(block).expect("the page's record parses");
    let report = certify(vendor_suite(SDK_VERSION), dev_six_box_evidence()).await;
    let produced = serde_json::to_value(&report).expect("the record serializes");
    assert_eq!(
        shown, produced,
        "the page's record is the one the certification produces"
    );
    let parsed: CertificationReport =
        serde_json::from_value(shown).expect("the page's record is a CertificationReport");
    assert!(
        parsed.digest_verifies(),
        "the page's record re-derives its digest"
    );
}
