//! One native original producer/cleanup/accounting chain, synthetic TLS only.
use super::*;
use reasonbraid_core::UtcTimestamp;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use reasonbraid_node::{HostBudgetLimits, HostCallEvent, HostFixtureConfig, HostTurnOutcome};

pub(super) struct TlsFixture {
    child: Option<Child>,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    // Drop joins the actual child before fields (including this guard) drop.
    // -B suppresses writes but still reads timestamp-valid adjacent bytecode.
    lookup: Fixture,
}
impl TlsFixture {
    pub(super) fn start(relative: &str, mode: &str) -> Self {
        let root = reasonbraid_core::repository_root().unwrap();
        let lookup = Fixture::create("tls-fixture-python-lookup", "empty").unwrap();
        let mut child = Command::new("python3")
            .args(["-I", "-B", "-S", "-X"])
            .arg(format!("pycache_prefix={}", lookup.path().display()))
            .args(["scripts/tests/host_turn_tls_fixture.py", relative, mode])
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
            lookup,
        }
    }
    pub(super) fn read(&mut self) -> Value {
        let mut line = String::new();
        assert!(
            self.output.read_line(&mut line).unwrap() > 0,
            "owned TLS fixture must reply"
        );
        serde_json::from_str(&line).unwrap()
    }
    pub(super) fn arm(&mut self) {
        let input = self.input.as_mut().expect("original fixture input held");
        input.write_all(b"A").unwrap();
        input.flush().unwrap();
    }
    pub(super) fn finish(&mut self) -> Value {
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

#[test]
#[ignore = "native Python and installed public TLS tools; owned synthetic listener only, no VM/provider request"]
fn bound_host_tls_fixture_owns_fresh_lookup_through_finish_and_drop() {
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    fn assert_lookup(path: &std::path::Path) {
        let root = reasonbraid_core::repository_root().unwrap();
        assert!(path.starts_with(&root));
        let metadata = std::fs::symlink_metadata(path).unwrap();
        assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
        assert_eq!(metadata.uid(), rustix::process::geteuid().as_raw());
        assert_eq!(metadata.dev(), std::fs::metadata(root).unwrap().dev());
        assert_eq!(std::fs::read_dir(path).unwrap().count(), 0);
    }

    let root = reasonbraid_core::repository_root().unwrap();
    let mut lookups = Vec::new();
    for finish in [true, false] {
        let fixture = Fixture::create("tls-fixture-controls", "lookup").unwrap();
        host_process::native_inputs(&fixture, None);
        let relative = fixture
            .path()
            .strip_prefix(&root)
            .unwrap()
            .to_str()
            .unwrap();
        let mut tls = TlsFixture::start(relative, "positive");
        let lookup = tls.lookup.path().to_path_buf();
        assert_lookup(&lookup);
        assert!(!lookups.contains(&lookup));
        let ready = tls.read();
        assert_eq!(ready["phase"], "ready", "fixture startup: {ready}");
        let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
        assert_lookup(&lookup);
        if finish {
            let stopped = tls.finish();
            assert_eq!(stopped["phase"], "stopped");
            assert_eq!(stopped["state"]["threads_consumed"], true);
            assert_eq!(stopped["state"]["requests"], json!([]));
            assert!(tls.child.is_none() && tls.input.is_none());
            assert!(tls.wait().unwrap().is_none(), "actual child consumed once");
            assert_lookup(&lookup);
        }
        drop(tls);
        assert!(
            !lookup.exists(),
            "lookup removed only after owned child join"
        );
        let endpoint = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        assert_eq!(
            TcpStream::connect_timeout(&endpoint, Duration::from_secs(1))
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::ConnectionRefused,
            "actual listener closed after fixture finish/Drop"
        );
        lookups.push(lookup);
    }
    println!("two distinct private empty TLS fixture lookups held through actual finish/Drop; exact child/listener and lookup cleanup consumed; no VM/POST");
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
    let mut tls = TlsFixture::start(relative, "positive");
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
    assert_eq!(
        stub.events()[0].channel_version,
        HOST_TERMINAL_REPORT_VERSION
    );
    assert_eq!(stub.events()[0].payload, receipt.event().payload);
    assert_eq!(receipt.event().payload["usage"]["calls"], 1);
    println!("actual original Node/fixed-worker/TLS1.3/completion/reap/fact/terminal8/local-once/stub delivery consumed; synthetic endpoint only");
}

#[tokio::test]
#[ignore = "native calibrated macOS arm64 fixed worker; cancellation after an owned TLS POST, no real provider"]
async fn bound_host_turn_actual_post_grant_cancel_retains_unknown_root() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) =
        host_calls::active_with_limits(&stub, "original-cancel", limits(2, 8192, 32768)).await;
    host_process::native_inputs(&fixture, None);
    let root = reasonbraid_core::repository_root().unwrap();
    let relative = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let mut tls = TlsFixture::start(relative, "held");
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
    let attempt = turn.scope().attempt_id.clone();
    let pending = turn.reserve_call(limits(1, 4096, 16384)).await.unwrap();
    let id = pending.hold().call_id.clone();
    let mut worker = pending
        .prepare_control()
        .unwrap()
        .prepare_fixture(config)
        .unwrap()
        .launch(Instant::now() + Duration::from_secs(5))
        .unwrap();
    worker.receive_ready().unwrap();
    worker
        .grant(Instant::now() + Duration::from_secs(1))
        .await
        .unwrap();
    assert_eq!(tls.read()["phase"], "post_arrived");
    // The independent fixture has received the actual request and is withholding
    // its response. Close/reap this exact original parent before releasing it.
    let mut stopped = worker.finish().unwrap();
    assert!(stopped.exit_status().is_some());
    assert!(stopped.completion().is_none());
    let observed = tls.finish();
    assert_eq!(observed["phase"], "stopped");
    let state = &observed["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    assert_eq!(state["response_hold_observed"], true);
    assert_eq!(state["response_hold_released"], true);
    assert_eq!(state["response_hold_timed_out"], false);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["tls"], "TLSv1.3");
    assert_eq!(requests[0]["body_matches"], true);
    assert_eq!(requests[0]["authorization_matches"], true);
    assert_eq!(requests[0]["credential_in_body"], false);
    let fact = stopped.resolve().await.unwrap().clone();
    assert!(matches!(fact.event, HostCallEvent::OutcomeUnknown { .. }));
    assert_eq!(stopped.resolve().await.unwrap().sequence, fact.sequence);
    let facts = node.journal().host_call_facts(&id).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert_eq!(facts[0].event, HostCallEvent::Dispatch);
    drop(stopped);
    let mut uncertain = turn
        .prepare_uncertainty(
            "original parent closed after actual POST with no known completion".into(),
        )
        .unwrap();
    uncertain.record().await.unwrap();
    uncertain.record().await.unwrap();
    assert_eq!(
        node.journal()
            .attempt_summary(&attempt)
            .await
            .unwrap()
            .status,
        "outcome_unknown"
    );
    assert!(node
        .journal()
        .host_budget_closure(&scope)
        .await
        .unwrap()
        .is_some());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let recovery = node.journal().recover(UtcTimestamp::now()).await.unwrap();
    assert!(recovery.safe_to_redeliver.is_empty());
    assert_eq!(recovery.now_ambiguous.len(), 1);
    drop(uncertain);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(stub.events().is_empty());
    println!("actual original TLS POST observed before parent cancellation; direct worker/helper/server consumed, call/outer unknown and full root retained, no result or refund; process-tree/restart qualification separate");
}
