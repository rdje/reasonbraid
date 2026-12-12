//! Offline tests for the Claude CLI adapter (`PHASE-1.4.1`): the supervision mechanics
//! are exercised against a STUB binary that mimics `claude -p --json`'s event stream
//! — no provider spend, fully deterministic. The real dispatch is the env-gated live
//! test in `crates/reasonbraid-node/tests/claude_live.rs`.
//!
//! The stub is a POSIX shell script written under the build dir, so the tests cover
//! the REAL subprocess boundary (spawn, JSONL parsing, exit-status verdicts, kill) —
//! only the provider behind the binary is fake. The cross-adapter checks (the seven
//! of `reasonbraid_adapter::INVARIANTS`) run in the shared conformance harness
//! (`tests/conformance/`); this file owns the CLAUDE-specific mechanics.

#[path = "conformance/stubs.rs"]
#[allow(dead_code)]
// this binary uses only ITS provider's stub; the sibling serves the other adapter's tests
mod stubs;

#[path = "conformance/lifetime.rs"]
mod lifetime;

use std::time::Duration;

use reasonbraid_adapter::{
    Adapter, AttemptEvent, AttemptResult, CancellationOutcome, ClaudeCliAdapter, InvokeOutcome,
    NormalizedUsage, RunRequest, UsageConfidence,
};
use serde_json::{json, Value};

fn adapter_with_stub(name: &str) -> ClaudeCliAdapter {
    ClaudeCliAdapter::with_binary(stubs::claude_binary(name))
}

fn request_with(prompt: &str) -> RunRequest {
    RunRequest {
        payload: json!({ "prompt": prompt }),
        deadline: None,
        budget_hint: None,
    }
}

/// The happy path: init surfaces the session id, each TEXT block streams as a chunk
/// (the thinking block is skipped), and the result completes with usage + money cost.
#[tokio::test]
async fn complete_path_streams_events_and_normalizes_usage() {
    let adapter = adapter_with_stub("complete");
    let InvokeOutcome::Accepted(ack, mut handle) =
        adapter.invoke(&request_with("ok"), "op_ok").await
    else {
        panic!("expected an accepted dispatch");
    };
    assert!(
        ack.provider_request_id.is_none(),
        "claude reveals its session id in the stream"
    );

    let mut events = Vec::new();
    while let Some(event) = handle.next().await {
        events.push(event);
    }
    assert_eq!(events.len(), 4);
    assert_eq!(
        events[0],
        AttemptEvent::ProviderRequestId {
            request_id: "stub_ok".to_string()
        }
    );
    assert_eq!(
        events[1],
        AttemptEvent::OutputChunk {
            chunk: "hello ok".to_string()
        }
    );
    assert_eq!(
        events[2],
        AttemptEvent::OutputChunk {
            chunk: "world".to_string()
        }
    );
    let AttemptEvent::Completed { usage } = &events[3] else {
        panic!("expected completion, got {:?}", events[3]);
    };
    let usage = adapter.normalize_usage(usage.as_ref().unwrap());
    assert_eq!(usage.input_tokens, Some(10));
    assert_eq!(usage.output_tokens, Some(3));
    assert_eq!(usage.confidence, UsageConfidence::Exact);
    // Claude reports MONEY: the cost is known (unlike Codex, tokens only).
    assert_eq!(usage.cost, Some(json!(0.001234)));
}

/// Whether the process is present, including a zombie.
fn present(pid: &str) -> bool {
    std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .expect("ps runs")
        .status
        .success()
}

fn running(pid: &str) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .expect("ps runs");
    let state = String::from_utf8_lossy(&out.stdout).trim().to_string();
    !state.is_empty() && !state.starts_with('Z')
}

/// Bound startup so a silent stub cannot strand a lifecycle control.
async fn pid_of(handle: &mut reasonbraid_adapter::AttemptHandle) -> String {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match handle.next().await {
                Some(AttemptEvent::OutputChunk { chunk }) => {
                    return chunk.strip_prefix("pid:").map(str::to_string).expect("pid");
                }
                Some(_) => {}
                None => panic!("the stream ended before the pid"),
            }
        }
    })
    .await
    .expect("the stub reports its ready PID within the test deadline")
}

#[tokio::test]
async fn closing_the_lifetime_endpoint_ends_an_uncancelled_stub() {
    let mut lifetime = lifetime::Lifetime::new("claude-close");
    let adapter = adapter_with_stub("guard");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with(&lifetime.prompt()), "op_guard")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    let pid = pid_of(&mut handle).await;
    assert!(running(&pid), "the held endpoint keeps the child live");
    lifetime.close();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(2), handle.next())
            .await
            .unwrap(),
        Some(AttemptEvent::OutputChunk {
            chunk: "guard:eof".into()
        })
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(2), handle.next())
            .await
            .unwrap(),
        None
    );
    assert!(!present(&pid), "the uncancelled stub is reaped");
}

/// `SIGNOFF-REPAIR.10.1.3`: the Claude mirror. The child is gone by the time the
/// `result` is reported.
#[tokio::test]
async fn a_completed_child_is_reaped_before_completed_is_returned() {
    let adapter = adapter_with_stub("linger");
    let InvokeOutcome::Accepted(_, mut handle) =
        adapter.invoke(&request_with("linger"), "op_linger").await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut pid = None;
    loop {
        match handle.next().await {
            Some(AttemptEvent::OutputChunk { chunk }) => {
                pid = chunk.strip_prefix("pid:").map(str::to_string);
            }
            Some(AttemptEvent::Completed { .. }) => break,
            Some(_) => {}
            None => panic!("the stream ended without a completion"),
        }
    }
    let pid = pid.expect("the stub reports its pid");
    assert!(
        !present(&pid),
        "the child {pid} is gone when Completed arrives"
    );
}

/// `SIGNOFF-REPAIR.10.1.3`: the Claude mirror. Dropping the handle stops the child.
#[tokio::test]
async fn an_abandoned_attempt_does_not_leave_its_child_running() {
    let lifetime = lifetime::Lifetime::new("claude-abandon");
    let adapter = adapter_with_stub("guard");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with(&lifetime.prompt()), "op_abandon")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    let pid = pid_of(&mut handle).await;
    assert!(running(&pid), "the held endpoint keeps the child live");
    drop(handle);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while present(&pid) && std::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        !present(&pid),
        "the abandoned child {pid} is stopped and reaped while the endpoint remains held"
    );
}

/// `SIGNOFF-REPAIR.10.1.2`: the Claude mirror of the codex control. A stderr
/// tail that ends mid-character is a failure, not a panic.
#[tokio::test]
async fn a_multibyte_stderr_tail_is_a_failure_not_a_panic() {
    let adapter = adapter_with_stub("utf8");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with("stderr-utf8"), "op_utf8")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut last = None;
    while let Some(event) = handle.next().await {
        last = Some(event);
    }
    let Some(AttemptEvent::FailedKnown { reason, .. }) = last else {
        panic!("a failing exit is a known failure");
    };
    assert!(
        reason.contains('é'),
        "the tail is carried, whole characters only: {reason}"
    );
}

/// `PHASE-8.6.7.4`: the Claude mirror of the codex control. An event line
/// longer than the adapter's 2 MiB bound is a known failure naming the bound;
/// the bound was in the code (`SIGNOFF-REPAIR.10.1.2`) and only Codex's test
/// drove it.
#[tokio::test]
async fn an_over_long_stdout_line_is_refused_by_name() {
    let adapter = adapter_with_stub("long-line");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with("long-line"), "op_long_line")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut last = None;
    let drained = tokio::time::timeout(Duration::from_secs(30), async {
        while let Some(event) = handle.next().await {
            last = Some(event);
        }
    })
    .await;
    assert!(drained.is_ok(), "the attempt ends");
    let Some(AttemptEvent::FailedKnown { reason, .. }) = last else {
        panic!("an over-long line is a known failure: {last:?}");
    };
    assert!(
        reason.contains("byte bound"),
        "the refusal names the bound: {reason}"
    );
}

/// `SIGNOFF-REPAIR.10.1.1`: a prompt is never read as a command-line option.
/// Claude's `EXEC_ARGS` already ended with `--` (because `--tools` is variadic);
/// this pins that, so the separator cannot go without a test failing, and it
/// asserts the argv the stub RECEIVED rather than the source.
#[tokio::test]
async fn a_prompt_is_never_read_as_an_option() {
    let adapter = adapter_with_stub("argv");
    let prompt = "--argv-probe=--dangerously-skip-permissions";
    let InvokeOutcome::Accepted(_, mut handle) =
        adapter.invoke(&request_with(prompt), "op_argv").await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut argv = None;
    while let Some(event) = handle.next().await {
        if let AttemptEvent::OutputChunk { chunk } = event {
            argv = Some(chunk);
        }
    }
    let argv = argv.expect("the stub replies with its argv");
    let args: Vec<&str> = argv.split('|').collect();
    assert_eq!(
        args.last(),
        Some(&prompt),
        "the prompt is the last argument, whole: {args:?}"
    );
    assert_eq!(
        args.get(args.len() - 2),
        Some(&"--"),
        "`--` ends the options before the prompt: {args:?}"
    );
    // Exactly ONE `--`: a second one earlier would turn every flag after it
    // into positional text, the sandbox included, while the prompt stayed safe.
    assert_eq!(
        args.iter().filter(|a| **a == "--").count(),
        1,
        "`--` appears once, just before the prompt: {args:?}"
    );
    assert!(args.contains(&"--restricted"), "{args:?}");
}

/// The run payload's `prompt` travels as the USER prompt (an argument), verbatim.
#[tokio::test]
async fn prompt_travels_as_user_content() {
    let adapter = adapter_with_stub("prompt");
    let InvokeOutcome::Accepted(_, mut handle) =
        adapter.invoke(&request_with("echo me"), "op_echo").await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut chunks = Vec::new();
    while let Some(event) = handle.next().await {
        if let AttemptEvent::OutputChunk { chunk } = event {
            chunks.push(chunk);
        }
    }
    assert_eq!(
        chunks.first().map(String::as_str),
        Some("hello echo me"),
        "the prompt is user content, passed verbatim as the first chunk"
    );
}

/// A non-zero exit is a definitive, PROVEN failure — never a guess.
#[tokio::test]
async fn nonzero_exit_produces_failed_known_with_the_stderr_tail() {
    let adapter = adapter_with_stub("fail");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with("please fail"), "op_fail")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut terminal = None;
    while let Some(event) = handle.next().await {
        if let AttemptEvent::FailedKnown { reason, .. } = event {
            terminal = Some(reason);
        }
    }
    let reason = terminal.expect("a non-zero exit must produce a terminal failure");
    assert!(reason.contains("simulated provider error"), "got: {reason}");
}

/// A `result` event with `is_error:true` is the provider TELLING us it failed — a
/// definitive failure carrying the provider's own message, even before the exit status.
#[tokio::test]
async fn is_error_result_is_a_definitive_failure_with_the_provider_message() {
    let adapter = adapter_with_stub("refuse");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with("please refuse"), "op_refuse")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    let mut terminal = None;
    while let Some(event) = handle.next().await {
        if let AttemptEvent::FailedKnown { reason, .. } = event {
            terminal = Some(reason);
        }
    }
    let reason = terminal.expect("an is_error result must produce a terminal failure");
    assert!(
        reason.contains("simulated provider refusal"),
        "got: {reason}"
    );
}

#[tokio::test]
async fn typed_terminal_refusal_is_a_definitive_failure() {
    let adapter = adapter_with_stub("typed_terminal_result");
    let legacy = json!({"kind":"failed_known","reason":"legacy failure"});
    let event: AttemptEvent = serde_json::from_value(legacy.clone()).unwrap();
    let result: AttemptResult = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(serde_json::to_value(event).unwrap(), legacy);
    assert_eq!(serde_json::to_value(result).unwrap(), legacy);

    for (prompt, refused, metered) in [
        ("typed-refusal", true, false),
        ("typed-refusal-metered", true, true),
        ("typed-refusal-zeroed", true, false),
        ("typed-refusal-budget-partial", true, false),
        ("ordinary-completion", false, false),
    ] {
        let InvokeOutcome::Accepted(_, mut handle) =
            adapter.invoke(&request_with(prompt), prompt).await
        else {
            panic!("expected an accepted dispatch");
        };
        assert!(matches!(
            handle.next().await,
            Some(AttemptEvent::ProviderRequestId { .. })
        ));
        let terminal = handle.next().await;
        if refused {
            assert_eq!(
                terminal,
                Some(AttemptEvent::FailedKnown {
                    reason: "Claude stopped because the model refused to continue.".into(),
                    usage: metered.then(|| NormalizedUsage {
                        input_tokens: Some(10),
                        output_tokens: Some(0),
                        cost: Some(json!(0.01)),
                        confidence: UsageConfidence::Exact,
                    }),
                }),
                "{prompt}"
            );
        } else {
            assert!(matches!(terminal, Some(AttemptEvent::Completed { .. })));
        }
        assert_eq!(handle.next().await, None);
    }
}

#[tokio::test]
async fn budget_stop_uses_only_complete_per_model_dimensions() {
    let adapter = adapter_with_stub("budget_stop");
    let model = |input, cached, written, output| {
        json!({
            "inputTokens": input, "cacheReadInputTokens": cached,
            "cacheCreationInputTokens": written, "outputTokens": output,
            "thinkingTokens": 1, "cacheCreationEphemeral5mInputTokens": 2,
        })
    };
    let first = model(20, 3, 2, 5);
    for (name, models, expected) in [
        (
            "complete",
            json!({"a": first.clone(), "b": model(11, 7, 1, 0)}),
            Some((Some(44), Some(5))),
        ),
        (
            "missing-cache",
            json!({"a": first.clone(), "b": {"inputTokens": 11, "outputTokens": 0}}),
            Some((None, Some(5))),
        ),
        (
            "overflow",
            json!({"a": model(i64::MAX, 0, 0, 0), "b": model(1, 0, 0, 3)}),
            Some((None, Some(3))),
        ),
        (
            "invalid-output",
            json!({"a": first, "b": model(0, 0, 0, -1)}),
            Some((Some(25), None)),
        ),
        ("zeroed", json!({"a": model(0, 0, 0, 0)}), None),
        ("empty", json!({}), None),
    ] {
        let prompt = format!("test-budget-stop {models}");
        let InvokeOutcome::Accepted(_, mut handle) =
            adapter.invoke(&request_with(&prompt), name).await
        else {
            panic!("expected an accepted dispatch");
        };
        assert!(matches!(
            handle.next().await,
            Some(AttemptEvent::ProviderRequestId { .. })
        ));
        assert_eq!(
            handle.next().await,
            Some(AttemptEvent::FailedKnown {
                reason: "claude reported an error result".into(),
                usage: expected.map(|(input_tokens, output_tokens)| NormalizedUsage {
                    input_tokens,
                    output_tokens,
                    cost: Some(json!(0.001)),
                    confidence: UsageConfidence::Exact,
                }),
            }),
            "{name}"
        );
        assert_eq!(handle.next().await, None);
    }
}

#[tokio::test]
async fn typed_http_400_carries_measured_work_on_a_failed_result() {
    let adapter = adapter_with_stub("api_error");
    let measured = json!({
        "primary": {"inputTokens": 20, "outputTokens": 5,
                    "cacheCreationInputTokens": 0, "cacheReadInputTokens": 0},
    });
    for (name, subtype, status, models, has_usage) in [
        ("typed", "success", Some(400), measured.clone(), true),
        ("first-request", "success", Some(400), json!({}), false),
        ("transport", "success", Some(500), measured.clone(), false),
        ("untyped", "success", None, measured.clone(), false),
        ("crash", "error_during_execution", None, measured, false),
    ] {
        let result = json!({
            "type": "result", "session_id": "stub_api_error",
            "subtype": subtype, "is_error": true, "api_error_status": status,
            "stop_reason": "stop_sequence", "total_cost_usd": 0.001,
            "usage": {"input_tokens": 0, "output_tokens": 0}, "modelUsage": models,
        });
        let prompt = format!("test-api-error {result}");
        let InvokeOutcome::Accepted(_, mut handle) =
            adapter.invoke(&request_with(&prompt), name).await
        else {
            panic!("expected an accepted dispatch");
        };
        assert!(matches!(
            handle.next().await,
            Some(AttemptEvent::ProviderRequestId { .. })
        ));
        assert_eq!(
            handle.next().await,
            Some(AttemptEvent::FailedKnown {
                reason: "claude reported an error result".into(),
                usage: has_usage.then(|| NormalizedUsage {
                    input_tokens: Some(20),
                    output_tokens: Some(5),
                    cost: Some(json!(0.001)),
                    confidence: UsageConfidence::Exact,
                }),
            }),
            "{name}"
        );
        assert_eq!(handle.next().await, None);
    }
}

/// EOF with a clean exit but NO result event is a lost response: the stream ends
/// without a terminal event, and only a status lookup could prove the result.
#[tokio::test]
async fn lost_response_ends_the_stream_without_a_terminal_event() {
    let adapter = adapter_with_stub("lose");
    let InvokeOutcome::Accepted(_, mut handle) =
        adapter.invoke(&request_with("lose it"), "op_lose").await
    else {
        panic!("expected an accepted dispatch");
    };
    let first = handle.next().await;
    assert!(matches!(
        first,
        Some(AttemptEvent::ProviderRequestId { .. })
    ));
    assert_eq!(
        handle.next().await,
        None,
        "no terminal event after the lost response"
    );
}

/// A missing binary is a deterministic pre-dispatch refusal.
#[tokio::test]
async fn missing_binary_fails_before_dispatch() {
    let adapter = ClaudeCliAdapter::with_binary("/nonexistent/claude-binary");
    match adapter.invoke(&request_with("ok"), "op_missing").await {
        InvokeOutcome::FailedBeforeDispatch { reason, .. } => {
            assert!(reason.contains("failed to spawn"), "got: {reason}");
        }
        other => panic!("expected a pre-dispatch refusal, got {other:?}"),
    }
}

/// Cancellation kills the child and is reported `BestEffort` — the provider may or
/// may not stop; the boundary cannot claim `Confirmed`.
#[tokio::test]
async fn cancel_kills_the_child_and_reports_best_effort() {
    let adapter = adapter_with_stub("cancel");
    let InvokeOutcome::Accepted(_, mut handle) = adapter
        .invoke(&request_with("sleep please"), "op_sleep")
        .await
    else {
        panic!("expected an accepted dispatch");
    };
    assert!(matches!(
        handle.next().await,
        Some(AttemptEvent::ProviderRequestId { .. })
    ));

    assert_eq!(
        adapter.cancel("op_sleep").await,
        CancellationOutcome::BestEffort
    );

    // `SIGNOFF-REPAIR.10.1.4`: a child killed by a SIGNAL (here our own cancel)
    // says nothing about what the provider did, so the stream ends with NO
    // terminal event: the contract's `outcome_unknown`. ⛔ This test used to
    // assert a definitive `FailedKnown` here, encoding the defect it now guards.
    let rest = tokio::time::timeout(Duration::from_secs(5), async {
        let mut rest = Vec::new();
        while let Some(event) = handle.next().await {
            rest.push(event);
        }
        rest
    })
    .await
    .expect("the killed child must terminate promptly");
    assert!(
        rest.iter().all(|e| !matches!(
            e,
            AttemptEvent::FailedKnown { .. } | AttemptEvent::Completed { .. }
        )),
        "a cancelled attempt has no verdict, only an unknown outcome: {rest:?}"
    );
}

/// The real honesty leg: status lookup is Unsupported on this boundary.

#[tokio::test]
async fn normalize_usage_maps_claude_receipt_shapes() {
    let adapter = adapter_with_stub("usage");

    let exact = adapter.normalize_usage(&json!({
        "type": "result", "subtype": "success", "is_error": false,
        "usage": {
            "input_tokens": 100, "cache_read_input_tokens": 50,
            "cache_creation_input_tokens": 20, "output_tokens": 10,
            "cache_creation": { "ephemeral_5m_input_tokens": 20, "ephemeral_1h_input_tokens": 0 },
            "output_tokens_details": { "thinking_tokens": 3 }
        },
        "total_cost_usd": 0.0017, "duration_ms": 250, "num_turns": 1
    }));
    assert_eq!(
        exact.input_tokens,
        Some(170),
        "uncached, cache-read and cache-write input contribute once"
    );
    assert_eq!(
        exact.output_tokens,
        Some(10),
        "Anthropic's output_tokens already includes thinking tokens — no folding"
    );
    assert_eq!(exact.cost, Some(json!(0.0017)));
    assert_eq!(exact.confidence, UsageConfidence::Exact);

    // A receipt with no money reports cost None (unknown), never zero.
    let no_cost = adapter.normalize_usage(&json!({
        "usage": { "input_tokens": 5, "output_tokens": 6 }
    }));
    assert_eq!(no_cost.input_tokens, Some(5));
    assert_eq!(no_cost.cost, None);
    assert_eq!(no_cost.confidence, UsageConfidence::Exact);

    let unknown = adapter.normalize_usage(&json!({ "note": "no numbers" }));
    assert_eq!(unknown.input_tokens, None);
    assert_eq!(unknown.output_tokens, None);
    assert_eq!(unknown.cost, None);
    assert_eq!(unknown.confidence, UsageConfidence::Unknown);

    for (uncached, read, written) in [
        (json!(i64::MAX), json!(1), json!(0)),
        (json!(30), json!(-10), json!(0)),
        (json!(30), json!("50"), json!(0)),
        (json!(30), json!(20), Value::Null),
    ] {
        let invalid = adapter.normalize_usage(&json!({
            "usage": { "input_tokens": uncached, "cache_read_input_tokens": read,
                       "cache_creation_input_tokens": written, "output_tokens": 0 }
        }));
        assert_eq!(invalid.input_tokens, None);
        assert_eq!(invalid.output_tokens, Some(0));
    }
    let partial = adapter.normalize_usage(&json!({
        "usage": {"input_tokens": 40, "cache_read_input_tokens": 20}
    }));
    assert_eq!(partial.input_tokens, None);
    assert_eq!(partial.confidence, UsageConfidence::Unknown);

    let cache_details_only = adapter.normalize_usage(&json!({
        "usage": {"input_tokens": 40, "cache_creation": {"ephemeral_5m_input_tokens": 20}},
        "total_cost_usd": -0.02
    }));
    assert_eq!(cache_details_only.input_tokens, None);
    assert_eq!(cache_details_only.cost, None);
}
