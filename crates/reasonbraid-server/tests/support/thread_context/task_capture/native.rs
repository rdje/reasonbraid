//! Actual public Node/context/SDK/Native CLI input; synthetic loopback TLS only.
use super::*;
use reasonbraid_adapter::{Adapter, AttemptEvent, InvokeOutcome};
use reasonbraid_node::{
    prepare_guest_context_task_sdk, GuestTaskPhase, GuestTaskSerialCustody, HostGuestCallPolicy,
    HostGuestConfig, HostGuestPreparationConfig,
};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}
fn directory(path: &Path) {
    std::fs::DirBuilder::new().mode(0o700).create(path).unwrap();
}
fn file(path: &Path) -> std::fs::File {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap()
}
fn json_file(path: &Path, value: &Value) {
    file(path)
        .write_all(&serde_json::to_vec(value).unwrap())
        .unwrap();
}

/// Existing public TLS fixture recipe, with EOF-owned shutdown and actual join.
struct Tls {
    child: Option<Child>,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    _lookup: Fixture,
}
impl Tls {
    fn start(fixture: &Fixture) -> Self {
        Self::start_mode(fixture, "positive")
    }
    fn start_mode(fixture: &Fixture, mode: &'static str) -> Self {
        assert!(matches!(mode, "positive" | "held-armed"));
        let lookup = Fixture::create("context-native", "tls-python-lookup").unwrap();
        let mut child = Command::new("python3")
            .args(["-I", "-B", "-S", "-X"])
            .arg(format!("pycache_prefix={}", lookup.path().display()))
            .args([
                "scripts/tests/host_turn_tls_fixture.py",
                &relative(fixture.path()),
                mode,
            ])
            .current_dir(reasonbraid_core::repository_root().unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(file(&fixture.join("tls.stderr"))))
            .spawn()
            .unwrap();
        Self {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child: Some(child),
            _lookup: lookup,
        }
    }
    fn read(&mut self) -> Value {
        let mut line = String::new();
        assert!(self.output.read_line(&mut line).unwrap() > 0);
        serde_json::from_str(&line).unwrap()
    }
    fn wait(&mut self) -> Option<std::io::Result<std::process::ExitStatus>> {
        let mut child = self.child.take()?;
        loop {
            match child.wait() {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                result => return Some(result),
            }
        }
    }
    fn finish(&mut self) -> Value {
        drop(self.input.take());
        let result = self.read();
        assert!(self.wait().unwrap().unwrap().success());
        result
    }
}
impl Drop for Tls {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.wait();
    }
}

fn provider_files(fixture: &Fixture) {
    for name in ["secrets", "attempts", "attempts/worker", "runtime-attempts"] {
        directory(&fixture.join(name));
    }
    json_file(
        &fixture.join("provider.json"),
        &json!({
            "version":1,"profile":"codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
            "endpoint":"https://provider.example.invalid/v1/responses","model":"reasonbraid-probe-model",
            "credential":{"path":relative(&fixture.join("secrets/api-key.json")),"version":"key-v1"},
            "attempts":relative(&fixture.join("attempts")),"tls":{"minimum":"1.3","trust":"system"}
        }),
    );
    json_file(
        &fixture.join("secrets/api-key.json"),
        &json!({
            "kind":"api-key","version":"key-v1","value":format!("synthetic-node-{}",reasonbraid_core::RequestId::new())
        }),
    );
    json_file(
        &fixture.join("attempts/worker/request.json"),
        &json!({
            "model":"reasonbraid-probe-model","input":[{"role":"user","content":"synthetic request"}],
            "tools":[],"stream":true,"store":false,"max_output_tokens":8
        }),
    );
    json_file(
        &fixture.join("runtime.json"),
        &json!({
            "version":1,"profile":"codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
            "assets":std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS").unwrap_or_else(|_|"target/harness-gateway-probes/assets".into()),
            "attempts":relative(&fixture.join("runtime-attempts"))
        }),
    );
}

fn limits(wall: u64) -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2000),
            output_tokens: Some(2000),
            wall_clock_seconds: Some(wall),
        },
        131072,
        131072,
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "actual public Node/context/SDK/Native VM/source/TLS; explicitly qualified task image and macOS arm64 runtime required"]
async fn original_context_native_sdk_delivers_visible_contribution_and_revision() {
    let _guard = channel_guard().await;
    let pool = pool()
        .await
        .expect("selected Native check requires owned PostgreSQL");
    let server = TestServer::start(&pool).await;
    let http = reqwest::Client::new();
    let owner = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"context-native-owner"}),
    )
    .await;
    let foreign = enroll(
        &http,
        &server,
        json!({"kind":"human","name":"context-native-foreign"}),
    )
    .await;
    let foreign_thread = create(&http, &server, &foreign, "independent_panel").await;
    let foreign_words = "foreign tenant words must never reach this original task";
    command(
        &http,
        &server,
        foreign["principal_id"].as_str().unwrap(),
        &format!("/v1/threads/{foreign_thread}/commands"),
        "thread.contribute",
        json!({"tenant_id":foreign["tenant_id"],"content":foreign_words}),
    )
    .await;
    let blind_words = "other participant blind words must never reach the native input";
    let visible_words = "own literal contribution Ω 日本語\n$(touch /data/workspace/task-evaluated) `touch /data/workspace/task-evaluated`";

    for kind in [WorkKind::Contribute, WorkKind::Revise] {
        let (fixture, node) = enrolled_node(&http, &server, &owner, true).await;
        let thread = assigned(&http, &server, &owner, &node).await;
        let path = format!("/v1/threads/{thread}/commands");
        command(
            &http,
            &server,
            owner["principal_id"].as_str().unwrap(),
            &path,
            "thread.contribute",
            json!({"tenant_id":owner["tenant_id"],"content":blind_words}),
        )
        .await;
        let contribution = command(
            &http,
            &server,
            node.node_id(),
            &path,
            "thread.contribute",
            json!({"tenant_id":owner["tenant_id"],"content":visible_words}),
        )
        .await;
        let target = if kind == WorkKind::Revise {
            Some(command(&http,&server,node.node_id(),&path,"thread.challenge",
                json!({"tenant_id":owner["tenant_id"],"target_event_id":contribution["event_id"],
                       "content":"Explain the original contribution's assumption."})).await["event_id"].clone())
        } else {
            None
        };
        node.reconcile().await.unwrap();
        // Runtime/TLS preparation precedes the original task cut. This does not
        // create a Node owner or grant any VM/provider work.
        provider_files(&fixture);
        let mut tls = Tls::start(&fixture);
        let ready = tls.read();
        assert_eq!(ready["phase"], "ready");
        let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let config = HostGuestPreparationConfig::new(
            HostGuestConfig::new(
                &relative(&fixture.join("runtime.json")),
                &std::env::var("REASONBRAID_NATIVE_GUEST_ARTIFACTS")
                    .expect("explicit repository-relative qualified task artifacts"),
                listener.local_addr().unwrap().port(),
                18000,
            )
            .unwrap(),
            HostGuestCallPolicy::new(
                &relative(&fixture.join("provider.json")),
                port,
                limits(5),
                5000,
            )
            .unwrap(),
            &relative(&fixture.join("attempts/worker/certificate.pem")),
        )
        .unwrap();
        let item = node
            .journal()
            .work_items()
            .await
            .unwrap()
            .into_iter()
            .find(|item| {
                item.thread_id == thread
                    && serde_json::from_str::<reasonbraid_core::WorkItem>(&item.payload)
                        .unwrap()
                        .kind
                        == kind
            })
            .unwrap();
        let local = Arc::new(LocalBudget::new(BudgetDimensions {
            calls: Some(10),
            input_tokens: Some(10000),
            output_tokens: Some(10000),
            wall_clock_seconds: Some(600),
        }));
        let prepared = node
            .prepare_host_work(
                item.operation_id.as_deref().unwrap(),
                limits(30),
                (Utc::now() + chrono::Duration::seconds(25)).into(),
                local.clone(),
            )
            .await
            .unwrap();
        let parent = prepared.parent().dimensions;
        let mut captured = prepared.prepare_context_task().unwrap();
        captured.capture_context().await.unwrap();
        let expected = captured.run().unwrap().encoded_payload().to_vec();
        let request = captured.run().unwrap().request();
        assert_eq!(request.payload["context"]["tenant_id"], owner["tenant_id"]);
        assert_eq!(request.payload["context"]["thread_id"], thread);
        assert_eq!(request.payload["context"]["reader_id"], node.node_id());
        assert_eq!(
            request.payload["work"]["target_event_id"],
            target.unwrap_or(Value::Null)
        );
        let text = std::str::from_utf8(&expected).unwrap();
        assert!(text.contains("own literal contribution"));
        assert!(!text.contains(blind_words) && !text.contains(foreign_words));
        let scope = captured.scope().clone();
        let mut attached = captured.attach().unwrap();
        assert_eq!(attached.begin().await, GuestTaskPhase::Active);
        let active = attached.into_active().unwrap();
        let operation = scope.binding["operation_id"].as_str().unwrap();
        let (adapter, execution) = prepare_guest_context_task_sdk(active, config).unwrap();
        let mut wrong = request.clone();
        wrong.payload["context"]["tenant_id"] = foreign["tenant_id"].clone();
        assert!(matches!(
            adapter.invoke(&wrong, operation).await,
            InvokeOutcome::FailedBeforeDispatch { .. }
        ));
        assert!(!execution.body_finished());
        let invoked =
            tokio::time::timeout(Duration::from_secs(15), adapter.invoke(&request, operation))
                .await;
        let (mut stream, no_provider_id) = match invoked {
            Ok(InvokeOutcome::Accepted(ack, stream)) => {
                (Some(stream), ack.provider_request_id.is_none())
            }
            _ => {
                execution.request_stop();
                (None, false)
            }
        };
        let output_pending = if let Some(stream) = &mut stream {
            assert!(matches!(
                adapter.invoke(&request, operation).await,
                InvokeOutcome::FailedBeforeDispatch { .. }
            ));
            tokio::time::timeout(Duration::from_millis(100), stream.next())
                .await
                .is_err()
        } else {
            false
        };
        let result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        let finished_tls = tls.finish();
        assert!(
            stream.is_some(),
            "known source ack missing; actual errors={:?}, custody={:?}",
            result.errors(),
            result.custody()
        );
        let mut stream = stream.unwrap();
        assert!(no_provider_id);
        let mut chunks = Vec::new();
        let mut completed = 0;
        while let Some(event) = tokio::time::timeout(Duration::from_secs(2), stream.next())
            .await
            .unwrap()
        {
            match event {
                AttemptEvent::OutputChunk { chunk } => {
                    assert_eq!(completed, 0);
                    chunks.push(chunk);
                }
                AttemptEvent::Completed { usage } => {
                    assert!(usage.is_none());
                    completed += 1;
                }
                other => panic!("unexpected context SDK event: {other:?}"),
            }
        }
        // Actual owning execution/source/child/TLS joins precede qualification.
        assert!(output_pending);
        assert_eq!(chunks, ["reasonbraid synthetic startup response"]);
        assert_eq!(completed, 1);
        assert_eq!(result.known_sources(), 1);
        assert!(result.errors().is_empty());
        assert_eq!(result.run().encoded_payload(), expected);
        assert_eq!(
            result.answer().unwrap().bytes(),
            b"reasonbraid synthetic startup response"
        );
        let GuestTaskSerialCustody::Stopped(stopped) = result.custody() else {
            panic!(
                "actual stopped original context owner required: {:?}",
                result.custody()
            )
        };
        assert_eq!(stopped.scope().binding, scope.binding);
        assert_eq!(stopped.task_run().unwrap().encoded_payload(), expected);
        assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
        assert!(stopped.execution_grant_published());
        let observed = stopped.execution_observation().unwrap();
        assert_eq!(observed.child_exit(), 0);
        assert!(
            observed.direct_child_reaped()
                && observed.group_signals_confirmed()
                && observed.output_complete()
        );
        assert!(
            observed.input_reverified()
                && observed.original_deadline_applied()
                && observed.broker_response_delivered()
        );
        assert!(!observed.launch_qualified());
        let offer = stopped.broker_call().unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let body_bytes = std::fs::read(root.join(offer.work()).join("request.json")).unwrap();
        let body: Value = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(body["max_output_tokens"], 2000);
        let texts: Vec<_> = body["input"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["role"] == "user")
            .flat_map(|item| item["content"].as_array().unwrap())
            .filter(|part| part["type"] == "input_text")
            .map(|part| part["text"].as_str().unwrap())
            .collect();
        assert_eq!(texts.last().copied(), Some(text));
        assert!(!texts
            .iter()
            .any(|value| value.contains(blind_words) || value.contains(foreign_words)));
        let digest = format!("{:x}", Sha256::digest(&body_bytes));
        assert_eq!(offer.request_sha256(), digest);
        let state = &finished_tls["state"];
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["handler_errors"], 0);
        let requests = state["requests"].as_array().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0]["body_sha256"], digest);
        assert_eq!(requests[0]["tls"], "TLSv1.3");
        assert_eq!(requests[0]["credential_in_body"], false);
        for field in [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(requests[0][field], true);
        }
        let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(attempts.len(), 1);
        assert_eq!(
            std::fs::read(attempts[0].join("task-input.json")).unwrap(),
            expected
        );
        let task_sha = format!("{:x}", Sha256::digest(&expected));
        let console = std::fs::read_to_string(attempts[0].join("vm.stdout")).unwrap();
        assert!(console.contains(&format!("RB_TASK_INPUT_BYTES {}", expected.len())));
        assert!(console.contains(&format!("RB_TASK_INPUT_SHA256 {task_sha}")));
        assert!(console.contains("RB_GUEST_OBSERVATION task_shell_marker_absent=true"));
        let vm: Value =
            serde_json::from_slice(&std::fs::read(attempts[0].join("vm-receipt.json")).unwrap())
                .unwrap();
        assert_eq!(vm["task_input"]["sha256"], task_sha);
        assert_eq!(vm["task_input"]["original_file_reverified"], true);
        assert_eq!(vm["task_input"]["node_authority"], false);
        assert_eq!(
            vm["immutable_input_pins"]["initramfs.gz"][1],
            "bfc61672767fd7b31f1956180ac010a7c3130b5a0cc51207112137ead53bbc59"
        );
        assert_eq!(local.consumed().await, parent);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(1)
        );
        assert_eq!(
            node.journal()
                .attempt_history(&scope.attempt_id)
                .await
                .unwrap()
                .len(),
            1
        );
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        println!("context kind={kind:?} input_bytes={} exact original/guest/source/TLS agreement; actual source/SDK/child/TLS joins; blind/foreign withheld; no host terminal or live provider",expected.len());
        drop(stream);
        drop(adapter);
        drop(result);
        drop(listener);
    }
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}

#[path = "context_native_worker_delivery.rs"]
mod worker;

#[path = "context_native_cli_reentry.rs"]
mod cli;
