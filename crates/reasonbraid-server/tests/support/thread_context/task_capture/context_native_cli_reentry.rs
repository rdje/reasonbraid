//! Shipped context CLI signal cleanup and original-identity Native reentry.
use super::*;
use axum::{
    extract::State,
    middleware::{self, Next},
    response::Response,
};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "ordinary_cli_shutdown.rs"]
mod ordinary;

#[derive(Default)]
struct Startup {
    hold: AtomicBool,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
    enrollments: AtomicUsize,
    capture: AtomicBool,
    captured: tokio::sync::Notify,
    release_capture: tokio::sync::Notify,
    ordinary_poll: Gate,
    ordinary_event: Gate,
    polls: AtomicUsize,
}
async fn startup(
    State(state): State<Arc<Startup>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let declaration = request.uri().path() == "/v1/nodes/startup-declaration";
    let enrollment = request.uri().path() == "/v1/nodes/enroll";
    let capture = request.uri().path() == "/v1/nodes/thread-context";
    let poll = request.uri().path() == "/v1/nodes/poll";
    let event = request.uri().path() == "/v1/nodes/events";
    if poll {
        state.polls.fetch_add(1, Ordering::SeqCst);
    }
    let response = next.run(request).await;
    if response.status() == 200 {
        if enrollment {
            state.enrollments.fetch_add(1, Ordering::SeqCst);
        }
        if declaration && state.hold.swap(false, Ordering::SeqCst) {
            state.arrived.notify_one();
            state.release.notified().await;
        }
        if capture && state.capture.swap(false, Ordering::SeqCst) {
            state.captured.notify_one();
            state.release_capture.notified().await;
        }
        for (selected, gate) in [(poll, &state.ordinary_poll), (event, &state.ordinary_event)] {
            if selected && gate.hold.swap(false, Ordering::SeqCst) {
                gate.arrived.notify_one();
                gate.release.notified().await;
            }
        }
    }
    response
}
struct Harness {
    server: TestServer,
    state: Arc<Startup>,
    fixture: Fixture,
    owner: Value,
    role: String,
    http: reqwest::Client,
}
impl Harness {
    async fn new(pool: &sqlx::PgPool) -> Self {
        let state = Arc::new(Startup::default());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = api_router(pool.clone())
            .merge(node_router(
                pool.clone(),
                Arc::new(ensure_server_ca(pool).await.unwrap()),
            ))
            .layer(middleware::from_fn_with_state(state.clone(), startup));
        let server = TestServer {
            addr,
            handle: tokio::spawn(async move {
                axum::serve(listener, router).await.unwrap();
            }),
        };
        let http = reqwest::Client::new();
        let owner = enroll(
            &http,
            &server,
            json!({"kind":"human","name":"native-cli-owner"}),
        )
        .await;
        let role = enroll(&http,&server,json!({"kind":"role","name":"native-cli-role",
            "tenant_id":owner["tenant_id"],"actions":["thread_contribute","thread_invitation_respond","thread_inspect"]})).await;
        Self {
            server,
            state,
            fixture: journal_fixture("context-native-cli"),
            owner,
            role: role["principal_id"].as_str().unwrap().into(),
            http,
        }
    }
    fn settings(&self, control: u16, tls: u16) -> String {
        let path = self.fixture.join("context.json");
        json_file(
            &path,
            &json!({
                "version":2,
                "turn":{"lifetime_ms":25000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,
                    "wall_clock_seconds":30,"request_bytes":131072,"response_bytes":131072}},
                "guest":{"runtime_profile":relative(&self.fixture.join("runtime.json")),
                    "artifacts":std::env::var("REASONBRAID_NATIVE_GUEST_ARTIFACTS").unwrap(),
                    "host_control_port":control,"lifetime_ms":18000},
                "call":{"provider_profile":relative(&self.fixture.join("provider.json")),"fixture_port":tls,
                    "lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,
                        "wall_clock_seconds":5,"request_bytes":131072,"response_bytes":131072}},
                "certificate":relative(&self.fixture.join("attempts/worker/certificate.pem"))
            }),
        );
        relative(&path)
    }
    async fn launch(&self, path: &str, fresh: bool, fake: bool, name: &str) -> Cli {
        let log = self.fixture.join(name);
        let output = file(&log);
        let mut command = tokio::process::Command::new(
            reasonbraid_core::repository_root()
                .unwrap()
                .join("target/release/rb-node"),
        );
        command
            .kill_on_drop(true)
            .arg("--journal")
            .arg(self.fixture.join("node.db"))
            .args([
                "--server",
                &self.server.base_url(),
                "--node-id",
                &self.role,
                "--host-claim",
                "context-native-cli",
                "--poll-ms",
                "5",
                "--heartbeat-ms",
                "20",
            ]);
        if fake {
            command.args(["--fake-script", "[]"]);
        } else {
            command.args([
                if fresh {
                    "--guest-context-task-config"
                } else {
                    "--resume-context-task"
                },
                path,
            ]);
        }
        if fresh {
            let response = self.http.post(format!("{}/v1/nodes/enroll-tokens",self.server.base_url()))
                .header(PRINCIPAL_HEADER,self.owner["principal_id"].as_str().unwrap())
                .json(&json!({"tenant_id":self.owner["tenant_id"],"node_id":self.role,"host_claim":"context-native-cli"}))
                .send().await.unwrap();
            assert_eq!(response.status(), 200);
            let token: Value = response.json().await.unwrap();
            command.args([
                "--enroll-token",
                token["token_id"].as_str().unwrap(),
                "--enroll-nonce",
                token["nonce"].as_str().unwrap(),
            ]);
        }
        Cli {
            child: command
                .stdout(output.try_clone().unwrap())
                .stderr(output)
                .spawn()
                .unwrap(),
            log,
        }
    }
    async fn events(&self, thread: &str) -> Value {
        let response = self
            .http
            .get(format!(
                "{}/v1/threads/{thread}/events",
                self.server.base_url()
            ))
            .header(PRINCIPAL_HEADER, &self.role)
            .query(&[("tenant_id", self.owner["tenant_id"].as_str().unwrap())])
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        response.json().await.unwrap()
    }
}
struct Cli {
    child: tokio::process::Child,
    log: std::path::PathBuf,
}
impl Cli {
    async fn started(&mut self, marker: &str) {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let text = std::fs::read_to_string(&self.log).unwrap();
                if text.contains(marker) {
                    break;
                }
                if let Some(status) = self.child.try_wait().unwrap() {
                    panic!("CLI startup returned {status}: {text}");
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }
    fn signal(&mut self, signal: &str) {
        assert!(self.child.try_wait().unwrap().is_none());
        let pid = self.child.id().unwrap().to_string();
        assert!(Command::new("/bin/kill")
            .args([signal, &pid])
            .status()
            .unwrap()
            .success());
    }
    async fn stop(mut self, signal: &str) -> (std::process::ExitStatus, String) {
        self.signal(signal);
        self.wait(signal).await
    }
    async fn wait(mut self, signal: &str) -> (std::process::ExitStatus, String) {
        let status = match tokio::time::timeout(Duration::from_secs(25), self.child.wait()).await {
            Ok(status) => status.unwrap(),
            Err(_) => {
                self.child.start_kill().unwrap();
                let status = self.child.wait().await.unwrap();
                panic!("CLI did not drain; direct child reaped {status}");
            }
        };
        let text = std::fs::read_to_string(&self.log).unwrap();
        println!("CLI {signal} returned {status}:\n{text}");
        (status, text)
    }
}

#[tokio::test]
#[ignore = "actual shipped CLI signal cleanup through real service; idle so baseline SIGINT cannot strand Native work"]
async fn context_cli_idle_interrupt_and_ordinary_fake_drain_original_worker() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    for (fake, signal) in [(false, "-INT"), (false, "-TERM"), (true, "-INT")] {
        let harness = Harness::new(&pool).await;
        let path = harness.settings(4312, 4313);
        let mut cli = harness.launch(&path, true, fake, "idle.log").await;
        cli.started(if fake {
            "ordinary worker ready"
        } else {
            "context worker ready"
        })
        .await;
        let (status, text) = cli.stop(signal).await;
        harness.server.handle.abort();
        assert!(harness.server.handle.await.unwrap_err().is_cancelled());
        assert_eq!(status.code(), Some(0), "signal must drain Worker: {text}");
        assert!(!harness.fixture.join("runtime-attempts").exists());
    }
}

#[tokio::test]
#[ignore = "actual shipped CLI fresh/resume Native context execution and original terminal; qualified task image required"]
async fn context_cli_native_fresh_then_resume_delivers_new_work_without_reenrollment() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    let harness = Harness::new(&pool).await;
    provider_files(&harness.fixture);
    let mut tls = Tls::start(&harness.fixture);
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let control = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let path = harness.settings(
        control.local_addr().unwrap().port(),
        u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
    );
    harness.state.hold.store(true, Ordering::SeqCst);
    let cli = harness.launch(&path, true, false, "fresh.log").await;
    tokio::time::timeout(Duration::from_secs(10), harness.state.arrived.notified())
        .await
        .unwrap();
    let thread = create(
        &harness.http,
        &harness.server,
        &harness.owner,
        "independent_panel",
    )
    .await;
    let commands = format!("/v1/threads/{thread}/commands");
    for (actor, operation, body) in [
        (
            harness.owner["principal_id"].as_str().unwrap(),
            "thread.invite",
            json!({"tenant_id":harness.owner["tenant_id"],"agent_role":harness.role}),
        ),
        (
            harness.role.as_str(),
            "thread.accept_invitation",
            json!({"tenant_id":harness.owner["tenant_id"]}),
        ),
        (
            harness.owner["principal_id"].as_str().unwrap(),
            "thread.contribute",
            json!({"tenant_id":harness.owner["tenant_id"],"content":"blind native CLI words"}),
        ),
        (
            harness.role.as_str(),
            "thread.contribute",
            json!({"tenant_id":harness.owner["tenant_id"],"content":"original Native CLI visible words Ω"}),
        ),
    ] {
        command(
            &harness.http,
            &harness.server,
            actor,
            &commands,
            operation,
            body,
        )
        .await;
    }
    harness.state.release.notify_one();
    let answer = "reasonbraid synthetic startup response";
    let first = tokio::time::timeout(Duration::from_secs(25), async {
        loop {
            let events = harness.events(&thread).await;
            if let Some(event) = events["events"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["body"]["content"] == answer)
            {
                break event.clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    let (status, fresh_log) = cli.stop("-INT").await;
    assert!(status.success(), "{fresh_log}");
    let first = first.unwrap();
    let cert = std::fs::read(harness.fixture.join("cert.der")).unwrap();
    let key = std::fs::read(harness.fixture.join("key.der")).unwrap();
    let challenge = command(&harness.http,&harness.server,&harness.role,&commands,"thread.challenge",
        json!({"tenant_id":harness.owner["tenant_id"],"target_event_id":first["event_id"],"content":"Revise the original Native CLI result."})).await;
    harness.state.hold.store(true, Ordering::SeqCst);
    let cli = harness.launch(&path, false, false, "resume.log").await;
    tokio::time::timeout(Duration::from_secs(10), harness.state.arrived.notified())
        .await
        .unwrap();
    harness.state.release.notify_one();
    let revised = tokio::time::timeout(Duration::from_secs(25), async {
        loop {
            let events = harness.events(&thread).await;
            let results: Vec<_> = events["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["body"]["content"] == answer)
                .cloned()
                .collect();
            if results.len() == 2 {
                break results;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    let (status, resume_log) = cli.stop("-TERM").await;
    let tls_result = tls.finish();
    assert!(status.success(), "{resume_log}");
    let revised = revised.unwrap();
    assert!(fresh_log.contains("configured context-task startup declaration matched"));
    assert!(resume_log.contains("existing context-task startup declaration matched"));
    assert!(!resume_log.contains("enrolled on host claim"));
    assert_eq!(harness.state.enrollments.load(Ordering::SeqCst), 1);
    assert_eq!(
        std::fs::read(harness.fixture.join("cert.der")).unwrap(),
        cert
    );
    assert_eq!(std::fs::read(harness.fixture.join("key.der")).unwrap(), key);
    assert!(revised
        .iter()
        .any(|e| e["event_type"] == "thread.revision_submitted"
            && e["body"]["target_event_id"] == challenge["event_id"]));
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(harness.fixture.join("node.db"))
            .read_only(true),
    )
    .await
    .unwrap();
    for table in ["attempts", "host_turn_finalizations", "host_budget_scopes"] {
        let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(count, 2, "{table}");
    }
    let completed: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE status='completed'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(completed, 2);
    db.close().await;
    let mut kinds = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(harness.fixture.join("runtime-attempts")).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path().join("task-input.json")).unwrap();
        let input: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(input["version"], 2);
        assert_eq!(input["context"]["reader_id"], harness.role);
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(text.contains("original Native CLI visible words"));
        assert!(!text.contains("blind native CLI words"));
        kinds.insert(input["work"]["kind"].as_str().unwrap().to_owned());
        if input["work"]["kind"] == "revise" {
            assert_eq!(input["work"]["target_event_id"], challenge["event_id"]);
        }
    }
    assert_eq!(
        kinds,
        std::collections::BTreeSet::from(["contribute".into(), "revise".into()])
    );
    assert_eq!(tls_result["state"]["threads_consumed"], true);
    assert_eq!(tls_result["state"]["handler_errors"], 0);
    assert_eq!(tls_result["state"]["requests"].as_array().unwrap().len(), 2);
    harness.server.handle.abort();
    assert!(harness.server.handle.await.unwrap_err().is_cancelled());
}

#[tokio::test]
#[ignore = "actual context CLI interrupt while original successful context capture is held; no VM/provider starts"]
async fn context_cli_interrupt_keeps_original_capture_join_until_release() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL required");
    let harness = Harness::new(&pool).await;
    let path = harness.settings(4312, 4313);
    harness.state.hold.store(true, Ordering::SeqCst);
    let mut cli = harness.launch(&path, true, false, "capture.log").await;
    tokio::time::timeout(Duration::from_secs(10), harness.state.arrived.notified())
        .await
        .unwrap();
    let thread = create(
        &harness.http,
        &harness.server,
        &harness.owner,
        "independent_panel",
    )
    .await;
    let commands = format!("/v1/threads/{thread}/commands");
    command(
        &harness.http,
        &harness.server,
        harness.owner["principal_id"].as_str().unwrap(),
        &commands,
        "thread.invite",
        json!({"tenant_id":harness.owner["tenant_id"],"agent_role":harness.role}),
    )
    .await;
    command(
        &harness.http,
        &harness.server,
        &harness.role,
        &commands,
        "thread.accept_invitation",
        json!({"tenant_id":harness.owner["tenant_id"]}),
    )
    .await;
    harness.state.capture.store(true, Ordering::SeqCst);
    harness.state.release.notify_one();
    let captured =
        tokio::time::timeout(Duration::from_secs(10), harness.state.captured.notified()).await;
    cli.signal("-INT");
    cli.started("context shutdown requested; draining original worker")
        .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let held = cli.child.try_wait().unwrap().is_none();
    harness.state.release_capture.notify_one();
    let (status, text) = cli.wait("-INT held capture").await;
    assert!(captured.is_ok() && held && status.success(), "{text}");
    assert!(
        text.contains("context shutdown complete; original worker drained"),
        "{text}"
    );
    assert!(!harness.fixture.join("runtime-attempts").exists());
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(harness.fixture.join("node.db"))
            .read_only(true),
    )
    .await
    .unwrap();
    let prepared: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE status='prepared'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(prepared, 1);
    for table in [
        "attempt_transitions",
        "host_turn_finalizations",
        "outgoing_events",
    ] {
        let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    db.close().await;
    harness.server.handle.abort();
    assert!(harness.server.handle.await.unwrap_err().is_cancelled());
}
