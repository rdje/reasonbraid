//! Genuine declaration waits/poll response; no Task/VM/provider permission.
use super::*;
use axum::{
    body::{to_bytes, Body},
    extract::State,
    middleware::{self, Next},
    response::Response,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

#[derive(Default)]
struct Gate {
    hold: AtomicBool,
    arrived: tokio::sync::Notify,
    release: tokio::sync::Notify,
    declaration: Mutex<Option<Value>>,
    polls: Mutex<Vec<Value>>,
}

async fn observe(
    State(gate): State<Arc<Gate>>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let declaration = request.uri().path() == "/v1/nodes/startup-declaration";
    let poll = request.uri().path() == "/v1/nodes/poll";
    if !declaration && !poll {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 8192).await.unwrap();
    let request: Value = serde_json::from_slice(&bytes).unwrap();
    // Forward the exact original bytes through the real production handler.
    let response = next
        .run(axum::extract::Request::from_parts(parts, Body::from(bytes)))
        .await;
    if response.status() != 200 {
        return response;
    }
    if poll {
        gate.polls.lock().unwrap().push(request);
        return response;
    }
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 2048).await.unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    if value["matched"] == true && gate.hold.swap(false, Ordering::SeqCst) {
        *gate.declaration.lock().unwrap() = Some(request);
        gate.arrived.notify_one();
        gate.release.notified().await;
    }
    Response::from_parts(parts, Body::from(bytes))
}

struct ResumeCli {
    child: tokio::process::Child,
    log: std::path::PathBuf,
}

impl ResumeCli {
    fn start(
        fixture: &Fixture,
        node: &Node,
        server: &TestServer,
        config: &str,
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
        let child = tokio::process::Command::new(root.join("target/release/rb-node"))
            .kill_on_drop(true)
            .arg("--journal")
            .arg(node.journal().path())
            .args([
                "--server",
                &server.base_url(),
                "--node-id",
                node.node_id(),
                "--resume-task",
                config,
                "--poll-ms",
                "5",
                "--heartbeat-ms",
                "5",
            ])
            .stdout(output.try_clone().unwrap())
            .stderr(output)
            .spawn()
            .unwrap();
        Self { child, log }
    }

    async fn wait(mut self) -> String {
        let status = match tokio::time::timeout(Duration::from_secs(15), self.child.wait()).await {
            Ok(status) => status.unwrap(),
            Err(_) => {
                self.child.start_kill().unwrap();
                let status = self.child.wait().await.unwrap();
                panic!("Task resume did not return through owning teardown; reaped {status}");
            }
        };
        let output = fs::read_to_string(&self.log).unwrap();
        println!(
            "{} exit={status}:\n{output}",
            self.log.file_name().unwrap().to_string_lossy()
        );
        assert_eq!(status.code(), Some(1), "{output}");
        assert!(!output.contains("panicked at"), "{output}");
        assert!(!output.contains("enrolled on host claim"), "{output}");
        output
    }
}

async fn arrived(gate: &Gate) {
    tokio::time::timeout(Duration::from_secs(5), gate.arrived.notified())
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "actual Task resume/current signed declaration/source wait/poll/owning exit; no Task or VM"]
async fn configured_task_cli_resumes_real_identity_and_reaches_original_worker_poll() {
    let _guard = channel_guard().await;
    let Some(pool) = pool().await else { return };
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
        json!({"kind":"human","name":"task-resume-owner"}),
    )
    .await;
    let tenant = owner["tenant_id"].as_str().unwrap();
    let role = enroll(
        &client,
        &server,
        json!({"kind":"role","name":"task-resume-worker","tenant_id":tenant}),
    )
    .await;
    let role = role["principal_id"].as_str().unwrap();
    let fixture = journal_fixture("real-task-cli-resume");
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let path = configuration(&fixture);
    let original = fs::read(fixture.join("worker.json")).unwrap();
    let (node, cert, key) =
        enrolled_task_node(&client, &server, &owner, role, &fixture, &path).await;
    let initial_epoch: i64 =
        sqlx::query_scalar("SELECT lease_epoch FROM node_leases WHERE node_id=$1")
            .bind(role)
            .fetch_one(&pool)
            .await
            .unwrap();

    let mut changed: Value = serde_json::from_slice(&original).unwrap();
    changed["turn"]["limits"]["calls"] = json!(1);
    fs::write(
        fixture.join("worker.json"),
        serde_json::to_vec(&changed).unwrap(),
    )
    .unwrap();
    let output = ResumeCli::start(&fixture, &node, &server, &path, "resume-mismatch.log")
        .wait()
        .await;
    assert!(
        output.contains("task startup declaration differs from enrollment"),
        "{output}"
    );
    assert!(!output.contains("fatal worker error"), "{output}");
    assert!(gate.polls.lock().unwrap().is_empty());

    fs::write(fixture.join("worker.json"), &original).unwrap();
    gate.hold.store(true, Ordering::SeqCst);
    let cli = ResumeCli::start(&fixture, &node, &server, &path, "resume-source-changed.log");
    arrived(&gate).await;
    {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(fixture.join("worker.json"))
            .unwrap();
        file.write_all(b"\n").unwrap();
        file.sync_all().unwrap();
    }
    gate.release.notify_one();
    let output = cli.wait().await;
    assert!(output.contains("task startup source changed"), "{output}");
    assert!(!output.contains("fatal worker error"), "{output}");
    assert!(gate.polls.lock().unwrap().is_empty());

    fs::write(fixture.join("worker.json"), &original).unwrap();
    gate.hold.store(true, Ordering::SeqCst);
    let cli = ResumeCli::start(&fixture, &node, &server, &path, "resume-existing.log");
    arrived(&gate).await;
    let declaration = gate.declaration.lock().unwrap().clone().unwrap();
    assert_eq!(declaration["channel_version"], 9);
    assert_eq!(declaration["node_id"], role);
    assert!(declaration["lease_epoch"].as_i64().unwrap() > initial_epoch);
    // Reconciliation already succeeded. Fail only the original Worker's clock
    // write after its actual authenticated poll; never forge work or a response.
    let local = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(node.journal().path())
                .busy_timeout(Duration::from_secs(2)),
        )
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER stop_task_resume_after_poll BEFORE INSERT ON channel_state WHEN NEW.key='clock_offset_ms' BEGIN SELECT RAISE(FAIL,'task resume original poll observed'); END")
        .execute(&local).await.unwrap();
    gate.release.notify_one();
    let output = cli.wait().await;
    assert!(
        output.contains("existing task startup declaration matched"),
        "{output}"
    );
    assert!(
        output.contains("fatal worker error")
            && output.contains("task resume original poll observed"),
        "{output}"
    );
    let polls = gate.polls.lock().unwrap().clone();
    assert_eq!(polls.len(), 1);
    for field in ["channel_version", "node_id", "lease_epoch", "fencing_token"] {
        assert_eq!(
            polls[0][field], declaration[field],
            "same actual startup/poll {field}"
        );
    }
    sqlx::query("DROP TRIGGER stop_task_resume_after_poll")
        .execute(&local)
        .await
        .unwrap();
    for table in [
        "attempts",
        "outgoing_events",
        "host_budget_scopes",
        "host_call_holds",
        "host_turn_finalizations",
    ] {
        let count: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(&local)
            .await
            .unwrap();
        assert_eq!(count, 0, "no new Task work: {table}");
    }
    local.close().await;
    assert_eq!(fs::read(fixture.join("cert.der")).unwrap(), cert);
    assert_eq!(fs::read(fixture.join("key.der")).unwrap(), key);
    assert!(!fixture.join("unopened").exists());
    let counts: (i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='enrolled'), (SELECT count(*) FROM node_enroll_audit WHERE node_id=$1 AND decision='refused'), (SELECT count(*) FROM node_certificates WHERE node_id=$1), (SELECT count(*) FROM incarnations WHERE node_id=$1)")
        .bind(role).fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (1, 0, 1, 1));
    println!("Actual Task resume uses original identity/no enrollment, matches current declaration and reaches authenticated original Worker poll under the same newer signed9 lease. Mismatch and source change during actual response wait refuse before Worker; controlled journal fault consumes normal owning teardown. No Task/VM/provider or completed-cycle/Native recovery qualification.");
    drop(node);
    server.handle.abort();
    assert!(server.handle.await.unwrap_err().is_cancelled());
}
