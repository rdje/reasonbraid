//! Startup controls only: no native task, provider or actual server fold.
use super::*;
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}

fn configuration(fixture: &Fixture) -> String {
    let base = relative(fixture.path());
    let value = json!({
        "version":1,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,
            "output_tokens":4096,"wall_clock_seconds":30,
            "request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":format!("{base}/unopened/runtime.json"),
            "artifacts":format!("{base}/unopened/artifacts"),"host_control_port":4312,
            "lifetime_ms":18000},
        "call":{"provider_profile":format!("{base}/unopened/provider.json"),
            "fixture_port":4313,"lifetime_ms":5000,"limits":{"calls":1,
                "input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,
                "request_bytes":131072,"response_bytes":131072}},
        "certificate":format!("{base}/unopened/certificate.pem")
    });
    let path = fixture.join("config.json");
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    relative(&path)
}

fn command(fixture: &Fixture, path: &str) -> Command {
    let mut command = Command::new(BIN);
    command.arg("--journal").arg(fixture.join("node.db")).args([
        "--node-id",
        "nod_00000000-0000-7000-8000-000000000661",
        "--guest-task-config",
        path,
        "--enroll-token",
        "synthetic-token",
        "--enroll-nonce",
        "synthetic-nonce",
    ]);
    command
}

fn no_identity_or_journal(fixture: &Fixture) {
    for name in ["node.db", "cert.der", "key.der", "unopened"] {
        assert!(!fixture.join(name).exists(), "{name}");
    }
}

fn resume_command(fixture: &Fixture, path: &str) -> Command {
    let mut command = Command::new(BIN);
    command.arg("--journal").arg(fixture.join("node.db")).args([
        "--node-id",
        "nod_00000000-0000-7000-8000-000000000661",
        "--resume-task",
        path,
        "--server",
        "not-a-server-url",
    ]);
    command
}

#[test]
fn task_resume_refuses_enrollment_execution_and_lineage_before_loading_data() {
    let fixture = Fixture::create("journal-tests", "task-resume-conflicts").unwrap();
    let path = relative(&fixture.join("not-created.json"));
    for extra in [
        vec!["--guest-task-config", "target/not-created.json"],
        vec!["--mailbox-worker-config", "target/not-created.json"],
        vec!["--resume-mailbox", "target/not-created.json"],
        vec!["--fake-script", "[]"],
        vec!["--status-lookup", "{}"],
        vec!["--recover-identity"],
        vec!["--enroll-token", "token"],
        vec!["--enroll-nonce", "nonce"],
        vec!["--provider", "openai"],
        vec!["--model", "model"],
        vec!["--harness", "harness"],
        vec!["--config", "{}"],
    ] {
        let output = resume_command(&fixture, &path)
            .args(&extra)
            .output()
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{extra:?}: {stderr}");
        assert!(
            stderr.contains("cannot be used with"),
            "{extra:?}: {stderr}"
        );
        assert!(!stderr.contains("--resume-task refused"), "{stderr}");
        no_identity_or_journal(&fixture);
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn task_resume_requires_existing_journal_and_identity_without_enrollment() {
    let fixture = Fixture::create("journal-tests", "task-resume-existing").unwrap();
    let path = configuration(&fixture);
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("--resume-task requires an existing regular journal"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("required arguments were not provided"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
    fs::write(fixture.join("original.db"), b"unopened original journal").unwrap();
    std::os::unix::fs::symlink("original.db", fixture.join("node.db")).unwrap();
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("--resume-task requires an existing regular journal"),
        "{stderr}"
    );
    fs::remove_file(fixture.join("node.db")).unwrap();
    fs::write(fixture.join("node.db"), b"unopened original journal").unwrap();
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("missing cert.der"), "{stderr}");
    assert_eq!(
        fs::read(fixture.join("node.db")).unwrap(),
        b"unopened original journal"
    );
    assert!(!fixture.join("cert.der").exists());
    assert!(!fixture.join("key.der").exists());
    assert!(!fixture.join("unopened").exists());
}

#[test]
fn task_resume_requires_protected_settings_and_finite_ceiling_before_identity() {
    let fixture = Fixture::create("journal-tests", "task-resume-settings").unwrap();
    let path = configuration(&fixture);
    fs::set_permissions(
        fixture.join("config.json"),
        fs::Permissions::from_mode(0o666),
    )
    .unwrap();
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("--resume-task refused"), "{stderr}");
    no_identity_or_journal(&fixture);
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        fs::set_permissions(
            fixture.join("config.json"),
            fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        let output = resume_command(&fixture, &path).args([
            "--local-ceiling", r#"{"calls":null,"input_tokens":4096,"output_tokens":4096,"wall_clock_seconds":30}"#,
        ]).output().unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert!(
            stderr.contains("guest task local ceiling must be finite"),
            "{stderr}"
        );
        no_identity_or_journal(&fixture);
    }
}

#[test]
fn guest_task_flags_refuse_conflicting_execution_and_lineage_before_loading_data() {
    let fixture = Fixture::create("journal-tests", "task-conflicts").unwrap();
    let path = relative(&fixture.join("not-created.json"));
    for extra in [
        vec!["--fake-script", "[]"],
        vec!["--status-lookup", "{}"],
        vec!["--recover-identity"],
        vec!["--provider", "openai"],
        vec!["--model", "claimed-model"],
        vec!["--harness", "claimed-harness"],
        vec!["--config", "{}"],
    ] {
        let output = command(&fixture, &path).args(&extra).output().unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success());
        assert!(
            stderr.contains("cannot be used with"),
            "{extra:?}: {stderr}"
        );
        assert!(!stderr.contains("--guest-task-config refused"), "{stderr}");
        no_identity_or_journal(&fixture);
    }
}

#[test]
fn guest_task_startup_requires_fresh_enrollment_arguments() {
    let fixture = Fixture::create("journal-tests", "task-enrollment-required").unwrap();
    for nonce in [false, true] {
        let mut command = Command::new(BIN);
        command.arg("--journal").arg(fixture.join("node.db")).args([
            "--node-id",
            "nod_00000000-0000-7000-8000-000000000661",
            "--guest-task-config",
            "target/not-created.json",
        ]);
        if nonce {
            command.args(["--enroll-token", "synthetic-token"]);
        }
        let output = command.output().unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success());
        assert!(
            stderr.contains("required arguments were not provided"),
            "{stderr}"
        );
        assert!(stderr.contains("--enroll-nonce"), "{stderr}");
        if !nonce {
            assert!(stderr.contains("--enroll-token"), "{stderr}");
        }
        no_identity_or_journal(&fixture);
    }
}

#[test]
fn guest_task_invalid_configuration_refuses_before_network_or_identity() {
    let fixture = Fixture::create("journal-tests", "task-config-refusal").unwrap();
    let path = configuration(&fixture);
    fs::write(
        fixture.join("config.json"),
        b"{\"version\":1,\"unexpected\":true}",
    )
    .unwrap();
    let output = command(&fixture, &path)
        .args(["--server", "not-a-server-url"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(stderr.contains("--guest-task-config refused"), "{stderr}");
    no_identity_or_journal(&fixture);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn guest_task_unbounded_local_ceiling_refuses_before_enrollment() {
    let fixture = Fixture::create("journal-tests", "task-local-ceiling").unwrap();
    let path = configuration(&fixture);
    let output = command(&fixture, &path)
        .args([
            "--local-ceiling",
            r#"{"calls":null,"input_tokens":4096,"output_tokens":4096,"wall_clock_seconds":30}"#,
            "--server",
            "not-a-server-url",
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        stderr.contains("guest task local ceiling must be finite"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
#[test]
fn guest_task_unsupported_host_refuses_before_enrollment() {
    let fixture = Fixture::create("journal-tests", "task-host-refusal").unwrap();
    let path = configuration(&fixture);
    let output = command(&fixture, &path)
        .args(["--server", "not-a-server-url"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        stderr.contains("guest task requires Darwin arm64"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn guest_task_enrollment_declares_only_fixed_synthetic_configuration() {
    use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
    use serde_json::Value;
    use std::sync::{Arc, Mutex};

    let fixture = Fixture::create("journal-tests", "task-lineage").unwrap();
    let path = configuration(&fixture);
    let received = Arc::new(Mutex::new(Vec::<Value>::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = Router::new().route("/v1/nodes/enroll", post(
        |State(received): State<Arc<Mutex<Vec<Value>>>>, Json(body): Json<Value>| async move {
            received.lock().unwrap().push(body);
            (StatusCode::FORBIDDEN, Json(json!({"code":"task_enrollment_probe",
                "message":"synthetic enrollment recorder refuses before issuing identity"})))
        },
    )).with_state(received.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut child = tokio::process::Command::from(command(&fixture, &path));
    child
        .kill_on_drop(true)
        .args(["--server", &format!("http://{address}")]);
    let output = tokio::time::timeout(std::time::Duration::from_secs(30), child.output()).await;
    server.abort();
    let _ = server.await;
    let output = output.expect("bounded enrollment response").unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(stderr.contains("task_enrollment_probe"), "{stderr}");
    let bodies = received.lock().unwrap();
    assert_eq!(bodies.len(), 1);
    let body = &bodies[0];
    assert_eq!(body["provider"], "synthetic-loopback");
    assert_eq!(body["model"], "reasonbraid-probe-model");
    assert_eq!(body["harness"], "codex-0.160.0-serial-task");
    assert_eq!(
        body["config"]["profile"],
        reasonbraid_node::GUEST_TASK_PROFILE
    );
    assert_eq!(body["config"]["lineage"], "configured-only");
    assert_eq!(body["config"]["turn"]["limits"]["calls"], 2);
    assert_eq!(body["config"]["turn"]["lifetime_ms"], 25000);
    assert_eq!(body["config"]["call_limits"]["calls"], 1);
    assert_eq!(body["config"]["guest_lifetime_ms"], 18000);
    assert_eq!(body["config"]["call_lifetime_ms"], 5000);
    assert!(!body["config"]
        .to_string()
        .contains(&relative(fixture.path())));
    assert!(!body["config"].to_string().contains("synthetic-token"));
    no_identity_or_journal(&fixture);
}
