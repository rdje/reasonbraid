//! Shipped context CLI, real enrollment/declaration and held settings waits.
use super::*;
use axum::{
    body::{to_bytes, Body},
    extract::State,
    middleware::{self, Next},
    response::Response,
};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Mutex,
};

#[derive(Default)]
struct Gate {
    enroll: AtomicBool,
    declaration: AtomicBool,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
    enrollment: Mutex<Option<Value>>,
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
        gate.polls.fetch_add(1, Ordering::SeqCst);
    }
    let hold = if enrollment {
        gate.enroll.swap(false, Ordering::SeqCst)
    } else if declaration {
        gate.declarations.fetch_add(1, Ordering::SeqCst);
        gate.declaration.swap(false, Ordering::SeqCst)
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
fn settings(fixture: &Fixture) -> String {
    let path = configuration(fixture);
    let mut value: Value = serde_json::from_slice(&fs::read(disk_path(&path)).unwrap()).unwrap();
    value["version"] = json!(2);
    value["turn"]["limits"]["calls"] = json!(1);
    for branch in ["turn", "call"] {
        value[branch]["limits"]["input_tokens"] = json!(2000);
        value[branch]["limits"]["output_tokens"] = json!(2000);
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
        path: &str,
        enrollment: Option<&Value>,
        name: &str,
    ) -> Self {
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
                    "--guest-context-task-config"
                } else {
                    "--resume-context-task"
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
    async fn wait(mut self) -> String {
        let status = match tokio::time::timeout(Duration::from_secs(15), self.child.wait()).await {
            Ok(status) => status.unwrap(),
            Err(_) => {
                self.child.start_kill().unwrap();
                let status = self.child.wait().await.unwrap();
                panic!("context CLI did not finish; reaped {status}");
            }
        };
        let output = fs::read_to_string(&self.log).unwrap();
        println!("context CLI exit={status}:\n{output}");
        assert_eq!(status.code(), Some(1), "{output}");
        assert!(!output.contains("panicked at"), "{output}");
        output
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

#[tokio::test]
#[ignore = "shipped context CLI with real signed9 startup/source waits and per-work refusal; no VM/provider"]
async fn context_cli_fresh_and_resume_keep_original_source_and_actual_authority() {
    let _guard = channel_guard().await;
    let pool = pool().await.expect("owned PostgreSQL fixture required");
    let gate = Arc::new(Gate::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = api_router(pool.clone())
        .merge(node_router(
            pool.clone(),
            Arc::new(ensure_server_ca(&pool).await.unwrap()),
        ))
        .layer(middleware::from_fn_with_state(gate.clone(), observe));
    let server = TestServer {
        addr,
        handle: tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        }),
    };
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
    let path = settings(&fixture);
    let original = fs::read(disk_path(&path)).unwrap();
    let issued = token(&client, &server, human, tenant, role).await;
    gate.declaration.store(true, Ordering::SeqCst);
    let cli = Cli::start(&fixture, &server, role, &path, Some(&issued), "fresh.log");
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
    let cli = Cli::start(&fixture, &server, role, &path, None, "resume-source.log");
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
    let path = settings(&fixture2);
    let original2 = fs::read(disk_path(&path)).unwrap();
    gate.enroll.store(true, Ordering::SeqCst);
    let cli = Cli::start(
        &fixture2,
        &server,
        role2,
        &path,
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
    let cli = Cli::start(&fixture2, &server, role2, &path, None, "recover-source.log");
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
