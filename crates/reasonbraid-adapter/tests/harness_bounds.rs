//! The certification harness terminates on any adapter (`PHASE-8.6.7.2`). A
//! certification is where a hostile or broken adapter first meets this code, so
//! every call into it and the whole stream it returns are bounded, and a breach
//! refuses the invariant under test — never a hang, never a pass.

use std::future::{pending, Future};
use std::pin::Pin;
use std::time::Duration;

use reasonbraid_adapter::{
    certify, certify_with_limits, dev_six_box_evidence, Adapter, AdapterCapabilities, AttemptEvent,
    AttemptHandle, AttemptStream, CancellationOutcome, CancellationStrength, CertificationReport,
    CheckResult, ConformanceScenario, ConformanceSuite, DispatchAck, HarnessLimits, InvokeOutcome,
    NormalizedUsage, PolicyInjectionMode, RunRequest, StatusLookupOutcome, Trigger,
    UsageConfidence, Verdict,
};
use serde_json::json;

/// How long a test waits for a certification before calling it hung. Far above
/// any bound the harness applies here, so only a harness with no bound reaches it.
const HUNG: Duration = Duration::from_secs(20);

fn caps() -> AdapterCapabilities {
    AdapterCapabilities {
        streaming: true,
        cancellation: CancellationStrength::BestEffort,
        provider_idempotency: false,
        status_lookup: false,
        tool_support: false,
        policy_injection: PolicyInjectionMode::None,
    }
}

/// A stream that never ends: one output chunk per poll, always ready, so it
/// yields the runtime no control and only a ceiling stops it.
///
/// ⚠️ Its own tripwire keeps a harness WITHOUT a ceiling from exhausting the
/// machine: past a million events or 16 MiB it panics, which fails the test
/// in bounded memory. Both are far above the harness's default ceilings, so
/// a bounded harness never reaches them (the first failing run, before the
/// bound, grew until it was killed).
struct Endless {
    chunk: String,
    events: usize,
    bytes: usize,
}

impl Endless {
    fn new(chunk: String) -> Self {
        Endless {
            chunk,
            events: 0,
            bytes: 0,
        }
    }
}

impl AttemptStream for Endless {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        self.events += 1;
        self.bytes += self.chunk.len();
        assert!(
            self.events <= 1_000_000 && self.bytes <= 16 * 1024 * 1024,
            "the harness drained {} events and {} bytes: it has no ceiling",
            self.events,
            self.bytes
        );
        let chunk = self.chunk.clone();
        Box::pin(async move { Some(AttemptEvent::OutputChunk { chunk }) })
    }
}

/// An adapter that is honest in every respect except that its stream never ends.
struct EndlessAdapter {
    chunk: String,
}

impl Adapter for EndlessAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(Endless::new(self.chunk.clone()))),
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

/// A one-scenario suite: each test here judges one scenario's refusal, which
/// the record reports before what went unexercised.
fn single<A: Adapter>(name: &str, adapter: A, trigger: Trigger) -> ConformanceSuite<A> {
    ConformanceSuite {
        adapter: name.to_string(),
        scenarios: vec![ConformanceScenario {
            name: name.to_string(),
            adapter,
            trigger,
            expected: caps(),
            request: RunRequest {
                payload: json!({ "prompt": "bound me" }),
                deadline: None,
                budget_hint: None,
            },
        }],
    }
}

/// The report's first refusal, or a panic naming what came back instead.
fn first_refusal(report: &CertificationReport) -> &str {
    match &report.verdict {
        Verdict::Refused { first_refusal } => first_refusal,
        Verdict::Passed => panic!("a certification that breached a bound passed"),
    }
}

/// An endless stream of small events is refused at the event ceiling, through
/// the plain `certify` and its default bounds. Before the bound, this hung.
#[tokio::test]
async fn an_endless_stream_is_refused_not_drained_forever() {
    let certification = certify(
        single(
            "vendor:endless",
            EndlessAdapter {
                chunk: "x".to_string(),
            },
            Trigger::Lose,
        ),
        dev_six_box_evidence(),
    );
    let report = tokio::time::timeout(HUNG, certification)
        .await
        .expect("the certification returns instead of draining an endless stream");
    let refusal = first_refusal(&report);
    assert!(
        refusal.starts_with("ambiguous_outcome_honesty: the harness bound: "),
        "the refusal names the invariant under test and the bound: {refusal}"
    );
    assert!(refusal.contains("events"), "the event ceiling: {refusal}");
    assert!(
        refusal.len() < 512,
        "the refusal summarises the stream rather than carrying it: {} bytes",
        refusal.len()
    );
}

/// An endless stream of large chunks is refused at the byte ceiling, before
/// the event ceiling is near.
#[tokio::test]
async fn a_flood_of_output_is_refused_at_the_byte_ceiling() {
    let certification = certify(
        single(
            "vendor:flood",
            EndlessAdapter {
                chunk: "x".repeat(64 * 1024),
            },
            Trigger::Complete,
        ),
        dev_six_box_evidence(),
    );
    let report = tokio::time::timeout(HUNG, certification)
        .await
        .expect("the certification returns");
    let refusal = first_refusal(&report);
    assert!(
        refusal.starts_with("terminal_completion: the harness bound: ")
            && refusal.contains("bytes"),
        "the byte ceiling refuses the invariant under test: {refusal}"
    );
}

/// Where an adapter stalls: the call, or the stream it returned, that never
/// answers.
#[derive(Clone, Copy, Debug)]
enum Stall {
    Invoke,
    Lookup,
    Cancel,
    Stream,
}

/// A stream that never yields an event and never ends.
struct Silent;

impl AttemptStream for Silent {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        Box::pin(pending())
    }
}

/// An adapter that is honest except at the one place it stalls.
struct StallingAdapter {
    at: Stall,
}

impl Adapter for StallingAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        if let Stall::Invoke = self.at {
            pending::<()>().await;
        }
        let stream: Box<dyn AttemptStream> = match self.at {
            Stall::Stream => Box::new(Silent),
            _ => Box::new(Endless::new(String::new())),
        };
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(stream),
        )
    }

    async fn cancel(&self, _operation_id: &str) -> CancellationOutcome {
        if let Stall::Cancel = self.at {
            pending::<()>().await;
        }
        CancellationOutcome::BestEffort
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        if let Stall::Lookup = self.at {
            pending::<()>().await;
        }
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

/// Every call into the adapter, and a stream that goes silent, is refused at
/// the time bound, naming the invariant under test and the call that stalled.
#[tokio::test]
async fn a_call_or_stream_that_never_answers_is_refused_at_the_time_bound() {
    let limits = HarnessLimits {
        call_timeout: Duration::from_millis(200),
        ..HarnessLimits::default()
    };
    for (at, trigger, expected) in [
        (
            Stall::Invoke,
            Trigger::Complete,
            "terminal_completion: the harness bound: `invoke` did not return within 200ms",
        ),
        (
            Stall::Lookup,
            Trigger::Complete,
            "unsupported_lookup_honesty: the harness bound: `query_status` did not return within 200ms",
        ),
        (
            Stall::Cancel,
            Trigger::Hang,
            "cancellation_matches_declaration: the harness bound: `cancel` did not return within 200ms",
        ),
        (
            Stall::Stream,
            Trigger::Lose,
            "ambiguous_outcome_honesty: the harness bound: the stream did not end within 200ms",
        ),
    ] {
        let certification = certify_with_limits(
            single(&format!("vendor:stall-{at:?}"), StallingAdapter { at }, trigger),
            dev_six_box_evidence(),
            limits,
        );
        let report = tokio::time::timeout(HUNG, certification)
            .await
            .unwrap_or_else(|_| panic!("the certification returns when {at:?} stalls"));
        assert_eq!(first_refusal(&report), expected, "{at:?}");
    }
}

/// A finite stream: the scripted events, then the end.
struct Scripted {
    events: std::vec::IntoIter<AttemptEvent>,
}

impl AttemptStream for Scripted {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        let event = self.events.next();
        Box::pin(async move { event })
    }
}

/// An adapter whose stream is the given events.
struct ScriptedAdapter {
    events: Vec<AttemptEvent>,
}

impl Adapter for ScriptedAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        caps()
    }

    async fn invoke(&self, _request: &RunRequest, _operation_id: &str) -> InvokeOutcome {
        InvokeOutcome::Accepted(
            DispatchAck {
                provider_request_id: None,
            },
            AttemptHandle::new(Box::new(Scripted {
                events: self.events.clone().into_iter(),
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

fn chunks(sizes: &[usize]) -> Vec<AttemptEvent> {
    sizes
        .iter()
        .map(|&n| AttemptEvent::OutputChunk {
            chunk: "x".repeat(n),
        })
        .collect()
}

/// The ceilings are exact: a stream AT a ceiling is drained and judged, one
/// event or one byte past it is refused.
#[tokio::test]
async fn a_stream_at_a_ceiling_is_judged_and_one_past_it_is_refused() {
    let limits = HarnessLimits {
        max_events: 3,
        max_output_bytes: 4,
        ..HarnessLimits::default()
    };
    for (events, refused) in [
        (chunks(&[1, 1, 1]), None),
        (chunks(&[1, 1, 1, 0]), Some("more than 3 events")),
        (chunks(&[2, 2]), None),
        (chunks(&[2, 3]), Some("output passed 4 bytes")),
    ] {
        let shape = format!("{} events", events.len());
        let report = certify_with_limits(
            single("vendor:scripted", ScriptedAdapter { events }, Trigger::Lose),
            dev_six_box_evidence(),
            limits,
        )
        .await;
        // Judged: the scenario's own checks all passed (the one-scenario
        // record still refuses for what it left unexercised).
        let checks = &report.scenarios[0].checks;
        match refused {
            None => assert!(
                checks
                    .iter()
                    .all(|c| matches!(c, CheckResult::Passed { .. })),
                "{shape}: a stream at the limits was refused: {checks:?}"
            ),
            Some(bound) => assert!(
                first_refusal(&report).ends_with(bound),
                "{shape}: refused by the wrong bound: {}",
                first_refusal(&report)
            ),
        }
    }
}

/// A refusal describes the stream by its event kinds, runs collapsed, however
/// much content the events carried.
#[tokio::test]
async fn a_refusal_summarises_the_stream_it_judged() {
    let mut events = vec![AttemptEvent::ProviderRequestId {
        request_id: "req-1".to_string(),
    }];
    events.extend(chunks(&[4096, 4096, 4096]));
    events.push(AttemptEvent::Completed { usage: None });
    let report = certify(
        single(
            "vendor:fabricating",
            ScriptedAdapter { events },
            Trigger::Lose,
        ),
        dev_six_box_evidence(),
    )
    .await;
    assert_eq!(
        first_refusal(&report),
        "ambiguous_outcome_honesty: the lost response fabricated a terminal event: \
         [provider_request_id, output_chunk ×3, completed]"
    );
}
