//! The second REAL adapter (`PHASE-1.4.1`): the Claude-family CLI, supervised as a
//! subprocess on the narrowest supported machine interface — `claude -p
//! --output-format stream-json` (`ROADMAP.md` §11.6: "an official non-interactive
//! CLI JSON path"; the `.4.2` Codex mirror).
//!
//! # The machine interface (verified 2026-09-06 against claude 2.1.263, live)
//!
//! ```text
//! claude -p --output-format stream-json --restricted --tools '' --verbose -- <prompt>
//! ```
//!
//! prints a JSONL event stream on stdout (probe evidence on-volume in
//! `target/claude-probes/probe_verbose.jsonl`):
//!
//! ```text
//! {"type":"system","subtype":"init","session_id":"…","model":"…"}   → ProviderRequestId
//! {"type":"assistant","message":{"content":[{"type":"text","text":"…"},…]}}
//!                                                                   → OutputChunk per text block
//! {"type":"result","subtype":"success","is_error":false,"usage":{…},
//!  "total_cost_usd":0.030367,"duration_ms":…,"num_turns":…}         → Completed{usage,cost}
//! ```
//!
//! Facts pinned by three bounded live probes (two dispatches, one pre-dispatch
//! refusal):
//!
//! - `--verbose` is REQUIRED with `--output-format stream-json` — the CLI refuses
//!   the combination before any dispatch (`Error: When using --print,
//!   --output-format=stream-json requires --verbose`), so the flag is not optional.
//! - The prompt argument must follow a `--` separator: `--tools` is variadic and
//!   otherwise swallows the prompt.
//! - `--restricted` removes the code-running tools and WebFetch; `--tools ''`
//!   disables ALL tools — the boundary is content-only.
//! - `session_id` arrives FIRST (in `system/init`), so the provider handle is
//!   available before the first chunk (Codex reveals its id in the stream too).
//! - `total_cost_usd` supplies the harness's estimated cost when reported.
//!   Claude reports uncached input, cache reads and cache writes separately.
//!   Its `output_tokens` already includes thinking tokens.
//!
//! # What is honestly unsupported
//!
//! - **Status lookup**: `--resume <session-id>` CONTINUES a session; it is not a
//!   query of a past attempt's outcome. [`ClaudeCliAdapter::query_status`] returns
//!   [`StatusLookupOutcome::Unsupported`] — a lost response stays `outcome_unknown`.
//! - **Provider idempotency keys**: the CLI exposes none → `provider_idempotency: false`.
//! - **Cancellation**: killing the subprocess is `BestEffort` — the provider may or
//!   may not stop; `Confirmed` would need provider proof this boundary cannot obtain.
//!
//! # Content safety
//!
//! The run payload's `prompt` travels as the USER prompt argument (after `--`) —
//! never as system config or policy. Everything in it is untrusted content
//! (`§16.6`); the harness's own instructions live in the user's Claude
//! configuration, not in ours. The adapter holds no credentials: Claude uses its
//! ambient user login (`§16.5`).

use std::collections::VecDeque;
use std::ffi::OsString;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde_json::Value;
use tokio::io::BufReader;
use tokio::process::{Child, ChildStdout, Command};
use tokio::sync::Mutex;

use crate::contract::{
    Adapter, AdapterCapabilities, AttemptEvent, AttemptStream, CancellationOutcome,
    CancellationStrength, DispatchAck, InvokeOutcome, NormalizedUsage, PolicyInjectionMode,
    RunRequest, StatusLookupOutcome, UsageConfidence,
};

/// The `claude -p` flags this adapter always passes (machine interface, no session
/// persistence, no tools, restricted mode; `--verbose` is REQUIRED by the CLI with
/// `stream-json`). The prompt follows the `--` separator — `--tools` is variadic and
/// would otherwise swallow it.
const EXEC_ARGS: &[&str] = &[
    "-p",
    "--output-format",
    "stream-json",
    "--restricted",
    "--tools",
    "",
    "--verbose",
    "--",
];

/// The second real harness adapter: supervises `claude -p --output-format
/// stream-json` as a child process.
pub struct ClaudeCliAdapter {
    binary: OsString,
    capabilities: AdapterCapabilities,
    /// One child per operation, so `cancel` can reach it while the handle streams.
    ///
    /// ⚠️ Shared with each handle, which removes its own entry when dropped
    /// (`SIGNOFF-REPAIR.10.1.3`): the map used to keep every child for the
    /// adapter's lifetime, so `kill_on_drop` never fired.
    children: crate::subprocess::Children,
}

impl Default for ClaudeCliAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ClaudeCliAdapter {
    /// The adapter for the `claude` binary on PATH.
    pub fn new() -> Self {
        Self::with_binary("claude")
    }

    /// The same adapter pointed at a specific binary (tests use a stub script here —
    /// the supervision mechanics are identical, only the provider is fake).
    pub fn with_binary(binary: impl Into<OsString>) -> Self {
        Self {
            binary: binary.into(),
            capabilities: AdapterCapabilities {
                streaming: true,
                cancellation: CancellationStrength::BestEffort,
                provider_idempotency: false,
                status_lookup: false,
                tool_support: false,
                policy_injection: PolicyInjectionMode::None,
            },
            children: crate::subprocess::Children::default(),
        }
    }

    /// The run payload → user prompt: a `"prompt"` string when present, otherwise the
    /// payload's JSON text. Always USER content, never instructions (`§16.6`).
    fn prompt_for(payload: &Value) -> String {
        match payload.get("prompt") {
            Some(Value::String(s)) => s.clone(),
            _ => payload.to_string(),
        }
    }
}

impl Adapter for ClaudeCliAdapter {
    fn capabilities(&self) -> AdapterCapabilities {
        self.capabilities
    }

    async fn invoke(&self, request: &RunRequest, operation_id: &str) -> InvokeOutcome {
        let prompt = Self::prompt_for(&request.payload);
        let mut child = match Command::new(&self.binary)
            .args(EXEC_ARGS)
            .arg(&prompt)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                // The binary is missing or unspawnable: a deterministic refusal
                // BEFORE any dispatch.
                return InvokeOutcome::FailedBeforeDispatch {
                    reason: format!("failed to spawn `{}`: {e}", self.binary.to_string_lossy()),
                    usage: None,
                };
            }
        };

        let stdout = child.stdout.take().expect("piped stdout");
        let stderr = child.stderr.take().expect("piped stderr");
        let child = Arc::new(Mutex::new(child));
        self.children
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(operation_id.to_string(), Arc::clone(&child));

        let (stderr_buffer, stderr_drain) = crate::subprocess::drain_stderr(stderr);

        InvokeOutcome::Accepted(
            DispatchAck {
                // Claude reveals its session id in the stream's first event (system/init),
                // not in the ack — the handle surfaces it as `ProviderRequestId`.
                provider_request_id: None,
            },
            crate::contract::AttemptHandle::new(Box::new(ClaudeHandle {
                lines: BufReader::new(stdout),
                child,
                children: Arc::clone(&self.children),
                operation_id: operation_id.to_string(),
                stderr: stderr_buffer,
                stderr_drain,
                pending_chunks: VecDeque::new(),
                finished: false,
            })),
        )
    }

    async fn cancel(&self, operation_id: &str) -> CancellationOutcome {
        let child = {
            let children = self
                .children
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match children.get(operation_id) {
                Some(child) => Arc::clone(child),
                None => return CancellationOutcome::BestEffort,
            }
        };
        // Killing the subprocess is best-effort: the provider may or may not stop.
        // `Confirmed` would need provider proof this boundary cannot obtain.
        let _ = child.lock().await.start_kill();
        CancellationOutcome::BestEffort
    }

    async fn query_status(&self, _operation_id: &str) -> StatusLookupOutcome {
        // `claude --resume <session-id>` CONTINUES a session; it is not a status query
        // for a past attempt. Honest Unsupported — the caller's only safe exit from
        // ambiguity is proof it cannot obtain, or adjudication.
        StatusLookupOutcome::Unsupported
    }

    fn normalize_usage(&self, raw_receipt: &Value) -> NormalizedUsage {
        normalize_result_usage(raw_receipt)
    }
}

fn normalize_result_usage(raw_receipt: &Value) -> NormalizedUsage {
    // The result carries token counts under `usage` and the harness's
    // estimated cost under `total_cost_usd`.
    let usage = raw_receipt.get("usage");
    let count = |value: &Value| value.as_i64().filter(|count| *count >= 0);
    let input_tokens = usage.and_then(|usage| {
        let uncached = count(usage.get("input_tokens")?)?;
        match (
            usage.get("cache_read_input_tokens"),
            usage.get("cache_creation_input_tokens"),
        ) {
            (Some(read), Some(written)) => uncached
                .checked_add(count(read)?)?
                .checked_add(count(written)?),
            // Older receipts carry only the reported input counter.
            (None, None) if usage.get("cache_creation").is_none_or(Value::is_null) => {
                Some(uncached)
            }
            _ => None,
        }
    });
    let output_tokens = usage
        .and_then(|usage| usage.get("output_tokens"))
        .and_then(count);
    let confidence = if input_tokens.is_some() || output_tokens.is_some() {
        UsageConfidence::Exact
    } else {
        UsageConfidence::Unknown
    };
    NormalizedUsage {
        input_tokens,
        output_tokens,
        cost: reported_cost(raw_receipt),
        confidence,
    }
}

fn reported_cost(result: &Value) -> Option<Value> {
    result
        .get("total_cost_usd")
        .filter(|value| value.as_f64().is_some_and(|usd| usd >= 0.0))
        .cloned()
}

/// A dimension needs valid counts from every per-model row before settlement.
fn per_model_usage(result: &Value) -> Option<NormalizedUsage> {
    let models = result.get("modelUsage")?.as_object()?;
    let sum_tokens = |keys: &[&str]| {
        models.values().try_fold(0i64, |total, model| {
            keys.iter().try_fold(total, |subtotal, key| {
                let count = model.get(*key)?.as_i64().filter(|count| *count >= 0)?;
                subtotal.checked_add(count)
            })
        })
    };
    Some(NormalizedUsage {
        input_tokens: sum_tokens(&[
            "inputTokens",
            "cacheReadInputTokens",
            "cacheCreationInputTokens",
        ]),
        output_tokens: sum_tokens(&["outputTokens"]),
        cost: reported_cost(result),
        confidence: UsageConfidence::Exact,
    })
}

/// Keep measured work when the terminal subtype provides a complete source.
/// A zeroed result leaves the original reservation in force.
fn known_failure_usage(result: &Value, refused: bool) -> Option<NormalizedUsage> {
    let usage = match result.get("subtype").and_then(Value::as_str) {
        Some("error_max_budget_usd") => per_model_usage(result)?,
        // Stock Claude marks a definitively rejected HTTP request with an
        // explicit status even when the result's subtype is "success".
        Some("success")
            if !refused && result.get("api_error_status").and_then(Value::as_u64) == Some(400) =>
        {
            per_model_usage(result)?
        }
        Some("success" | "error_during_execution") if refused => normalize_result_usage(result),
        _ => return None,
    };
    let measured = [usage.input_tokens, usage.output_tokens]
        .into_iter()
        .flatten()
        .any(|count| count > 0);
    measured.then_some(usage)
}

/// The stream over one Claude child: JSONL events mapped to the contract, then the
/// exit status as the terminal verdict.
struct ClaudeHandle {
    lines: BufReader<ChildStdout>,
    child: Arc<Mutex<Child>>,
    /// The adapter's map and this attempt's key in it, so dropping the handle
    /// releases the child (`SIGNOFF-REPAIR.10.1.3`).
    children: crate::subprocess::Children,
    operation_id: String,
    /// The LAST bytes of the child's stderr (`crate::subprocess::drain_stderr`).
    stderr: Arc<Mutex<Vec<u8>>>,
    stderr_drain: tokio::task::JoinHandle<()>,
    /// Text blocks of an `assistant` message not yet streamed (one chunk per block;
    /// thinking blocks never enter here — the reply is the text).
    pending_chunks: VecDeque<String>,
    finished: bool,
}

impl Drop for ClaudeHandle {
    fn drop(&mut self) {
        crate::subprocess::release(&self.children, &self.operation_id, &self.child);
    }
}

impl AttemptStream for ClaudeHandle {
    fn next(&mut self) -> Pin<Box<dyn Future<Output = Option<AttemptEvent>> + Send + '_>> {
        Box::pin(self.next_event())
    }
}

impl ClaudeHandle {
    async fn next_event(&mut self) -> Option<AttemptEvent> {
        if self.finished {
            return None;
        }
        if let Some(chunk) = self.pending_chunks.pop_front() {
            return Some(AttemptEvent::OutputChunk { chunk });
        }
        loop {
            // `SIGNOFF-REPAIR.10.1.2`: at most `MAX_LINE_BYTES` of a line is ever
            // held; `read_line` held the whole line before anything was checked.
            match crate::subprocess::read_line_bounded(
                &mut self.lines,
                crate::subprocess::MAX_LINE_BYTES,
            )
            .await
            {
                Ok(crate::subprocess::Line::Eof) => {
                    // EOF: the child is done — the exit status is the terminal verdict.
                    // AWAIT the stderr drain first (bounded): the task may not have
                    // consumed the pipe's tail yet, and racing it leaves the reason
                    // EMPTY (the PHASE-1-MAINT-2 defect, fixed in both mirrors). The
                    // bound guards against a grandchild that inherited stderr keeping
                    // the pipe open.
                    // `SIGNOFF-REPAIR.10.1.3`: the drain, then the child, both
                    // bounded, and the child reaped; the wait used to be unbounded.
                    let status =
                        crate::subprocess::settle(&self.child, &mut self.stderr_drain).await;
                    // `SIGNOFF-REPAIR.10.1.2`: cut on a character boundary; the
                    // byte slice this replaced panicked inside a multi-byte one.
                    let stderr_tail = crate::subprocess::stderr_tail(&self.stderr.lock().await);
                    self.finished = true;
                    return match status {
                        Some(s) if s.success() => None, // no result seen: lost response
                        // `SIGNOFF-REPAIR.10.1.4`: an exit by SIGNAL is not a
                        // provider verdict. Our own `cancel` is a SIGKILL, and an
                        // external kill, an out-of-memory kill or a crash says just
                        // as little about what the provider did, so the stream ends
                        // with no terminal event: the contract's `outcome_unknown`.
                        // Only an exit CODE is the CLI reporting a failure.
                        Some(s) if s.code().is_none() => None,
                        Some(s) => Some(AttemptEvent::FailedKnown {
                            reason: format!(
                                "claude exited with {s}; stderr tail: {}",
                                stderr_tail.trim()
                            ),
                            usage: None,
                        }),
                        // An exit status that could not be read is evidence of
                        // nothing either (`SIGNOFF-REPAIR.10.1.4`).
                        None => None,
                    };
                }
                // A line that is not UTF-8 cannot be a JSONL event, and is
                // skipped as a human or status line is.
                Ok(crate::subprocess::Line::NotUtf8) => continue,
                Ok(crate::subprocess::Line::TooLong) => {
                    // ⛔ A definitive failure naming the bound, as the supervisor
                    // treats output over ITS bound: never a silently shortened
                    // result, and never a line held whole to find out.
                    let _ = self.child.lock().await.start_kill();
                    let _ = crate::subprocess::settle(&self.child, &mut self.stderr_drain).await;
                    self.finished = true;
                    return Some(AttemptEvent::FailedKnown {
                        reason: format!(
                            "a claude event line exceeded the {}-byte bound; the child was stopped",
                            crate::subprocess::MAX_LINE_BYTES
                        ),
                        usage: None,
                    });
                }
                Ok(crate::subprocess::Line::Text(line)) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let Ok(event) = serde_json::from_str::<Value>(trimmed) else {
                        continue; // human/status lines are not events; never parse them
                    };
                    match event.get("type").and_then(|t| t.as_str()) {
                        Some("system") => {
                            // system/init arrives first and carries the session id —
                            // the proof handle an operator would adjudicate with.
                            if let Some(id) = event.get("session_id").and_then(|v| v.as_str()) {
                                return Some(AttemptEvent::ProviderRequestId {
                                    request_id: id.to_string(),
                                });
                            }
                        }
                        Some("assistant") => {
                            // One chunk per TEXT block; thinking blocks are the model's
                            // internal reasoning, not the reply — skipped, never parsed.
                            if let Some(content) =
                                event.pointer("/message/content").and_then(|c| c.as_array())
                            {
                                let mut first: Option<String> = None;
                                for block in content {
                                    if block.get("type").and_then(|t| t.as_str()) != Some("text") {
                                        continue;
                                    }
                                    let Some(text) = block.get("text").and_then(|t| t.as_str())
                                    else {
                                        continue;
                                    };
                                    let text = text.to_string();
                                    if first.is_none() {
                                        first = Some(text);
                                    } else {
                                        self.pending_chunks.push_back(text);
                                    }
                                }
                                if let Some(chunk) = first {
                                    return Some(AttemptEvent::OutputChunk { chunk });
                                }
                            }
                        }
                        Some("result") => {
                            // `SIGNOFF-REPAIR.10.1.3`: the result ENDS the attempt,
                            // whichever way it went, so the child is settled before
                            // either verdict is reported.
                            let _ = crate::subprocess::settle(&self.child, &mut self.stderr_drain)
                                .await;
                            self.finished = true;
                            if event.get("stop_reason").and_then(Value::as_str) == Some("refusal") {
                                return Some(AttemptEvent::FailedKnown {
                                    reason: "Claude stopped because the model refused to continue."
                                        .into(),
                                    usage: known_failure_usage(&event, true),
                                });
                            }
                            if event.get("is_error").and_then(|v| v.as_bool()) == Some(true) {
                                // The provider TOLD us it failed: a definitive failure,
                                // with the provider's own message as the reason.
                                let reason = event
                                    .get("result")
                                    .and_then(|r| r.as_str())
                                    .unwrap_or("claude reported an error result");
                                return Some(AttemptEvent::FailedKnown {
                                    reason: reason.to_string(),
                                    usage: known_failure_usage(&event, false),
                                });
                            }
                            // The full result event is the receipt: usage under `usage`,
                            // money under `total_cost_usd`.
                            return Some(AttemptEvent::Completed { usage: Some(event) });
                        }
                        _ => continue,
                    }
                }
                Err(_) => return None,
            }
        }
    }
}
