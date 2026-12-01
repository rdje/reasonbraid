//! Real CLI argument, protected settings and configured enrollment controls.
use super::{context_mode::settings, *};
use std::{fs, os::unix::fs::PermissionsExt};

const MODES: [(&str, u8, bool); 4] = [
    ("--guest-system-task-config", 3, true),
    ("--resume-system-task", 3, false),
    ("--guest-system-context-task-config", 4, true),
    ("--resume-system-context-task", 4, false),
];

fn command(fixture: &Fixture, flag: &str, path: &str) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.arg("--journal").arg(fixture.join("node.db")).args([
        "--node-id",
        "nod_00000000-0000-7000-8000-000000000661",
        flag,
        path,
    ]);
    cmd
}

fn enrollment(cmd: &mut Command) -> &mut Command {
    cmd.args([
        "--enroll-token",
        "synthetic-token",
        "--enroll-nonce",
        "synthetic-nonce",
    ])
}

fn failure(cmd: &mut Command, code: i32) -> String {
    let output = cmd.output().unwrap();
    let text = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(code), "{text}");
    text
}

fn untouched(fixture: &Fixture) {
    for name in ["node.db", "cert.der", "key.der", "unopened"] {
        assert!(!fixture.join(name).exists(), "{name}");
    }
}

#[test]
fn system_modes_are_explicit_and_exclude_other_modes_and_lineage() {
    let fixture = Fixture::create("journal-tests", "system-cli-conflicts").unwrap();
    let missing = "target/missing.json";
    for (flag, _, fresh) in MODES {
        if fresh {
            for enrollment_argument in ["--enroll-token", "--enroll-nonce"] {
                let text = failure(
                    command(&fixture, flag, missing).args([enrollment_argument, "synthetic"]),
                    2,
                );
                assert!(text.contains("required arguments"), "{text}");
            }
        } else {
            for enrollment_argument in ["--enroll-token", "--enroll-nonce"] {
                let text = failure(
                    command(&fixture, flag, missing).args([enrollment_argument, "synthetic"]),
                    2,
                );
                assert!(text.contains("cannot be used with"), "{text}");
            }
        }
        let competing_options = MODES
            .into_iter()
            .map(|(other, _, _)| other)
            .filter(|other| *other != flag)
            .map(|other| vec![other, missing])
            .chain([
                vec!["--guest-task-config", missing],
                vec!["--resume-task", missing],
                vec!["--guest-context-task-config", missing],
                vec!["--resume-context-task", missing],
                vec!["--mailbox-worker-config", missing],
                vec!["--resume-mailbox", missing],
                vec!["--fake-script", "[]"],
                vec!["--status-lookup", "{}"],
                vec!["--recover-identity"],
                vec!["--provider", "claimed"],
                vec!["--model", "claimed"],
                vec!["--harness", "claimed"],
                vec!["--config", "{}"],
            ]);
        for extra in competing_options {
            let mut cmd = command(&fixture, flag, missing);
            if fresh {
                enrollment(&mut cmd);
            }
            let text = failure(cmd.args(&extra), 2);
            assert!(
                text.contains("cannot be used with"),
                "{flag} {extra:?}: {text}"
            );
        }
        untouched(&fixture);
    }
}

#[test]
fn each_flag_refuses_other_versions_and_unprotected_settings() {
    let fixture = Fixture::create("journal-tests", "system-cli-settings").unwrap();
    for (flag, version, fresh) in MODES {
        for other in (1..=4).filter(|other| *other != version) {
            let path = settings(&fixture, other);
            let mut cmd = command(&fixture, flag, &path);
            if fresh {
                enrollment(&mut cmd);
            }
            let text = failure(&mut cmd, 1);
            assert!(text.contains(&format!("{flag} refused:")), "{text}");
        }
        let path = settings(&fixture, version);
        fs::set_permissions(
            fixture.join("context.json"),
            fs::Permissions::from_mode(0o666),
        )
        .unwrap();
        let mut cmd = command(&fixture, flag, &path);
        if fresh {
            enrollment(&mut cmd);
        }
        let text = failure(&mut cmd, 1);
        assert!(text.contains(&format!("{flag} refused:")), "{text}");
        untouched(&fixture);
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn system_admission_requires_finite_ceiling_and_resume_requires_existing_journal() {
    let fixture = Fixture::create("journal-tests", "system-cli-admission").unwrap();
    for (flag, version, fresh) in MODES {
        let path = settings(&fixture, version);
        let mut cmd = command(&fixture, flag, &path);
        if fresh {
            enrollment(&mut cmd);
        }
        let text = failure(cmd.args([
            "--local-ceiling",
            r#"{"calls":null,"input_tokens":2000,"output_tokens":2000,"wall_clock_seconds":120}"#,
        ]), 1);
        assert!(text.contains("local ceiling must be finite"), "{text}");
        if !fresh {
            let text = failure(&mut command(&fixture, flag, &path), 1);
            assert!(
                text.contains(&format!("{flag} requires an existing regular journal")),
                "{text}"
            );
        }
        untouched(&fixture);
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn fresh_system_enrollment_sends_only_configured_facts() {
    use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
    use serde_json::{json, Value};
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };

    let fixture = Fixture::create("journal-tests", "system-cli-enrollment").unwrap();
    let received = Arc::new(Mutex::new(Vec::<Value>::new()));
    let app = Router::new()
        .route("/v1/nodes/enroll", post(
            |State(received): State<Arc<Mutex<Vec<Value>>>>, Json(body): Json<Value>| async move {
                received.lock().unwrap().push(body);
                (StatusCode::FORBIDDEN, Json(json!({
                    "code": "system_enrollment_probe",
                    "message": "recorder refuses before identity",
                })))
            },
        ))
        .with_state(received.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    let service = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    for (flag, version, _) in MODES.into_iter().filter(|(_, _, fresh)| *fresh) {
        let path = settings(&fixture, version);
        let mut cmd = command(&fixture, flag, &path);
        enrollment(&mut cmd).args(["--server", &server]);
        let mut cmd = tokio::process::Command::from(cmd);
        cmd.kill_on_drop(true);
        let output = tokio::time::timeout(Duration::from_secs(15), cmd.output())
            .await
            .unwrap()
            .unwrap();
        let text = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(1), "{text}");
        assert!(text.contains("system_enrollment_probe"), "{text}");
        untouched(&fixture);
    }
    service.abort();
    assert!(service.await.unwrap_err().is_cancelled());
    let bodies = received.lock().unwrap();
    assert_eq!(bodies.len(), 2);
    for (index, body) in bodies.iter().enumerate() {
        assert_eq!(body["provider"], "system-trust");
        assert_eq!(body["model"], "operator-profile");
        assert_eq!(body["harness"], "codex-0.160.0-serial-task");
        let config = &body["config"];
        assert_eq!(
            config["mode"],
            ["guest_system_task", "guest_system_context_task"][index]
        );
        assert_eq!(config["version"], index + 3);
        assert_eq!(config["input_version"], index + 1);
        assert_eq!(config["requires_thread_inspect"], index == 1);
        assert_eq!(config["requires_channel_version"], 9);
        assert_eq!(config["lineage"], "configured-only");
        assert_eq!(config["transport"], "system-trust");
        assert_eq!(config["turn"]["lifetime_ms"], 25000);
        assert_eq!(config["call_lifetime_ms"], 5000);
        assert!(!config.to_string().contains("unopened"));
    }
}
