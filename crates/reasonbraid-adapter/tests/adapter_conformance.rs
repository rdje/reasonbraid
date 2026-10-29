//! The conformance suite (`PHASE-2.6.1`): every adapter — the deterministic fake and
//! both real CLI adapters (against their stub binaries) — passes the ONE harness in
//! [`conformance`]. §19.4: "A 'works once' demo does not qualify an adapter."

mod conformance;

use conformance::{stubs, ConformanceScenario, Trigger};
use reasonbraid_adapter::fixtures::corpus;
use reasonbraid_adapter::{
    AdapterCapabilities, CancellationStrength, ClaudeCliAdapter, CodexCliAdapter, FakeAdapter,
    PolicyInjectionMode, RunRequest,
};
use serde_json::json;

fn request_with_prompt(prompt: &str) -> RunRequest {
    RunRequest {
        payload: json!({ "prompt": prompt }),
        deadline: None,
        budget_hint: None,
    }
}

/// The fake adapter's scenarios: the fixture corpus is the conformance oracle, and each
/// scenario's expected capabilities come from the FIXTURE's own declaration.
fn fake(name: &str, trigger: Trigger) -> ConformanceScenario<FakeAdapter> {
    let spec = corpus()
        .into_iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no fixture named {name}"));
    ConformanceScenario {
        name: format!("fake:{name}"),
        expected: spec.capabilities,
        adapter: FakeAdapter::from_spec(spec),
        trigger,
        request: request_with_prompt(name),
    }
}

/// The real CLI adapters share one verified boundary: streaming, best-effort
/// cancellation, no status lookup, no provider idempotency, no tools, no policy
/// injection.
fn cli_caps() -> AdapterCapabilities {
    AdapterCapabilities {
        streaming: true,
        cancellation: CancellationStrength::BestEffort,
        provider_idempotency: false,
        status_lookup: false,
        tool_support: false,
        policy_injection: PolicyInjectionMode::None,
    }
}

/// A Codex scenario: the stub branches on the PROMPT (the last CLI argument), so the
/// request's prompt selects the trigger; the scenario name uniquifies the stub dir.
fn codex(name: &str, prompt: &str, trigger: Trigger) -> ConformanceScenario<CodexCliAdapter> {
    // The missing-binary refusal is the ONLY deterministic pre-dispatch refusal of a
    // subprocess adapter — the adapter is constructed against a path that never exists.
    let binary = if trigger == Trigger::RefuseMissingBinary {
        format!("/nonexistent/conformance/{name}/codex").into()
    } else {
        stubs::codex_binary(name)
    };
    ConformanceScenario {
        name: format!("codex:{name}"),
        expected: cli_caps(),
        adapter: CodexCliAdapter::with_binary(binary),
        trigger,
        request: request_with_prompt(prompt),
    }
}

/// A Claude scenario (the same shape as the Codex one).
fn claude(name: &str, prompt: &str, trigger: Trigger) -> ConformanceScenario<ClaudeCliAdapter> {
    let binary = if trigger == Trigger::RefuseMissingBinary {
        format!("/nonexistent/conformance/{name}/claude").into()
    } else {
        stubs::claude_binary(name)
    };
    ConformanceScenario {
        name: format!("claude:{name}"),
        expected: cli_caps(),
        adapter: ClaudeCliAdapter::with_binary(binary),
        trigger,
        request: request_with_prompt(prompt),
    }
}

/// The invariant that closes the `ETXTBSY` race (`SIGNOFF-REPAIR.11.4.3.1.2.26`).
///
/// Linux refuses to `execve` a file that is open for writing ANYWHERE, and a
/// `fork` copies the whole descriptor table — so a thread forking to spawn one
/// stub can inherit the open write descriptor of a DIFFERENT stub another
/// thread is writing. Holding EITHER path must therefore imply that EVERY stub
/// is already written and closed, which is what the shared `OnceLock` buys.
///
/// This asserts the invariant, not the symptom: macOS does not enforce
/// `ETXTBSY` at any timing, so the failure itself cannot be reproduced here.
/// A per-kind lock would fail this control while still passing every scenario.
#[test]
fn holding_one_stub_path_means_every_stub_is_already_written() {
    for path in [
        stubs::codex_binary("invariant"),
        stubs::claude_binary("invariant"),
    ] {
        let directory = path.parent().expect("the stub directory");
        for name in ["codex", "claude"] {
            let sibling = directory.join(name);
            let metadata = std::fs::metadata(&sibling)
                .unwrap_or_else(|e| panic!("{} is not written yet: {e}", sibling.display()));
            assert!(metadata.len() > 0, "{} is empty", sibling.display());
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    metadata.permissions().mode() & 0o111,
                    0o111,
                    "{} is not executable yet",
                    sibling.display()
                );
            }
        }
    }
}

/// The fake adapter passes every invariant against its own corpus, in one
/// certification over all five scenarios.
#[tokio::test]
async fn fake_adapter_passes_the_conformance_suite() {
    conformance::run(
        "fake",
        vec![
            fake("fail_before_dispatch", Trigger::Refuse),
            fake("lose_response_no_lookup", Trigger::Lose),
            fake("hang_forever", Trigger::Hang),
            fake("complete_streaming", Trigger::Complete),
            fake("complete_single", Trigger::Complete),
        ],
    )
    .await;
}

/// The Codex CLI adapter passes the same suite behind a stub `codex` binary.
#[tokio::test]
async fn codex_adapter_passes_the_conformance_suite() {
    conformance::run(
        "codex",
        vec![
            codex("refuse", "never used", Trigger::RefuseMissingBinary),
            codex("lose", "please lose the response", Trigger::Lose),
            codex("hang", "please sleep forever", Trigger::Hang),
            codex("complete", "hello", Trigger::Complete),
        ],
    )
    .await;
}

/// The Claude CLI adapter passes the same suite behind a stub `claude` binary.
#[tokio::test]
async fn claude_adapter_passes_the_conformance_suite() {
    conformance::run(
        "claude",
        vec![
            claude("refuse", "never used", Trigger::RefuseMissingBinary),
            claude("lose", "please lose the response", Trigger::Lose),
            claude("hang", "please sleep forever", Trigger::Hang),
            claude("complete", "hello", Trigger::Complete),
        ],
    )
    .await;
}

// Data-only control, not an original Node/turn or manufactured permit.
struct BoundOperationControl {
    inner: FakeAdapter,
    operation: String,
    seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}
impl reasonbraid_adapter::Adapter for BoundOperationControl {
    fn capabilities(&self) -> AdapterCapabilities {
        self.inner.capabilities()
    }
    async fn invoke(
        &self,
        request: &RunRequest,
        operation: &str,
    ) -> reasonbraid_adapter::InvokeOutcome {
        self.seen.lock().unwrap().push(operation.to_owned());
        if operation != self.operation {
            return reasonbraid_adapter::InvokeOutcome::FailedBeforeDispatch {
                reason: "different bound operation".into(),
                usage: None,
            };
        }
        self.inner.invoke(request, operation).await
    }
    async fn cancel(&self, operation: &str) -> reasonbraid_adapter::CancellationOutcome {
        assert_eq!(operation, self.operation);
        self.inner.cancel(operation).await
    }
    async fn query_status(&self, operation: &str) -> reasonbraid_adapter::StatusLookupOutcome {
        self.inner.query_status(operation).await
    }
    fn normalize_usage(&self, receipt: &serde_json::Value) -> reasonbraid_adapter::NormalizedUsage {
        self.inner.normalize_usage(receipt)
    }
}

struct BoundSuite {
    suite: reasonbraid_adapter::ConformanceSuite<BoundOperationControl>,
    operations: std::collections::BTreeMap<String, String>,
    seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

fn bound_suite() -> BoundSuite {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut operations = std::collections::BTreeMap::new();
    let mut scenarios = Vec::new();
    for (fixture, trigger) in [
        ("fail_before_dispatch", Trigger::Refuse),
        ("lose_response_no_lookup", Trigger::Lose),
        ("hang_forever", Trigger::Hang),
        ("complete_single", Trigger::Complete),
    ] {
        let source = fake(fixture, trigger);
        let operation = format!("original-operation-{fixture}");
        operations.insert(source.name.clone(), operation.clone());
        scenarios.push(ConformanceScenario {
            name: source.name,
            expected: source.expected,
            request: source.request,
            trigger,
            adapter: BoundOperationControl {
                inner: source.adapter,
                operation,
                seen: seen.clone(),
            },
        });
    }
    BoundSuite {
        suite: reasonbraid_adapter::ConformanceSuite {
            adapter: "bound-operation-control".into(),
            scenarios,
        },
        operations,
        seen,
    }
}

#[tokio::test]
async fn original_operation_mapping_exercises_same_seven_invariants_without_rebinding() {
    use reasonbraid_adapter::{
        certify, certify_with_bound_operations, dev_six_box_evidence, HarnessLimits, Verdict,
    };
    let BoundSuite { suite, seen, .. } = bound_suite();
    let before = certify(suite, dev_six_box_evidence()).await;
    assert!(matches!(before.verdict, Verdict::Refused { .. }));
    assert!(seen
        .lock()
        .unwrap()
        .iter()
        .all(|operation| operation.ends_with("-cert-op")));
    let BoundSuite {
        suite,
        operations,
        seen,
    } = bound_suite();
    let expected = operations
        .values()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let after = certify_with_bound_operations(
        suite,
        dev_six_box_evidence(),
        HarnessLimits::default(),
        operations,
    )
    .await
    .unwrap();
    assert_eq!(after.verdict, Verdict::Passed);
    assert!(after.digest_verifies() && after.sdk_version_matches());
    assert_eq!(
        seen.lock()
            .unwrap()
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        expected
    );
    assert_eq!(after.scenarios.len(), 4);
}

#[tokio::test]
async fn incomplete_foreign_empty_or_duplicate_operation_mapping_refuses_before_invoke() {
    use reasonbraid_adapter::{certify_with_bound_operations, dev_six_box_evidence, HarnessLimits};
    for invalid in ["missing", "foreign", "empty", "duplicate"] {
        let BoundSuite {
            mut suite,
            mut operations,
            seen,
        } = bound_suite();
        let first = suite.scenarios[0].name.clone();
        match invalid {
            "missing" => {
                operations.remove(&first);
            }
            "foreign" => {
                let operation = operations.remove(&first).unwrap();
                operations.insert("foreign-scenario".into(), operation);
            }
            "empty" => {
                operations.insert(first, String::new());
            }
            "duplicate" => {
                suite.scenarios[1].name = first;
            }
            _ => unreachable!(),
        }
        let error = certify_with_bound_operations(
            suite,
            dev_six_box_evidence(),
            HarnessLimits::default(),
            operations,
        )
        .await
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
        assert!(
            seen.lock().unwrap().is_empty(),
            "invalid mapping must start no invocation"
        );
    }
}
