//! Explicit context startup arguments/settings/facts; no Task/VM/provider.
use super::*;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::{fs, path::Path};

fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}
pub(super) fn settings(fixture: &Fixture, version: u8) -> String {
    let base = relative(fixture.path());
    let mut value = json!({
        "version":version,
        "turn":{"lifetime_ms":25000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":30,"request_bytes":131072,"response_bytes":131072}},
        "guest":{"runtime_profile":format!("{base}/unopened/runtime.json"),"artifacts":format!("{base}/unopened/artifacts"),"host_control_port":4312,"lifetime_ms":18000},
        "call":{"provider_profile":format!("{base}/unopened/provider.json"),"fixture_port":4313,"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":5,"request_bytes":131072,"response_bytes":131072}},
        "certificate":format!("{base}/unopened/ca.pem")
    });
    if matches!(version, 3 | 4) {
        value.as_object_mut().unwrap().remove("certificate");
        value["call"]
            .as_object_mut()
            .unwrap()
            .remove("fixture_port");
    }
    let path = fixture.join("context.json");
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    relative(&path)
}
fn command(fixture: &Fixture, path: &str, fresh: bool) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.arg("--journal").arg(fixture.join("node.db")).args([
        "--node-id",
        "nod_00000000-0000-7000-8000-000000000661",
        if fresh {
            "--guest-context-task-config"
        } else {
            "--resume-context-task"
        },
        path,
    ]);
    if fresh {
        cmd.args([
            "--enroll-token",
            "synthetic-token",
            "--enroll-nonce",
            "synthetic-nonce",
        ]);
    }
    cmd
}
fn untouched(fixture: &Fixture) {
    for name in ["node.db", "cert.der", "key.der", "unopened"] {
        assert!(!fixture.join(name).exists(), "{name}");
    }
}

#[test]
fn context_modes_refuse_conflicting_execution_and_lineage_before_io() {
    let fixture = Fixture::create("journal-tests", "context-conflicts").unwrap();
    for fresh in [true, false] {
        for extra in [
            vec!["--guest-task-config", "target/missing.json"],
            vec!["--resume-task", "target/missing.json"],
            vec!["--mailbox-worker-config", "target/missing.json"],
            vec!["--resume-mailbox", "target/missing.json"],
            vec!["--fake-script", "[]"],
            vec!["--status-lookup", "{}"],
            vec!["--recover-identity"],
            vec!["--provider", "openai"],
            vec!["--model", "claimed"],
            vec!["--harness", "claimed"],
            vec!["--config", "{}"],
            vec![
                if fresh {
                    "--resume-context-task"
                } else {
                    "--guest-context-task-config"
                },
                "target/missing.json",
            ],
        ] {
            let output = command(&fixture, "target/missing.json", fresh)
                .args(&extra)
                .output()
                .unwrap();
            let text = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(2), "{fresh}/{extra:?}: {text}");
            assert!(
                !text.contains("refused:"),
                "argument conflicts precede settings: {text}"
            );
            untouched(&fixture);
        }
    }
}

#[test]
fn context_fresh_requires_both_enrollment_arguments() {
    let fixture = Fixture::create("journal-tests", "context-enrollment-required").unwrap();
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(fixture.join("node.db"))
        .args([
            "--node-id",
            "nod_00000000-0000-7000-8000-000000000661",
            "--guest-context-task-config",
            "target/missing.json",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text.contains("--enroll-token") && text.contains("--enroll-nonce"),
        "{text}"
    );
    untouched(&fixture);
}

#[test]
fn context_settings_refuse_version1_and_writable_source_before_identity() {
    let fixture = Fixture::create("journal-tests", "context-settings-refusal").unwrap();
    for fresh in [true, false] {
        let path = settings(&fixture, 1);
        let output = command(&fixture, &path, fresh)
            .args(["--server", "not-a-server-url"])
            .output()
            .unwrap();
        let text = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(text.contains("refused:"), "{text}");
        untouched(&fixture);
        let path = settings(&fixture, 2);
        fs::set_permissions(
            fixture.join("context.json"),
            fs::Permissions::from_mode(0o666),
        )
        .unwrap();
        let output = command(&fixture, &path, fresh).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        untouched(&fixture);
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn context_resume_requires_original_journal_and_finite_local_before_identity() {
    let fixture = Fixture::create("journal-tests", "context-resume-identity").unwrap();
    let path = settings(&fixture, 2);
    for fresh in [true, false] {
        let output = command(&fixture, &path, fresh)
            .args([
                "--local-ceiling",
                r#"{"calls":null,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}"#,
                "--server", "not-a-server-url",
            ]).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(
            text.contains("context task local ceiling must be finite"),
            "{text}"
        );
        untouched(&fixture);
    }
    let output = command(&fixture, &path, false).output().unwrap();
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(
        text.contains("--resume-context-task requires an existing regular journal"),
        "{text}"
    );
    untouched(&fixture);
    fs::write(fixture.join("node.db"), b"original unopened journal").unwrap();
    let output = command(&fixture, &path, false)
        .args(["--server", "not-a-server-url"])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("missing cert.der"), "{text}");
    assert_eq!(
        fs::read(fixture.join("node.db")).unwrap(),
        b"original unopened journal"
    );
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn context_enrollment_declares_only_configured_synthetic_requirements() {
    use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
    use serde_json::Value;
    use std::sync::{Arc, Mutex};
    let fixture = Fixture::create("journal-tests", "context-lineage").unwrap();
    let path = settings(&fixture, 2);
    let received = Arc::new(Mutex::new(Vec::<Value>::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = Router::new().route(
        "/v1/nodes/enroll",
        post(|State(received): State<Arc<Mutex<Vec<Value>>>>, Json(body): Json<Value>| async move {
            received.lock().unwrap().push(body);
            (StatusCode::FORBIDDEN, Json(json!({
                "code": "context_enrollment_probe",
                "message": "recorder refuses before identity"
            })))
        }),
    ).with_state(received.clone());
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let mut cmd = tokio::process::Command::from(command(&fixture, &path, true));
    cmd.kill_on_drop(true)
        .args(["--server", &format!("http://{addr}")]);
    let result = tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output()).await;
    server.abort();
    let _ = server.await;
    let output = result.unwrap().unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("context_enrollment_probe"), "{text}");
    let bodies = received.lock().unwrap();
    assert_eq!(bodies.len(), 1);
    let body = &bodies[0];
    assert_eq!(body["provider"], "synthetic-loopback");
    assert_eq!(body["model"], "reasonbraid-probe-model");
    assert_eq!(body["harness"], "codex-0.160.0-serial-task");
    assert_eq!(body["config"]["mode"], "guest_context_task");
    assert_eq!(body["config"]["version"], 2);
    assert_eq!(body["config"]["input_version"], 2);
    assert_eq!(body["config"]["requires_channel_version"], 9);
    assert_eq!(body["config"]["requires_thread_inspect"], true);
    assert_eq!(body["config"]["lineage"], "configured-only");
    assert!(!body["config"]
        .to_string()
        .contains(&relative(fixture.path())));
    assert!(!body["config"].to_string().contains("synthetic-token"));
    untouched(&fixture);
}
