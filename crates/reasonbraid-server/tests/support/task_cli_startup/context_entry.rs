//! Shipped Task CLI, real enrollment/declaration and held settings waits.
use super::*;
use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Mutex,
};

#[derive(Default)]
struct Gate {
    enroll: AtomicBool,
    declaration: AtomicBool,
    disconnect: AtomicBool,
    capture: AtomicBool,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
    enrollment: Mutex<Option<Value>>,
    enrollments: AtomicUsize,
    declarations: AtomicUsize,
    polls: AtomicUsize,
}
async fn observe(
    State(gate): State<Arc<Gate>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let enrollment = request.uri().path() == "/v1/nodes/enroll";
    let declaration = request.uri().path() == "/v1/nodes/startup-declaration";
    let poll = request.uri().path() == "/v1/nodes/poll";
    let capture = request.uri().path() == "/v1/nodes/thread-context";
    let request = if enrollment {
        let (parts, body) = request.into_parts();
        let bytes = to_bytes(body, 8192).await.unwrap();
        *gate.enrollment.lock().unwrap() = Some(serde_json::from_slice(&bytes).unwrap());
        axum::extract::Request::from_parts(parts, Body::from(bytes))
    } else {
        request
    };
    let response = next.run(request).await;
    if response.status() != 200 {
        return response;
    }
    if poll {
        if gate.disconnect.swap(false, Ordering::SeqCst) {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        gate.polls.fetch_add(1, Ordering::SeqCst);
    }
    let hold = if enrollment {
        gate.enrollments.fetch_add(1, Ordering::SeqCst);
        gate.enroll.swap(false, Ordering::SeqCst)
    } else if declaration {
        gate.declarations.fetch_add(1, Ordering::SeqCst);
        gate.declaration.swap(false, Ordering::SeqCst)
    } else if capture {
        gate.capture.swap(false, Ordering::SeqCst)
    } else {
        false
    };
    if hold {
        gate.arrived.notify_one();
        gate.release.notified().await;
    }
    response
}
fn disk_path(path: &str) -> std::path::PathBuf {
    reasonbraid_core::repository_root().unwrap().join(path)
}

#[derive(Clone, Copy)]
enum Mode {
    Context,
    SystemTask,
    SystemContext,
}

impl Mode {
    fn version(self) -> u8 {
        match self {
            Self::Context => 2,
            Self::SystemTask => 3,
            Self::SystemContext => 4,
        }
    }

    fn flags(self) -> (&'static str, &'static str) {
        match self {
            Self::Context => ("--guest-context-task-config", "--resume-context-task"),
            Self::SystemTask => ("--guest-system-task-config", "--resume-system-task"),
            Self::SystemContext => (
                "--guest-system-context-task-config",
                "--resume-system-context-task",
            ),
        }
    }
}

fn settings(fixture: &Fixture, mode: Mode) -> String {
    let path = configuration(fixture);
    let mut value: Value = serde_json::from_slice(&fs::read(disk_path(&path)).unwrap()).unwrap();
    value["version"] = json!(mode.version());
    value["turn"]["limits"]["calls"] = json!(1);
    for branch in ["turn", "call"] {
        value[branch]["limits"]["input_tokens"] = json!(2000);
        value[branch]["limits"]["output_tokens"] = json!(2000);
    }
    if matches!(mode, Mode::SystemTask | Mode::SystemContext) {
        value.as_object_mut().unwrap().remove("certificate");
        value["call"]
            .as_object_mut()
            .unwrap()
            .remove("fixture_port");
    }
    fs::write(disk_path(&path), serde_json::to_vec(&value).unwrap()).unwrap();
    path
}
struct Cli {
    child: tokio::process::Child,
    log: std::path::PathBuf,
}
impl Cli {
    fn start(
        fixture: &Fixture,
        server: &TestServer,
        role: &str,
        settings: (&str, Mode),
        enrollment: Option<&Value>,
        name: &str,
    ) -> Self {
        let (path, mode) = settings;
        let (fresh_flag, resume_flag) = mode.flags();
        let log = fixture.join(name);
        let output = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&log)
            .unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let mut command = tokio::process::Command::new(root.join("target/release/rb-node"));
        command
            .kill_on_drop(true)
            .arg("--journal")
            .arg(fixture.join("node.db"))
            .args([
                "--server",
                &server.base_url(),
                "--node-id",
                role,
                "--host-claim",
                "task-cli-startup",
                if enrollment.is_some() {
                    fresh_flag
                } else {
                    resume_flag
                },
                path,
                "--poll-ms",
                "5",
                "--heartbeat-ms",
                "5",
            ]);
        if let Some(token) = enrollment {
            command.args([
                "--enroll-token",
                token["token_id"].as_str().unwrap(),
                "--enroll-nonce",
                token["nonce"].as_str().unwrap(),
            ]);
        }
        Self {
            child: command
                .stdout(output.try_clone().unwrap())
                .stderr(output)
                .spawn()
                .unwrap(),
            log,
        }
    }
    async fn result(mut self) -> (std::process::ExitStatus, String) {
        let status = match tokio::time::timeout(Duration::from_secs(15), self.child.wait()).await {
            Ok(status) => status.unwrap(),
            Err(_) => {
                self.child.start_kill().unwrap();
                let status = self.child.wait().await.unwrap();
                panic!("Task CLI did not finish; reaped {status}");
            }
        };
        let output = fs::read_to_string(&self.log).unwrap();
        println!("Task CLI exit={status}:\n{output}");
        assert!(!output.contains("panicked at"), "{output}");
        (status, output)
    }

    async fn wait(self) -> String {
        let (status, output) = self.result().await;
        assert_eq!(status.code(), Some(1), "{output}");
        output
    }

    fn signal(&mut self, signal: &str) -> bool {
        if self.child.try_wait().unwrap().is_some() {
            return false;
        }
        let pid = self.child.id().unwrap().to_string();
        std::process::Command::new("/bin/kill")
            .args([signal, &pid])
            .status()
            .unwrap()
            .success()
    }

    async fn stop(mut self, signal: &str) -> String {
        assert!(self.signal(signal));
        let (status, output) = self.result().await;
        assert_eq!(status.code(), Some(0), "{output}");
        output
    }

    async fn saw(&mut self, marker: &str) -> bool {
        tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                if fs::read_to_string(&self.log).unwrap().contains(marker) {
                    return true;
                }
                if self.child.try_wait().unwrap().is_some() {
                    return false;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap_or(false)
    }
}
async fn command(
    client: &reqwest::Client,
    server: &TestServer,
    actor: &str,
    path: &str,
    operation: &str,
    body: Value,
) -> Value {
    let response = client
        .post(format!("{}{path}", server.base_url()))
        .header(PRINCIPAL_HEADER, actor)
        .json(&json!({
            "protocol_version": reasonbraid_core::PROTOCOL_VERSION,
            "operation": operation,
            "request_id": reasonbraid_core::RequestId::new(),
            "idempotency_key": reasonbraid_core::RequestId::new(),
            "body": body,
            "client_context": {}
        }))
        .send()
        .await
        .unwrap();
    let status = response.status();
    let value = response.json().await.unwrap();
    assert_eq!(status, 200, "{value}");
    value
}
fn changed(path: &str) {
    let mut value: Value = serde_json::from_slice(&fs::read(disk_path(path)).unwrap()).unwrap();
    value["call"]["limits"]["output_tokens"] = json!(1999);
    fs::write(disk_path(path), serde_json::to_vec(&value).unwrap()).unwrap();
}

async fn gated_server(pool: &PgPool, gate: Arc<Gate>) -> TestServer {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = api_router(pool.clone())
        .merge(node_router(
            pool.clone(),
            Arc::new(ensure_server_ca(pool).await.unwrap()),
        ))
        .layer(middleware::from_fn_with_state(gate, observe));
    TestServer {
        addr,
        handle: tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        }),
    }
}

#[tokio::test]
#[ignore = "shipped context CLI with real signed9 startup/source waits and per-work refusal; no VM/provider"]
async fn context_cli_fresh_and_resume_keep_original_source_and_actual_authority() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL fixture required");
    let gate = Arc::new(Gate::default());
    let server = gated_server(&pool, gate.clone()).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"context-cli-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"context-cli-worker","tenant_id":tenant,
        "actions":["thread_contribute","thread_invitation_respond"]}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let thread = command(
        &client,
        &server,
        human,
        "/v1/threads",
        "thread.create",
        json!({"tenant_id": tenant, "subject": "context CLI",
            "objective": "untrusted work", "workflow_profile": "independent_panel"}),
    )
    .await;
    let path = format!(
        "/v1/threads/{}/commands",
        thread["thread_id"].as_str().unwrap()
    );
    let thread_path = path;
    let fixture = journal_fixture("context-cli-entry");
    let path = settings(&fixture, Mode::Context);
    let original = fs::read(disk_path(&path)).unwrap();
    let issued = token(&client, &server, human, tenant, role).await;
    gate.declaration.store(true, Ordering::SeqCst);
    let cli = Cli::start(
        &fixture,
        &server,
        role,
        (&path, Mode::Context),
        Some(&issued),
        "fresh.log",
    );
    let arrived = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
    // Assign work only after the real configured incarnation and signed session
    // exist, while its original declaration response is still held.
    command(
        &client,
        &server,
        human,
        &thread_path,
        "thread.invite",
        json!({"tenant_id":tenant,"agent_role":role}),
    )
    .await;
    command(
        &client,
        &server,
        role,
        &thread_path,
        "thread.accept_invitation",
        json!({"tenant_id":tenant}),
    )
    .await;
    gate.release.notify_one();
    let output = cli.wait().await;
    assert!(arrived.is_ok(), "{output}");
    assert!(
        output.contains("configured context-task startup declaration matched"),
        "{output}"
    );
    assert!(
        output.contains("fatal worker error")
            && output.contains("original context task read refused"),
        "{output}"
    );
    let facts = gate.enrollment.lock().unwrap().clone().unwrap();
    assert_eq!(facts["provider"], "synthetic-loopback");
    assert_eq!(facts["config"]["mode"], "guest_context_task");
    assert_eq!(facts["config"]["version"], 2);
    assert_eq!(facts["config"]["requires_channel_version"], 9);
    assert_eq!(facts["config"]["requires_thread_inspect"], true);
    assert!(!facts["config"].to_string().contains(&path));
    let database = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(fixture.join("node.db"))
            .read_only(true),
    )
    .await
    .unwrap();
    let attempts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempts")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(attempts, 1);
    let state: String = sqlx::query_scalar("SELECT status FROM attempts")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(state, "prepared");
    let history: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempt_transitions")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(history, 0);
    let finals: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_turn_finalizations")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(finals, 0);
    database.close().await;
    // Same real identity and declaration, changed only during its original wait.
    fs::write(disk_path(&path), &original).unwrap();
    gate.declaration.store(true, Ordering::SeqCst);
    let cli = Cli::start(
        &fixture,
        &server,
        role,
        (&path, Mode::Context),
        None,
        "resume-source.log",
    );
    let arrived = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
    let polls = gate.polls.load(Ordering::SeqCst);
    changed(&path);
    gate.release.notify_one();
    let output = cli.wait().await;
    assert!(arrived.is_ok(), "{output}");
    assert!(
        output.contains("context task startup source changed"),
        "{output}"
    );
    assert_eq!(gate.polls.load(Ordering::SeqCst), polls);
    assert!(!output.contains("enrolled on host claim"));
    // An issued identity remains durable when settings change during enrollment.
    let role2 = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"context-cli-source","tenant_id":tenant}),
    )
    .await;
    let role2 = role2["principal_id"].as_str().unwrap();
    let issued = token(&client, &server, human, tenant, role2).await;
    let fixture2 = journal_fixture("context-cli-enrollment-source");
    let path = settings(&fixture2, Mode::Context);
    let original2 = fs::read(disk_path(&path)).unwrap();
    gate.enroll.store(true, Ordering::SeqCst);
    let cli = Cli::start(
        &fixture2,
        &server,
        role2,
        (&path, Mode::Context),
        Some(&issued),
        "source.log",
    );
    let arrived = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
    changed(&path);
    gate.release.notify_one();
    let output = cli.wait().await;
    assert!(arrived.is_ok(), "{output}");
    assert!(
        output.contains("context task startup source changed"),
        "{output}"
    );
    assert!(fixture2.join("cert.der").is_file() && fixture2.join("key.der").is_file());
    assert!(
        fixture2.join("node.db").is_file(),
        "issued identity must retain a resumable journal"
    );
    fs::write(disk_path(&path), &original2).unwrap();
    gate.declaration.store(true, Ordering::SeqCst);
    let cli = Cli::start(
        &fixture2,
        &server,
        role2,
        (&path, Mode::Context),
        None,
        "recover-source.log",
    );
    let arrived = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
    changed(&path);
    gate.release.notify_one();
    let output = cli.wait().await;
    assert!(
        arrived.is_ok(),
        "restored settings must reach the actual matching declaration: {output}"
    );
    assert!(
        output.contains("context task startup source changed"),
        "{output}"
    );
    assert!(!output.contains("enrolled on host claim"));
    assert!(!fixture2.join("unopened").exists());
}

async fn poll_after(gate: &Gate, previous: usize) -> bool {
    tokio::time::timeout(Duration::from_secs(8), async {
        while gate.polls.load(Ordering::SeqCst) <= previous {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .is_ok()
}

fn replace_with_same_bytes(path: &str) {
    let path = disk_path(path);
    let original = path.with_extension("before-replacement");
    fs::rename(&path, &original).unwrap();
    let bytes = fs::read(&original).unwrap();
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    std::io::Write::write_all(&mut file, &bytes).unwrap();
}

#[tokio::test]
#[ignore = "shipped system CLI with real signed9 enrollment, reentry and original settings refusal; no VM/provider"]
async fn system_cli_modes_recheck_signed_declarations_and_held_settings_on_reentry() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL fixture required");
    let gate = Arc::new(Gate::default());
    let server = gated_server(&pool, gate.clone()).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"system-cli-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();

    for (mode, kind, signal) in [
        (Mode::SystemTask, "system-task", "-INT"),
        (Mode::SystemContext, "system-context-task", "-TERM"),
    ] {
        let role = enroll(
            &client,
            &server,
            json!({"kind":"role","name":kind,"tenant_id":tenant}),
        )
        .await;
        let role = role["principal_id"].as_str().unwrap();
        let fixture = journal_fixture(kind);
        let path = settings(&fixture, mode);
        let original = fs::read(disk_path(&path)).unwrap();
        let issued = token(&client, &server, human, tenant, role).await;
        let enrollments = gate.enrollments.load(Ordering::SeqCst);
        let polls = gate.polls.load(Ordering::SeqCst);
        let declarations = gate.declarations.load(Ordering::SeqCst);

        let fresh = Cli::start(
            &fixture,
            &server,
            role,
            (&path, mode),
            Some(&issued),
            "fresh.log",
        );
        let initial_poll = poll_after(&gate, polls).await;
        gate.declaration.store(true, Ordering::SeqCst);
        gate.disconnect.store(true, Ordering::SeqCst);
        let reentry = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
        let paused_polls = gate.polls.load(Ordering::SeqCst);
        gate.release.notify_one();
        let continued = poll_after(&gate, paused_polls).await;
        let output = fresh.stop(signal).await;
        assert!(initial_poll && reentry.is_ok() && continued, "{output}");
        assert!(
            output.contains(&format!("configured {kind} startup declaration matched")),
            "{output}"
        );
        assert!(
            output.contains(&format!(
                "{kind} shutdown complete; original worker drained"
            )),
            "{output}"
        );
        assert_eq!(gate.declarations.load(Ordering::SeqCst), declarations + 2);
        let facts = gate.enrollment.lock().unwrap().clone().unwrap();
        assert_eq!(facts["provider"], "system-trust");
        assert_eq!(facts["config"]["version"], mode.version());
        assert_eq!(facts["config"]["requires_channel_version"], 9);
        assert_eq!(
            facts["config"]["requires_thread_inspect"],
            mode.version() == 4
        );
        let cert = fs::read(fixture.join("cert.der")).unwrap();
        let key = fs::read(fixture.join("key.der")).unwrap();

        let polls = gate.polls.load(Ordering::SeqCst);
        changed(&path);
        let mismatch = Cli::start(&fixture, &server, role, (&path, mode), None, "mismatch.log");
        let output = mismatch.wait().await;
        assert!(
            output.contains(&format!(
                "{kind} startup declaration differs from enrollment"
            )),
            "{output}"
        );
        assert_eq!(gate.polls.load(Ordering::SeqCst), polls);
        fs::write(disk_path(&path), &original).unwrap();

        let resume = Cli::start(&fixture, &server, role, (&path, mode), None, "resume.log");
        let resumed = poll_after(&gate, polls).await;
        gate.declaration.store(true, Ordering::SeqCst);
        gate.disconnect.store(true, Ordering::SeqCst);
        let reentry = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
        let paused_polls = gate.polls.load(Ordering::SeqCst);
        if reentry.is_ok() {
            replace_with_same_bytes(&path);
        }
        gate.release.notify_one();
        let output = resume.wait().await;
        assert!(resumed && reentry.is_ok(), "{output}");
        assert!(
            output.contains(&format!("existing {kind} startup declaration matched")),
            "{output}"
        );
        assert!(
            output.contains(&format!("{kind} startup source changed")),
            "{output}"
        );
        assert_eq!(gate.polls.load(Ordering::SeqCst), paused_polls);
        assert_eq!(gate.enrollments.load(Ordering::SeqCst), enrollments + 1);
        assert!(fs::read(fixture.join("cert.der")).unwrap() == cert);
        assert!(fs::read(fixture.join("key.der")).unwrap() == key);
        assert!(!fixture.join("unopened").exists());
        let database = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(fixture.join("node.db"))
                .read_only(true),
        )
        .await
        .unwrap();
        let attempts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempts")
            .fetch_one(&database)
            .await
            .unwrap();
        assert_eq!(attempts, 0);
        database.close().await;

        let role = enroll(
            &client,
            &server,
            json!({"kind":"role","name":format!("{kind}-source"),"tenant_id":tenant}),
        )
        .await;
        let role = role["principal_id"].as_str().unwrap();
        let fixture = journal_fixture(&format!("{kind}-source"));
        let path = settings(&fixture, mode);
        let issued = token(&client, &server, human, tenant, role).await;
        let declarations = gate.declarations.load(Ordering::SeqCst);
        gate.enroll.store(true, Ordering::SeqCst);
        let fresh = Cli::start(
            &fixture,
            &server,
            role,
            (&path, mode),
            Some(&issued),
            "source.log",
        );
        let arrived = tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified()).await;
        if arrived.is_ok() {
            replace_with_same_bytes(&path);
        }
        gate.release.notify_one();
        let output = fresh.wait().await;
        assert!(arrived.is_ok(), "{output}");
        assert!(
            output.contains(&format!("{kind} startup source changed")),
            "{output}"
        );
        assert!(!output.contains("reconciled with"), "{output}");
        for name in ["cert.der", "key.der", "node.db"] {
            assert!(fixture.join(name).is_file(), "{name}");
        }
        assert_eq!(gate.declarations.load(Ordering::SeqCst), declarations);
        assert_eq!(gate.polls.load(Ordering::SeqCst), paused_polls);
    }
}

#[tokio::test]
#[ignore = "shipped settings4 CLI, actual signed context capture held across SIGTERM; no VM/provider"]
async fn system_context_cli_drains_original_capture_before_exit() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL fixture required");
    let gate = Arc::new(Gate::default());
    let server = gated_server(&pool, gate.clone()).await;
    let client = reqwest::Client::new();
    let owner = enroll(
        &client,
        &server,
        json!({"kind":"human","name":"system-cli-capture-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let human = owner["principal_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"system-cli-capture-role","tenant_id":tenant,
            "actions":["thread_contribute","thread_invitation_respond","thread_inspect"]}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let thread = command(
        &client,
        &server,
        human,
        "/v1/threads",
        "thread.create",
        json!({"tenant_id":tenant,"subject":"System CLI capture shutdown",
            "objective":"Hold original context before dispatch","workflow_profile":"independent_panel"}),
    )
    .await;
    let thread_path = format!(
        "/v1/threads/{}/commands",
        thread["thread_id"].as_str().unwrap()
    );
    let fixture = journal_fixture("system-context-cli-capture");
    let path = settings(&fixture, Mode::SystemContext);
    let issued = token(&client, &server, human, tenant, role).await;

    gate.capture.store(true, Ordering::SeqCst);
    let mut cli = Cli::start(
        &fixture,
        &server,
        role,
        (&path, Mode::SystemContext),
        Some(&issued),
        "capture.log",
    );
    let ready = poll_after(&gate, 0).await;
    if ready {
        command(
            &client,
            &server,
            human,
            &thread_path,
            "thread.invite",
            json!({"tenant_id":tenant,"agent_role":role}),
        )
        .await;
        command(
            &client,
            &server,
            role,
            &thread_path,
            "thread.accept_invitation",
            json!({"tenant_id":tenant}),
        )
        .await;
    }
    let captured = ready
        && tokio::time::timeout(Duration::from_secs(8), gate.arrived.notified())
            .await
            .is_ok();
    let database = if captured {
        Some(
            sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new()
                    .filename(fixture.join("node.db"))
                    .read_only(true),
            )
            .await,
        )
    } else {
        None
    };
    let before = if let Some(Ok(database)) = &database {
        Some(
            sqlx::query_as::<_, (String, String, String)>(
                "SELECT attempt_id, operation_id, status FROM attempts",
            )
            .fetch_all(database)
            .await,
        )
    } else {
        None
    };
    let signaled = cli.signal("-TERM");
    let stopping = signaled
        && cli
            .saw("system-context-task shutdown requested; draining original worker")
            .await;
    let held = stopping
        && tokio::time::timeout(Duration::from_millis(100), cli.child.wait())
            .await
            .is_err();
    gate.release.notify_one();
    let (status, output) = cli.result().await;
    assert!(captured && stopping && held && status.success(), "{output}");
    assert!(
        output.contains("system-context-task shutdown complete; original worker drained"),
        "{output}"
    );
    assert_eq!(gate.enrollments.load(Ordering::SeqCst), 1);
    assert_eq!(gate.declarations.load(Ordering::SeqCst), 1);
    assert!(!fixture.join("unopened").exists());
    let database = database.unwrap().unwrap();
    let before = before.unwrap().unwrap();
    let after: Vec<(String, String, String)> =
        sqlx::query_as("SELECT attempt_id, operation_id, status FROM attempts")
            .fetch_all(&database)
            .await
            .unwrap();
    assert_eq!(before, after);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].2, "prepared");
    for table in [
        "attempt_transitions",
        "host_call_holds",
        "host_turn_finalizations",
        "outgoing_events",
    ] {
        let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&database)
            .await
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    database.close().await;
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
