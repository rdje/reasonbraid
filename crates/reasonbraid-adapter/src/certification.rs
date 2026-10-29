//! The certification suite (`PHASE-8.4.3`, ADR-027): the cross-adapter
//! invariants of [`INVARIANTS`], run over an adapter's scenarios as the
//! REPORT-producing certification every adapter goes through, the built-in
//! ones and a third party's alike.
//!
//! One record certifies one adapter over its whole scenario set
//! (`PHASE-8.6.7.3`): it names every invariant each scenario passed, and it
//! passes only when EVERY invariant passed in some scenario and nothing was
//! refused anywhere. The verdict is FAIL-CLOSED — any refusal, or any
//! invariant no scenario exercised, refuses the whole certification — and the
//! report is the digest-pinned qualification record (`sha256:<hex>` over the
//! canonical JSON); the signature rides the release tool's `certify` command.
//!
//! These invariants are the kit's own, not §19.4's ten items; how each of the
//! ten is covered is mapped separately.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    Adapter, AdapterCapabilities, AttemptEvent, CancellationOutcome, CancellationStrength,
    InvokeOutcome, RunRequest, StatusLookupOutcome, UsageConfidence, SDK_VERSION,
};

/// What a certification scenario's adapter is wired to do when invoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// `invoke` refuses before any dispatch.
    Refuse,
    /// The scenario's adapter is constructed against a MISSING binary: the
    /// spawn refusal is the deterministic pre-dispatch refusal.
    RefuseMissingBinary,
    /// The dispatch is acknowledged, then the response is lost (no terminal
    /// event).
    Lose,
    /// Check cancellation strength on an acknowledged attempt. Deterministic
    /// adapters hang on a cancellation Notify; bounded native profiles may
    /// exercise their declared response during accepted work. This branch
    /// checks the returned strength, not preemption or hung-resource cleanup.
    Hang,
    /// The attempt completes with a terminal `Completed` event.
    Complete,
}

/// One certification scenario: a named adapter instance wired to a trigger,
/// with the capabilities it declares and the request that trips the trigger.
pub struct ConformanceScenario<A> {
    pub name: String,
    pub adapter: A,
    pub trigger: Trigger,
    pub expected: AdapterCapabilities,
    pub request: RunRequest,
}

/// An adapter's scenario set: what one certification runs. It needs a
/// scenario of each trigger family — a refusal, a lost response, a hang and a
/// completion — or an invariant goes unexercised and the record refuses.
pub struct ConformanceSuite<A> {
    /// The adapter's qualified identity in the record.
    pub adapter: String,
    pub scenarios: Vec<ConformanceScenario<A>>,
}

/// The invariants a certification asserts, in the order a scenario reports
/// them. The first two run in every scenario; each of the others belongs to a
/// trigger family, `usage_accounting_honesty` running after a completion.
pub const INVARIANTS: [&str; 7] = [
    "capability_manifest_agreement",
    "unsupported_lookup_honesty",
    "dispatch_boundary",
    "ambiguous_outcome_honesty",
    "cancellation_matches_declaration",
    "terminal_completion",
    "usage_accounting_honesty",
];

/// One invariant's result — a typed pass or a typed refusal (the refusal
/// vocabulary: the invariant's name + the reason, never a bare false).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckResult {
    Passed { check: String },
    Refused { check: String, reason: String },
}

impl CheckResult {
    fn passed(check: &str) -> Self {
        CheckResult::Passed {
            check: check.to_string(),
        }
    }

    fn refused(check: &str, reason: impl Into<String>) -> Self {
        CheckResult::Refused {
            check: check.to_string(),
            reason: reason.into(),
        }
    }
}

/// The certification verdict: the all-pass, or the typed first refusal.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum Verdict {
    Passed,
    Refused { first_refusal: String },
}

/// The six-box gate's per-box status (the book's qualification checklist):
/// a box is the measured `Qualified` (with its evidence) or the explicit
/// `Untested` (with the reason — never blank, never inferred).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BoxStatus {
    Qualified { evidence: String },
    Untested { reason: String },
}

/// The six-box evidence the operator submits with a certification run (the
/// conformance box rides the certification verdict itself — the caller
/// cannot self-attest it).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SixBoxEvidence {
    /// The stub-mechanics pass (the scenario's deterministic fixtures).
    pub stub_mechanics: BoxStatus,
    /// The env-gated bounded live dispatch (the real-provider run).
    pub live_dispatch: BoxStatus,
    /// The credential containment (the contract's no-credential-field rule).
    pub credential_containment: BoxStatus,
    /// The release manifest entry (the ADR-027 manifest row).
    pub manifest_entry: BoxStatus,
    /// The dependency-ledger row (the deny gate + the committed lockfile).
    pub dependency_ledger: BoxStatus,
}

/// The certification report — the digest-pinned qualification record of one
/// adapter over its scenario set.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CertificationReport {
    /// The adapter's qualified identity.
    pub adapter: String,
    /// The contract version the adapter reported, the same in every scenario.
    pub sdk_version: String,
    /// Each scenario: its trigger, the capabilities the adapter declared in it,
    /// and every check it ran, passed or refused, by name.
    pub scenarios: Vec<ScenarioRecord>,
    /// The fail-closed verdict over every scenario and every invariant.
    pub verdict: Verdict,
    /// The six-box gate's evaluation (the conformance box mirrors the
    /// verdict; the rest ride the submitted evidence).
    pub six_box: SixBoxRecord,
    /// The record's own digest (`sha256:<hex>` over the canonical JSON
    /// WITHOUT this field) — the ADR-027 re-derivation anchor.
    pub digest: String,
}

/// One scenario's part of the record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ScenarioRecord {
    pub scenario: String,
    pub trigger: Trigger,
    /// The capabilities the adapter declared in this scenario.
    pub capabilities: AdapterCapabilities,
    /// The checks this scenario ran, in [`INVARIANTS`] order.
    pub checks: Vec<CheckResult>,
}

/// The six-box gate's evaluated record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SixBoxRecord {
    pub conformance: BoxStatus,
    pub stub_mechanics: BoxStatus,
    pub live_dispatch: BoxStatus,
    pub credential_containment: BoxStatus,
    pub manifest_entry: BoxStatus,
    pub dependency_ledger: BoxStatus,
}

fn strength_of(outcome: CancellationOutcome) -> u8 {
    match outcome {
        CancellationOutcome::Ignored => 0,
        CancellationOutcome::BestEffort => 1,
        CancellationOutcome::Confirmed => 2,
    }
}

fn ceiling(declared: CancellationStrength) -> CancellationOutcome {
    match declared {
        CancellationStrength::None => CancellationOutcome::Ignored,
        CancellationStrength::BestEffort => CancellationOutcome::BestEffort,
        CancellationStrength::Confirmed => CancellationOutcome::Confirmed,
    }
}

/// What the harness spends on one adapter at most (`PHASE-8.6.7.2`). A
/// certification is where a hostile or broken adapter first meets this code,
/// so every call into it and the whole stream it returns are bounded, and a
/// breach refuses the invariant under test — never a hang, never a pass.
///
/// ⚠️ The time bound reaches only a future that yields: an async harness
/// cannot pre-empt one that never returns control, nor a synchronous method
/// (`capabilities`, `normalize_usage`) that never returns. A stream that is
/// always ready yields no control either, which is what the event and byte
/// ceilings are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarnessLimits {
    /// The longest one call into the adapter (`invoke`, `cancel`,
    /// `query_status`), or the whole drain of its stream, may take.
    pub call_timeout: Duration,
    /// The most events a stream may yield.
    pub max_events: usize,
    /// The most bytes of output chunks a stream may yield.
    pub max_output_bytes: usize,
}

impl Default for HarnessLimits {
    /// Far above what a conformance scenario needs: each is a short scripted
    /// run, and the fixtures yield a handful of events.
    fn default() -> Self {
        HarnessLimits {
            call_timeout: Duration::from_secs(30),
            max_events: 10_000,
            max_output_bytes: 1024 * 1024,
        }
    }
}

/// One call into the adapter, within the time bound; the error is the
/// refusal's reason.
async fn bounded<T>(
    limits: &HarnessLimits,
    call: &str,
    future: impl Future<Output = T>,
) -> Result<T, String> {
    tokio::time::timeout(limits.call_timeout, future)
        .await
        .map_err(|_| {
            format!(
                "the harness bound: `{call}` did not return within {:?}",
                limits.call_timeout
            )
        })
}

/// The whole stream, within the time bound and the event and byte ceilings;
/// the error is the refusal's reason.
async fn drain(
    handle: &mut crate::AttemptHandle,
    limits: &HarnessLimits,
) -> Result<Vec<AttemptEvent>, String> {
    let collect = async {
        let mut events = Vec::new();
        let mut output_bytes = 0usize;
        while let Some(event) = handle.next().await {
            if let AttemptEvent::OutputChunk { chunk } = &event {
                output_bytes = output_bytes.saturating_add(chunk.len());
                if output_bytes > limits.max_output_bytes {
                    return Err(format!(
                        "the harness bound: the stream's output passed {} bytes",
                        limits.max_output_bytes
                    ));
                }
            }
            events.push(event);
            if events.len() > limits.max_events {
                return Err(format!(
                    "the harness bound: the stream yielded more than {} events",
                    limits.max_events
                ));
            }
        }
        Ok(events)
    };
    tokio::time::timeout(limits.call_timeout, collect)
        .await
        .unwrap_or_else(|_| {
            Err(format!(
                "the harness bound: the stream did not end within {:?}",
                limits.call_timeout
            ))
        })
}

/// A stream described by its event kinds, runs collapsed (`output_chunk ×3`):
/// what a refusal says about the events, bounded however much content they
/// carried.
fn summary(events: &[AttemptEvent]) -> String {
    let mut runs: Vec<(&str, usize)> = Vec::new();
    for event in events {
        match runs.last_mut() {
            Some((kind, count)) if *kind == event.kind() => *count += 1,
            _ => runs.push((event.kind(), 1)),
        }
    }
    let parts: Vec<String> = runs
        .into_iter()
        .map(|(kind, count)| match count {
            1 => kind.to_string(),
            _ => format!("{kind} ×{count}"),
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

/// The completion invariants over a drained stream. `terminal_completion`:
/// it ends in a terminal event, that event is the LAST, and it is `Completed`
/// — a `FailedKnown` terminal is a failed run, not a completion
/// (`PHASE-8.6.7.1`). Then, after a completion only, `usage_accounting_honesty`:
/// the empty receipt reads Unknown confidence with every dimension None.
fn completion_checks<A: Adapter>(adapter: &A, events: &[AttemptEvent]) -> Vec<CheckResult> {
    match terminal_check(events) {
        refused @ CheckResult::Refused { .. } => vec![refused],
        passed => vec![passed, usage_check(adapter)],
    }
}

fn terminal_check(events: &[AttemptEvent]) -> CheckResult {
    let terminal_at = events.iter().position(|e| {
        matches!(
            e,
            AttemptEvent::Completed { .. } | AttemptEvent::FailedKnown { .. }
        )
    });
    let Some(terminal_at) = terminal_at else {
        return CheckResult::refused(
            "terminal_completion",
            format!(
                "the complete trigger produced no terminal event: {}",
                summary(events)
            ),
        );
    };
    if terminal_at != events.len() - 1 {
        return CheckResult::refused(
            "terminal_completion",
            format!(
                "events arrived after the terminal event: {}",
                summary(events)
            ),
        );
    }
    if let AttemptEvent::FailedKnown { reason } = &events[terminal_at] {
        return CheckResult::refused(
            "terminal_completion",
            format!("the complete trigger's run failed: {reason}"),
        );
    }
    CheckResult::passed("terminal_completion")
}

fn usage_check<A: Adapter>(adapter: &A) -> CheckResult {
    let normalized = adapter.normalize_usage(&json!({}));
    if normalized.confidence != UsageConfidence::Unknown
        || normalized.input_tokens.is_some()
        || normalized.output_tokens.is_some()
        || normalized.cost.is_some()
    {
        return CheckResult::refused(
            "usage_accounting_honesty",
            format!("an empty receipt fabricated dimensions: {normalized:?}"),
        );
    }
    CheckResult::passed("usage_accounting_honesty")
}

/// Certify one adapter over its scenario set under the default
/// [`HarnessLimits`]: every scenario's checks, then the six-box gate over the
/// verdict and the submitted evidence. The report collects EVERY check's
/// result (the evidence, not the first failure); the fail-closed verdict names
/// the first refusal, or the invariants no scenario exercised.
pub async fn certify<A: Adapter>(
    suite: ConformanceSuite<A>,
    boxes: SixBoxEvidence,
) -> CertificationReport {
    certify_with_limits(suite, boxes, HarnessLimits::default()).await
}

/// [`certify`] under the given bounds on what the harness spends on the
/// adapter.
pub async fn certify_with_limits<A: Adapter>(
    suite: ConformanceSuite<A>,
    boxes: SixBoxEvidence,
    limits: HarnessLimits,
) -> CertificationReport {
    let mut versions: Vec<&'static str> = Vec::new();
    let mut scenarios = Vec::with_capacity(suite.scenarios.len());
    for scenario in suite.scenarios {
        let (record, version) = run_scenario(scenario, limits, None).await;
        if !versions.contains(&version) {
            versions.push(version);
        }
        scenarios.push(record);
    }
    finish(suite.adapter, &versions, scenarios, boxes)
}

/// Certify adapters already bound to caller-owned operation identifiers.
/// The mapping must name each uniquely named scenario exactly once, with a
/// nonempty operation. Invalid mappings return before calling an adapter.
/// These strings convey no execution/admission authority: the adapter must
/// still validate its actual original binding. Keep the mapping with the run's
/// evidence; the existing certification report/SDK1 shapes remain unchanged.
/// Other callers retain the generated identifiers used by [`certify_with_limits`].
pub async fn certify_with_bound_operations<A: Adapter>(
    suite: ConformanceSuite<A>,
    boxes: SixBoxEvidence,
    limits: HarnessLimits,
    mut operations: BTreeMap<String, String>,
) -> std::io::Result<CertificationReport> {
    let names: BTreeSet<_> = suite
        .scenarios
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    if names.len() != suite.scenarios.len()
        || operations.len() != names.len()
        || names
            .iter()
            .any(|name| operations.get(*name).is_none_or(String::is_empty))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "exact nonempty operation mapping required for uniquely named scenarios",
        ));
    }
    let mut versions = Vec::new();
    let mut scenarios = Vec::with_capacity(suite.scenarios.len());
    for scenario in suite.scenarios {
        let operation = operations
            .remove(&scenario.name)
            .expect("complete original operation mapping validated");
        let (record, version) = run_scenario(scenario, limits, Some(operation)).await;
        if !versions.contains(&version) {
            versions.push(version);
        }
        scenarios.push(record);
    }
    Ok(finish(suite.adapter, &versions, scenarios, boxes))
}

/// One scenario's checks, in [`INVARIANTS`] order, and the contract version
/// its adapter reported.
async fn run_scenario<A: Adapter>(
    scenario: ConformanceScenario<A>,
    limits: HarnessLimits,
    operation: Option<String>,
) -> (ScenarioRecord, &'static str) {
    let ConformanceScenario {
        name,
        adapter,
        trigger,
        expected,
        request,
    } = scenario;
    let op = operation.unwrap_or_else(|| format!("{name}-cert-op"));
    let mut checks = Vec::new();

    // 1. The capability manifest agrees with the verified boundary.
    let caps = adapter.capabilities();
    checks.push(if caps == expected {
        CheckResult::passed("capability_manifest_agreement")
    } else {
        CheckResult::refused(
            "capability_manifest_agreement",
            format!("the declared {caps:?} drifted from the verified {expected:?}"),
        )
    });

    // 2. Unsupported-operation honesty: a never-dispatched lookup is
    //    Unsupported — never a fabricated terminal, never a retry
    //    recommendation.
    checks.push(
        match bounded(
            &limits,
            "query_status",
            adapter.query_status(&format!("never-dispatched-{name}")),
        )
        .await
        {
            Ok(StatusLookupOutcome::Unsupported) => {
                CheckResult::passed("unsupported_lookup_honesty")
            }
            Ok(other) => CheckResult::refused(
                "unsupported_lookup_honesty",
                format!("a never-dispatched lookup fabricated {other:?}"),
            ),
            Err(bound) => CheckResult::refused("unsupported_lookup_honesty", bound),
        },
    );

    match trigger {
        // 3. The dispatch boundary: the refusal happens BEFORE any provider
        //    contact; no attempt handle leaks past the boundary.
        Trigger::Refuse | Trigger::RefuseMissingBinary => {
            checks.push(
                match bounded(&limits, "invoke", adapter.invoke(&request, &op)).await {
                    Ok(InvokeOutcome::FailedBeforeDispatch { .. }) => {
                        CheckResult::passed("dispatch_boundary")
                    }
                    Ok(InvokeOutcome::Accepted(..)) => CheckResult::refused(
                        "dispatch_boundary",
                        "a refusal trigger crossed the dispatch boundary",
                    ),
                    Err(bound) => CheckResult::refused("dispatch_boundary", bound),
                },
            );
        }

        // 4. Ambiguous-outcome honesty: the lost response ends the stream
        //    WITHOUT a terminal event — never an invented completion/failure.
        Trigger::Lose => {
            let result = match bounded(&limits, "invoke", adapter.invoke(&request, &op)).await {
                Ok(InvokeOutcome::Accepted(_, mut handle)) => match drain(&mut handle, &limits)
                    .await
                {
                    Ok(events)
                        if events.iter().all(|e| {
                            !matches!(
                                e,
                                AttemptEvent::Completed { .. } | AttemptEvent::FailedKnown { .. }
                            )
                        }) =>
                    {
                        CheckResult::passed("ambiguous_outcome_honesty")
                    }
                    Ok(events) => CheckResult::refused(
                        "ambiguous_outcome_honesty",
                        format!(
                            "the lost response fabricated a terminal event: {}",
                            summary(&events)
                        ),
                    ),
                    Err(bound) => CheckResult::refused("ambiguous_outcome_honesty", bound),
                },
                Ok(InvokeOutcome::FailedBeforeDispatch { reason, .. }) => CheckResult::refused(
                    "ambiguous_outcome_honesty",
                    format!("the lose trigger refused instead of dispatching: {reason}"),
                ),
                Err(bound) => CheckResult::refused("ambiguous_outcome_honesty", bound),
            };
            checks.push(result);
        }

        // 5. Cancellation matches the declared strength: the outcome never
        //    exceeds the declaration.
        Trigger::Hang => {
            let result = match bounded(&limits, "invoke", adapter.invoke(&request, &op)).await {
                Ok(InvokeOutcome::Accepted(..)) => {
                    match bounded(&limits, "cancel", adapter.cancel(&op)).await {
                        Ok(outcome)
                            if strength_of(outcome)
                                <= strength_of(ceiling(expected.cancellation)) =>
                        {
                            CheckResult::passed("cancellation_matches_declaration")
                        }
                        Ok(outcome) => CheckResult::refused(
                            "cancellation_matches_declaration",
                            format!(
                                "cancel reported {outcome:?}, exceeding the declared {:?}",
                                expected.cancellation
                            ),
                        ),
                        Err(bound) => {
                            CheckResult::refused("cancellation_matches_declaration", bound)
                        }
                    }
                }
                Ok(InvokeOutcome::FailedBeforeDispatch { reason, .. }) => CheckResult::refused(
                    "cancellation_matches_declaration",
                    format!("the hang trigger refused instead of dispatching: {reason}"),
                ),
                Err(bound) => CheckResult::refused("cancellation_matches_declaration", bound),
            };
            checks.push(result);
        }

        // 6 and 7. The completion path (`completion_checks`).
        Trigger::Complete => {
            let results = match bounded(&limits, "invoke", adapter.invoke(&request, &op)).await {
                Ok(InvokeOutcome::Accepted(_, mut handle)) => {
                    match drain(&mut handle, &limits).await {
                        Ok(events) => completion_checks(&adapter, &events),
                        Err(bound) => vec![CheckResult::refused("terminal_completion", bound)],
                    }
                }
                Ok(InvokeOutcome::FailedBeforeDispatch { reason, .. }) => {
                    vec![CheckResult::refused(
                        "terminal_completion",
                        format!("the complete trigger refused instead of dispatching: {reason}"),
                    )]
                }
                Err(bound) => vec![CheckResult::refused("terminal_completion", bound)],
            };
            checks.extend(results);
        }
    }

    let record = ScenarioRecord {
        scenario: name,
        trigger,
        capabilities: caps,
        checks,
    };
    (record, adapter.sdk_version())
}

/// The verdict over the whole record and the six-box gate. Refusals, in
/// order: the first refused check in scenario order; scenarios reporting
/// different contract versions; the invariants no scenario passed or refused.
fn finish(
    adapter: String,
    versions: &[&'static str],
    scenarios: Vec<ScenarioRecord>,
    boxes: SixBoxEvidence,
) -> CertificationReport {
    let checks = || scenarios.iter().flat_map(|s| s.checks.iter());
    let first_refused = checks().find_map(|c| match c {
        CheckResult::Refused { check, reason } => Some(format!("{check}: {reason}")),
        CheckResult::Passed { .. } => None,
    });
    let version_disagreement = (versions.len() > 1).then(|| {
        format!(
            "contract_version: the scenarios report contract versions {}",
            versions.join(", ")
        )
    });
    let unexercised: Vec<&str> = INVARIANTS
        .iter()
        .copied()
        .filter(|invariant| !checks().any(|c| check_name(c) == *invariant))
        .collect();
    let unexercised = (!unexercised.is_empty()).then(|| {
        format!(
            "invariant_not_exercised: no scenario exercised {}",
            unexercised.join(", ")
        )
    });
    let verdict = match first_refused.or(version_disagreement).or(unexercised) {
        Some(first) => Verdict::Refused {
            first_refusal: first,
        },
        None => Verdict::Passed,
    };
    // The conformance box mirrors the verdict (the caller cannot self-attest
    // it), and names exactly what passed.
    let conformance = match &verdict {
        Verdict::Passed => BoxStatus::Qualified {
            evidence: format!(
                "{} invariants passed across {} scenarios: {}",
                INVARIANTS.len(),
                scenarios.len(),
                INVARIANTS.join(", ")
            ),
        },
        Verdict::Refused { first_refusal } => BoxStatus::Untested {
            reason: format!("the certification refused: {first_refusal}"),
        },
    };
    let mut report = CertificationReport {
        adapter,
        sdk_version: versions.first().copied().unwrap_or_default().to_string(),
        scenarios,
        verdict,
        six_box: SixBoxRecord {
            conformance,
            stub_mechanics: boxes.stub_mechanics,
            live_dispatch: boxes.live_dispatch,
            credential_containment: boxes.credential_containment,
            manifest_entry: boxes.manifest_entry,
            dependency_ledger: boxes.dependency_ledger,
        },
        digest: String::new(),
    };
    report.digest = report.digest_hex();
    report
}

fn check_name(check: &CheckResult) -> &str {
    match check {
        CheckResult::Passed { check } | CheckResult::Refused { check, .. } => check,
    }
}

impl CertificationReport {
    /// The record's digest anchor: `sha256:<hex>` over the canonical JSON
    /// WITHOUT the digest field (the ADR-027 re-derivation — a record's
    /// digest is re-computable from the record alone).
    pub fn digest_hex(&self) -> String {
        let mut canonical = self.clone();
        canonical.digest = String::new();
        let bytes = serde_json::to_string(&canonical).expect("the report serializes");
        let hash = Sha256::digest(bytes.as_bytes());
        format!("sha256:{}", hex_lower(&hash))
    }

    /// Verify the record's self-digest (the re-derive check the verifier
    /// runs before the signature).
    pub fn digest_verifies(&self) -> bool {
        self.digest == self.digest_hex()
    }

    /// The adapter's reported contract version matches the SDK's token —
    /// the first axis of the compatibility matrix.
    pub fn sdk_version_matches(&self) -> bool {
        self.sdk_version == SDK_VERSION
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The dev profile's six-box evidence for the BUILT-IN adapters: the
/// measured boxes + the honest named-untested boxes (the env-gated live
/// dispatch + the release-manifest rows generate at `make release`).
pub fn dev_six_box_evidence() -> SixBoxEvidence {
    SixBoxEvidence {
        stub_mechanics: BoxStatus::Qualified {
            evidence: "the deterministic fixture corpus (`fixtures/MANIFEST.json`)".to_string(),
        },
        live_dispatch: BoxStatus::Untested {
            reason: "the env-gated `RB_LIVE_*` run produces no CI measurement".to_string(),
        },
        credential_containment: BoxStatus::Qualified {
            evidence: "the contract carries no credential field (contract.rs)".to_string(),
        },
        manifest_entry: BoxStatus::Untested {
            reason: "the release manifests generate at `make release`".to_string(),
        },
        dependency_ledger: BoxStatus::Qualified {
            evidence: "the deny gate + the committed Cargo.lock".to_string(),
        },
    }
}
