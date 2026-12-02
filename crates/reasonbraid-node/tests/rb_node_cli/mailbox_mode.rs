//! Shipped CLI startup controls; no native producer or real enrollment.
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
    configuration_for_version(fixture, 1)
}

fn configuration_for_version(fixture: &Fixture, version: u8) -> String {
    let base = relative(fixture.path());
    let value = json!({
        "version":version,"policy":format!("{base}/unopened/policy.json"),
        "startup_profile":format!("{base}/unopened/startup.json"),"max_calls":2,
        "call_maximum":{"calls":1,"input_tokens":2048,"output_tokens":1024,
            "wall_clock_seconds":10,"request_bytes":131072,"response_bytes":65536}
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
        "--mailbox-worker-config",
        path,
        "--fake-script",
        r#"[{"step":"complete"}]"#,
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
        "--resume-mailbox",
        path,
        "--fake-script",
        r#"[{"step":"complete"}]"#,
        "--server",
        "not-a-server-url",
    ]);
    command
}

#[test]
fn mailbox_resume_refuses_enrollment_modes_and_lineage_before_loading_data() {
    let fixture = Fixture::create("journal-tests", "mailbox-resume-conflicts").unwrap();
    let path = relative(&fixture.join("not-created.json"));
    for extra in [
        vec!["--mailbox-worker-config", "target/not-created.json"],
        vec!["--guest-task-config", "target/not-created.json"],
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
        assert!(!stderr.contains("--resume-mailbox refused"), "{stderr}");
        no_identity_or_journal(&fixture);
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn mailbox_resume_requires_existing_journal_and_identity_without_fresh_enrollment() {
    let fixture = Fixture::create("journal-tests", "mailbox-resume-existing").unwrap();
    let path = configuration(&fixture);
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("requires an existing regular journal"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("required arguments were not provided"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
    let original = b"not opened before missing identity refusal";
    fs::write(fixture.join("node.db"), original).unwrap();
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("missing cert.der"), "{stderr}");
    assert_eq!(fs::read(fixture.join("node.db")).unwrap(), original);
    assert!(!fixture.join("unopened").exists());
}

#[test]
fn mailbox_resume_requires_explicit_script_and_protected_settings() {
    let fixture = Fixture::create("journal-tests", "mailbox-resume-selection").unwrap();
    let path = configuration(&fixture);
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(fixture.join("node.db"))
        .args([
            "--node-id",
            "nod_00000000-0000-7000-8000-000000000661",
            "--resume-mailbox",
            &path,
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("--fake-script"), "{stderr}");
    fs::set_permissions(
        fixture.join("config.json"),
        fs::Permissions::from_mode(0o666),
    )
    .unwrap();
    let output = resume_command(&fixture, &path).output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("--resume-mailbox refused"), "{stderr}");
    no_identity_or_journal(&fixture);
}

#[test]
fn mailbox_flags_refuse_conflicting_modes_and_lineage_before_loading_data() {
    let fixture = Fixture::create("journal-tests", "mailbox-cli-conflicts").unwrap();
    let path = relative(&fixture.join("not-created.json"));
    for extra in [
        vec!["--guest-task-config", "target/not-created-task.json"],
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
        assert!(
            !stderr.contains("--mailbox-worker-config refused"),
            "{stderr}"
        );
        no_identity_or_journal(&fixture);
    }
}

#[test]
fn mailbox_startup_requires_explicit_script_and_fresh_enrollment() {
    let fixture = Fixture::create("journal-tests", "mailbox-cli-required").unwrap();
    for omitted in ["--fake-script", "--enroll-token", "--enroll-nonce"] {
        let mut command = Command::new(BIN);
        command.arg("--journal").arg(fixture.join("node.db")).args([
            "--node-id",
            "nod_00000000-0000-7000-8000-000000000661",
            "--mailbox-worker-config",
            "target/not-created.json",
        ]);
        for (flag, value) in [
            ("--fake-script", "[]"),
            ("--enroll-token", "synthetic-token"),
            ("--enroll-nonce", "synthetic-nonce"),
        ] {
            if flag != omitted {
                command.args([flag, value]);
            }
        }
        let output = command.output().unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success());
        assert!(
            stderr.contains("required arguments were not provided"),
            "{stderr}"
        );
        assert!(stderr.contains(omitted), "{stderr}");
        no_identity_or_journal(&fixture);
    }
}

#[test]
fn mailbox_invalid_configuration_refuses_before_network_or_identity() {
    let fixture = Fixture::create("journal-tests", "mailbox-cli-invalid").unwrap();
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
    assert!(
        stderr.contains("--mailbox-worker-config refused"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
}

#[test]
fn mailbox_unprotected_configuration_refuses_before_enrollment() {
    let fixture = Fixture::create("journal-tests", "mailbox-cli-unprotected").unwrap();
    let path = configuration(&fixture);
    fs::set_permissions(
        fixture.join("config.json"),
        fs::Permissions::from_mode(0o666),
    )
    .unwrap();
    let output = command(&fixture, &path)
        .args(["--server", "not-a-server-url"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        stderr.contains("--mailbox-worker-config refused"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn mailbox_unbounded_local_ceiling_refuses_before_enrollment() {
    let fixture = Fixture::create("journal-tests", "mailbox-cli-ceiling").unwrap();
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
        stderr.contains("mailbox worker local ceiling must be finite"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
#[test]
fn mailbox_unsupported_host_refuses_before_enrollment() {
    let fixture = Fixture::create("journal-tests", "mailbox-cli-host").unwrap();
    let path = configuration(&fixture);
    let output = command(&fixture, &path)
        .args(["--server", "not-a-server-url"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        stderr.contains("mailbox worker requires Darwin arm64"),
        "{stderr}"
    );
    no_identity_or_journal(&fixture);
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn mailbox_enrollment_declares_fixed_synthetic_and_ordinary_configuration_only() {
    assert_mailbox_declaration(
        1,
        "synthetic-loopback",
        "reasonbraid-probe-model",
        "synthetic-loopback-tls",
    )
    .await;
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn mailbox_enrollment_declares_system_trust_without_opening_operator_sources() {
    assert_mailbox_declaration(2, "system-trust", "operator-profile", "system-trust").await;
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
async fn assert_mailbox_declaration(version: u8, provider: &str, model: &str, transport: &str) {
    use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
    use serde_json::Value;
    use std::sync::{Arc, Mutex};

    let fixture = Fixture::create("journal-tests", "mailbox-cli-lineage").unwrap();
    let path = configuration_for_version(&fixture, version);
    let received = Arc::new(Mutex::new(Vec::<Value>::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = Router::new().route("/v1/nodes/enroll", post(
        |State(received): State<Arc<Mutex<Vec<Value>>>>, Json(body): Json<Value>| async move {
            received.lock().unwrap().push(body);
            (StatusCode::FORBIDDEN, Json(json!({"code":"mailbox_enrollment_probe",
                "message":"synthetic recorder refuses before issuing identity"})))
        },
    )).with_state(received.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut child = tokio::process::Command::from(command(&fixture, &path));
    // Ordinary fake lookup remains explicit and compatible with additive mailbox progress.
    child.kill_on_drop(true).args([
        "--server",
        &format!("http://{address}"),
        "--status-lookup",
        r#"{"kind":"unsupported"}"#,
    ]);
    let output = tokio::time::timeout(std::time::Duration::from_secs(30), child.output()).await;
    server.abort();
    let _ = server.await;
    let output = output.expect("bounded enrollment response").unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(stderr.contains("mailbox_enrollment_probe"), "{stderr}");
    let bodies = received.lock().unwrap();
    assert_eq!(bodies.len(), 1);
    let body = &bodies[0];
    assert_eq!(body["provider"], provider);
    assert_eq!(body["model"], model);
    assert_eq!(body["harness"], "codex-0.160.0-serial-mailbox");
    assert_eq!(
        body["config"],
        json!({
            "mode":"mailbox_worker","profile":reasonbraid_node::GUEST_MAILBOX_PROFILE,
            "version":version,"transport":transport,"lineage":"configured-only",
            "ordinary_work_adapter":"fake","ordinary_budget":"local-ceiling",
            "mailbox_budget":"protected-local-policy","max_calls":2,
            "call_limits":{"calls":1,"input_tokens":2048,"output_tokens":1024,"wall_clock_seconds":10},
            "call_request_bytes":131072,"call_response_bytes":65536
        })
    );
    assert!(!body["config"]
        .to_string()
        .contains(&relative(fixture.path())));
    assert!(!body["config"].to_string().contains("synthetic-token"));
    no_identity_or_journal(&fixture);
}
