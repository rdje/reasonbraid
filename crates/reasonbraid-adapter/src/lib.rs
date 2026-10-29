//! # reasonbraid-adapter
//!
//! The harness SDK boundary, supervised provider-CLI adapters, deterministic
//! conformance fixtures, certification helpers and deliberation benchmarks.
//!
//! A harness implements [`Adapter`] in process and declares [`AdapterCapabilities`].
//! [`InvokeOutcome::Accepted`] acknowledges dispatch; the returned [`AttemptHandle`]
//! carries later events. Completion or a proven failure settles the attempt.
//! An unsupported status lookup preserves uncertainty and supplies no retry
//! authorization. Credentials are resolved by each implementation outside this
//! contract.
//!
//! # Exercise the boundary without a provider
//!
//! The embedded [`fixtures`] corpus configures [`FakeAdapter`]. This example
//! consumes two scripted chunks and a terminal completion through the same
//! [`Adapter`] interface used by the node:
//!
//! ```
//! use reasonbraid_adapter::{
//!     fixtures, Adapter, AttemptEvent, FakeAdapter, InvokeOutcome, RunRequest,
//! };
//!
//! # let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
//! # runtime.block_on(async {
//! let fixture = fixtures::corpus()
//!     .into_iter()
//!     .find(|fixture| fixture.name == "complete_streaming")
//!     .unwrap();
//! let adapter = FakeAdapter::from_spec(fixture);
//! let request = RunRequest {
//!     payload: serde_json::json!({"prompt": "Example input"}),
//!     deadline: None,
//!     budget_hint: None,
//! };
//! let InvokeOutcome::Accepted(_ack, mut events) =
//!     adapter.invoke(&request, "rustdoc-stream").await
//! else {
//!     panic!("the scripted fixture must accept");
//! };
//!
//! let mut chunks = Vec::new();
//! let mut completed = false;
//! while let Some(event) = events.next().await {
//!     match event {
//!         AttemptEvent::OutputChunk { chunk } => chunks.push(chunk),
//!         AttemptEvent::Completed { .. } => completed = true,
//!         other => panic!("unexpected scripted event: {other:?}"),
//!     }
//! }
//! assert_eq!(chunks.join(" "), "first fragment second fragment");
//! assert!(completed);
//! # });
//! ```
//!
//! # Integration surfaces
//!
//! [`CodexCliAdapter`] and [`ClaudeCliAdapter`] supervise their respective CLI
//! processes. [`certification`] and [`mod@bench`] retain their own qualification
//! and measurement scopes. [`SDK_VERSION`] identifies the harness contract.
//!
//! A resolver instead publishes [`resolver::ResolverAdvertise`] and runs through
//! an out-of-process worker. Resolver acquisition uses that process boundary;
//! the harness trait does not define an in-process acquisition plugin.
//!
//! Operational contracts and current limits: `docs/book/src/adapter-boundary.md`.

mod claude;
mod codex;
mod contract;
mod fake;
// `SIGNOFF-REPAIR.10.1.2`: the bounded stream readers both provider-CLI adapters share.
pub mod fixtures;
pub mod resolver;
mod subprocess;

mod allowlist;
pub mod bench;
pub mod certification;

pub use allowlist::{capabilities_within, verify_ladder, AllowedCapabilities, RungRefusal};
pub use certification::{
    certify, certify_with_bound_operations, certify_with_limits, dev_six_box_evidence, BoxStatus,
    CertificationReport, CheckResult, ConformanceScenario, ConformanceSuite, HarnessLimits,
    ScenarioRecord, SixBoxEvidence, SixBoxRecord, Trigger, Verdict, INVARIANTS,
};
pub use claude::ClaudeCliAdapter;
pub use codex::CodexCliAdapter;
// `SIGNOFF-REPAIR.10.1.2`: exported so the node's supervisor can pin its own
// output bound against it.
pub use contract::{
    Adapter, AdapterCapabilities, AttemptEvent, AttemptHandle, AttemptResult, AttemptStream,
    CancellationOutcome, CancellationStrength, DispatchAck, InvokeOutcome, NormalizedUsage,
    PolicyInjectionMode, RunRequest, StatusLookupOutcome, UsageConfidence, SDK_VERSION,
};
pub use fake::{FakeAdapter, FixtureSpec, ScriptStep, StatusLookupSpec};
pub use resolver::{ResolverAdvertise, EGRESS_CLASSES, SANDBOX_LEVELS};
pub use subprocess::MAX_LINE_BYTES;
