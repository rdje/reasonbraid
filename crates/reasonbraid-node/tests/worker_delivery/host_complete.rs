//! One native original producer/cleanup/accounting chain, synthetic TLS only.
use super::*;
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use reasonbraid_node::{HostBudgetLimits, HostCallEvent, HostFixtureConfig, HostTurnOutcome};

struct TlsFixture {
    child: Option<Child>,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}
impl TlsFixture {
    fn start(relative: &str) -> Self {
        let root = reasonbraid_core::repository_root().unwrap();
        let mut child = Command::new("python3")
            .args([
                "-I",
                "-B",
                "-S",
                "scripts/tests/host_turn_tls_fixture.py",
                relative,
            ])
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child: Some(child),
            input,
            output,
        }
    }
    fn read(&mut self) -> Value {
        let mut line = String::new();
        assert!(
            self.output.read_line(&mut line).unwrap() > 0,
            "owned TLS fixture must reply"
        );
        serde_json::from_str(&line).unwrap()
    }
    fn finish(&mut self) -> Value {
        drop(self.input.take());
        let result = self.read();
        assert!(self.wait().unwrap().unwrap().success());
        result
    }
    fn wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        let Some(mut child) = self.child.take() else {
            return Ok(None);
        };
        loop {
            match child.wait() {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                result => return result.map(Some),
            }
        }
    }
}
impl Drop for TlsFixture {
    fn drop(&mut self) {
        drop(self.input.take());
        // Take the exact owner once. An unrecoverable wait error is never retried
        // by Drop, and a successful finish cannot wait a second time.
        let _ = self.wait();
    }
}
fn limits(calls: u64, request: u64, response: u64) -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(calls),
            input_tokens: Some(10 * calls),
            output_tokens: Some(10 * calls),
            wall_clock_seconds: Some(if calls == 1 { 10 } else { 30 }),
        },
        request,
        response,
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "native calibrated macOS arm64 fixed worker and installed public TLS tools; owned synthetic endpoint only"]
async fn bound_host_turn_actual_fixed_tls_completion_through_original_terminal() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) =
        host_calls::active_with_limits(&stub, "original-complete", limits(2, 8192, 32768)).await;
    let request_bytes = host_process::native_inputs(&fixture, None);
    let root = reasonbraid_core::repository_root().unwrap();
    let relative = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let mut tls = TlsFixture::start(relative);
    let ready = tls.read();
    assert_eq!(
        ready["phase"], "ready",
        "sanitized fixture startup: {ready}"
    );
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let config = HostFixtureConfig::new(
        &format!("{relative}/provider.json"),
        &format!("{relative}/attempts/worker"),
        port,
        5000,
    )
    .unwrap();
    let scope = turn.scope().scope_id.clone();
    let operation = turn.scope().binding["operation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let pending = turn.reserve_call(limits(1, 4096, 16384)).await.unwrap();
    let id = pending.hold().call_id.clone();
    let mut worker = pending
        .prepare_control()
        .unwrap()
        .prepare_fixture(config)
        .unwrap()
        .launch(Instant::now() + Duration::from_secs(5))
        .unwrap();
    assert_eq!(
        worker.receive_ready().unwrap().request_bytes(),
        request_bytes as u64
    );
    worker
        .grant(Instant::now() + Duration::from_secs(1))
        .await
        .unwrap();
    let completed = worker
        .receive_completion(Instant::now() + Duration::from_secs(5))
        .unwrap();
    assert_eq!(completed.calls(), 1);
    assert_eq!(completed.input_tokens(), Some(1));
    assert_eq!(completed.output_tokens(), Some(1));
    let mut stopped = worker.finish().unwrap();
    assert!(stopped.exit_status().is_some(), "exact direct child reaped");
    assert!(matches!(
        stopped.resolve().await.unwrap().event,
        HostCallEvent::Completed { .. }
    ));
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    drop(stopped);
    let observed = tls.finish();
    assert_eq!(observed["phase"], "stopped");
    let state = &observed["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    assert_eq!(state["post_http_disconnects"], 0);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["method"], "POST");
    assert_eq!(requests[0]["tls"], "TLSv1.3");
    for key in [
        "path_matches",
        "host_matches",
        "body_matches",
        "content_type_matches",
        "authorization_matches",
    ] {
        assert_eq!(requests[0][key], true, "actual TLS request {key}");
    }
    assert_eq!(requests[0]["credential_in_body"], false);
    let facts = node.journal().host_call_facts(&id).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert_eq!(facts[0].event, HostCallEvent::Dispatch);
    let mut finishing = turn
        .prepare_finish(HostTurnOutcome::Completed {
            content: "trusted synthetic outer completion after owned cleanup".into(),
        })
        .unwrap();
    let receipt = finishing.finish().await.unwrap().clone();
    assert_eq!(receipt.scope_id(), scope);
    assert_eq!(receipt.measured().calls, Some(1));
    assert_eq!(receipt.measured().input_tokens, Some(1));
    assert_eq!(receipt.measured().output_tokens, Some(1));
    assert_eq!(local.consumed().await, receipt.charge());
    finishing.finish().await.unwrap();
    assert_eq!(local.consumed().await, receipt.charge());
    node.deliver_journaled_event(
        &operation,
        &receipt.event().event_id,
        &receipt.event().payload,
    )
    .await
    .unwrap();
    assert_eq!(stub.events().len(), 1);
    assert_eq!(stub.events()[0].channel_version, 8);
    assert_eq!(stub.events()[0].payload, receipt.event().payload);
    assert_eq!(receipt.event().payload["usage"]["calls"], 1);
    println!("actual original Node/fixed-worker/TLS1.3/completion/reap/fact/terminal8/local-once/stub delivery consumed; synthetic endpoint only");
}
