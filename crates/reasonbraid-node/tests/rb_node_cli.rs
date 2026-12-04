//! Channel7 removes the retired `--node-secret` argument. Both served versions
//! use workload certificates; old scripts must drop the flag before upgrading.

use std::process::Command;

use reasonbraid_core::fixture::Fixture;

const BIN: &str = env!("CARGO_BIN_EXE_rb-node");

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "rb_node_cli/task_mode.rs"]
mod task_mode;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "rb_node_cli/context_mode.rs"]
mod context_mode;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "rb_node_cli/system_task_mode.rs"]
mod system_task_mode;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "rb_node_cli/mailbox_mode.rs"]
mod mailbox_mode;

/// What `rb-node` writes to stderr when started on an empty journal directory
/// with `extra` arguments. With no enrolment token it has no workload
/// certificate, so it stops before any connection, after reading its arguments.
fn stderr_of(fixture: &str, extra: &[&str]) -> String {
    let fixture = Fixture::create("journal-tests", fixture).expect("the fixture directory is new");
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(fixture.join("node.db"))
        .args(["--server", "http://127.0.0.1:9"])
        .args(["--node-id", "nod_00000000-0000-7000-8000-000000000661"])
        .args(["--fake-script", r#"[{"step":"complete"}]"#])
        .args(extra)
        .output()
        .expect("rb-node runs");
    let stderr = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    assert!(
        stderr.contains("missing cert.der"),
        "rb-node got past its arguments to the certificate: {stderr}"
    );
    stderr
}

#[test]
fn the_retired_node_secret_is_refused_during_argument_parsing() {
    let output = Command::new(BIN)
        .args(["--node-secret", "from-an-old-script"])
        .output()
        .expect("rb-node runs");
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("unexpected argument '--node-secret'"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("missing cert.der"),
        "no identity read: {stderr}"
    );
}

#[test]
fn without_the_flag_nothing_is_said_about_it() {
    let stderr = stderr_of("rb-node-no-secret", &[]);
    assert!(!stderr.contains("--node-secret"), "{stderr}");
}

#[test]
fn the_help_has_no_retired_secret_flag() {
    let output = Command::new(BIN)
        .arg("--help")
        .output()
        .expect("rb-node prints its help");
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(!help.contains("--node-secret"), "{help}");
    assert!(help.contains("--enroll-token"), "{help}");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn valid_identity() -> (Vec<u8>, Vec<u8>) {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["synthetic-node.invalid".into()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    (cert.der().to_vec(), key.serialize_der())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn offline_recovery_needs_only_the_journal_path_and_starts_no_worker() {
    let fixture = Fixture::create("journal-tests", "offline-identity").unwrap();
    let journal = fixture.join("node.db");
    let (cert, key) = valid_identity();
    reasonbraid_node::persist_workload_identity(&journal, &cert, &key).unwrap();
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(&journal)
        .args([
            "--recover-identity",
            "--server",
            "not-a-server-url",
            "--status-lookup",
            "not-json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("no network or provider started"));
    assert!(
        !journal.exists(),
        "offline recovery opens no journal or worker"
    );
    assert_eq!(std::fs::read(fixture.join("key.der")).unwrap(), key);
}

#[test]
fn offline_recovery_cannot_be_combined_with_enrollment() {
    let fixture = Fixture::create("journal-tests", "offline-enrollment-conflict").unwrap();
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(fixture.join("node.db"))
        .args(["--recover-identity", "--enroll-token", "synthetic-token"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be used with"));
    assert!(!fixture.join("cert.der").exists());
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn a_mixed_pair_is_refused_before_the_handshake_or_journal() {
    let fixture = Fixture::create("journal-tests", "mixed-identity").unwrap();
    let journal = fixture.join("node.db");
    let (cert, key) = valid_identity();
    let (_, foreign_key) = valid_identity();
    reasonbraid_node::persist_workload_identity(&journal, &cert, &key).unwrap();
    std::fs::write(fixture.join("key.der"), foreign_key).unwrap();
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(&journal)
        .args([
            "--node-id",
            "nod_00000000-0000-7000-8000-000000000422",
            "--fake-script",
            r#"[{"step":"complete"}]"#,
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("do not match"), "{stderr}");
    assert!(!stderr.contains("Channel(Http("), "no handshake: {stderr}");
    assert!(!journal.exists());
}

/// Drive the shipped enrollment writer with synthetic certificates, stopping
/// when the stub refuses the handshake. No provider or real credential is used.
#[cfg(any(target_os = "macos", target_os = "linux"))]
async fn enroll_into(dir: &std::path::Path, response: serde_json::Value) -> std::process::Output {
    use axum::{http::StatusCode, routing::post, Json, Router};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind the enrollment stub");
    let address = listener.local_addr().unwrap();
    let app = Router::new().route(
        "/v1/nodes/enroll",
        post(move || {
            let response = response.clone();
            async move { Json(response) }
        }),
    );
    let app = app.route(
        "/v1/nodes/handshake",
        post(|| async {
            (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "code": "enrollment_only_stub",
                    "message": "this fixture never admits channel work"
                })),
            )
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    // Change only the child's umask. Changing the test process would race every
    // other fixture; the binary and its arguments travel as literal argv.
    let mut command = tokio::process::Command::new("sh");
    command
        .kill_on_drop(true)
        .args(["-c", "umask 000; exec \"$@\"", "identity-probe"])
        .arg(BIN)
        .arg("--journal")
        .arg(dir.join("node.db"))
        .args(["--server", &format!("http://{address}")])
        .args(["--node-id", "nod_00000000-0000-7000-8000-000000000661"])
        .args(["--fake-script", r#"[{"step":"complete"}]"#])
        .args([
            "--enroll-token",
            "fixture-token",
            "--enroll-nonce",
            "fixture-nonce",
        ]);
    let output = tokio::time::timeout(std::time::Duration::from_secs(60), command.output()).await;
    server.abort();
    let _ = server.await;
    output
        .expect("enrollment finishes within 60 seconds")
        .expect("run the enrollment binary")
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn synthetic_identity() -> serde_json::Value {
    let (cert, key) = valid_identity();
    let hex = |bytes: &[u8]| {
        use std::fmt::Write;
        let mut encoded = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(encoded, "{byte:02x}").unwrap();
        }
        encoded
    };
    let (_, certificate) = x509_parser::parse_x509_certificate(&cert).unwrap();
    let response = reasonbraid_node::NodeEnrollResponse {
        node_id: "nod_00000000-0000-7000-8000-000000000661".into(),
        host_id: "synthetic-identity-host".into(),
        cert_der: hex(&cert),
        key_der: hex(&key),
        cert_fingerprint: "fixture".into(),
        cert_expires_at: reasonbraid_core::UtcTimestamp::from_unix_parts(
            certificate.validity().not_after.timestamp(),
            0,
        )
        .unwrap(),
        incarnation_id: None,
        extensions: None,
    };
    serde_json::to_value(response).expect("typed synthetic enrollment response")
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn invalid_or_mixed_enrollment_material_preserves_the_existing_identity() {
    for case in ["certificate", "key", "mismatch"] {
        let fixture = Fixture::create("journal-tests", "malformed-enrollment").unwrap();
        let (cert, key) = valid_identity();
        reasonbraid_node::persist_workload_identity(&fixture.join("node.db"), &cert, &key).unwrap();
        let mut response = synthetic_identity();
        match case {
            "certificate" => response["cert_der"] = serde_json::json!("00"),
            "key" => response["key_der"] = serde_json::json!("01"),
            "mismatch" => response["key_der"] = synthetic_identity()["key_der"].clone(),
            _ => unreachable!(),
        }
        let output = enroll_into(fixture.path(), response).await;
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("could not store the workload certificate"),
            "{case}: {stderr}"
        );
        assert_eq!(std::fs::read(fixture.join("cert.der")).unwrap(), cert);
        assert_eq!(std::fs::read(fixture.join("key.der")).unwrap(), key);
        assert!(!fixture.join(".rb-identity-pending").exists());
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn enrollment_keeps_identity_files_private_under_a_permissive_umask() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::create("journal-tests", "enrollment-private").unwrap();
    // Existing operator directories may be searchable/readable. They need not
    // be 0700, but other users must not be able to replace their entries.
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let response = synthetic_identity();
    let cert =
        reasonbraid_node::decode_identity_hex(response["cert_der"].as_str().unwrap()).unwrap();
    let key = reasonbraid_node::decode_identity_hex(response["key_der"].as_str().unwrap()).unwrap();
    let output = enroll_into(fixture.path(), response).await;
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("enrollment_only_stub"), "{stderr}");
    for (name, bytes) in [("cert.der", &cert[..]), ("key.der", &key[..])] {
        let path = fixture.join(name);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600,
            "{name} must be private before any bytes are written"
        );
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn enrollment_refuses_a_redirected_identity_without_touching_its_target() {
    use std::os::unix::fs::symlink;

    for name in ["cert.der", "key.der"] {
        let fixture = Fixture::create("journal-tests", "enrollment-symlink").unwrap();
        let target = fixture.join("unrelated-file");
        std::fs::write(&target, b"keep this file").unwrap();
        symlink(&target, fixture.join(name)).unwrap();
        let output = enroll_into(fixture.path(), synthetic_identity()).await;
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            std::fs::read(target).unwrap(),
            b"keep this file",
            "{name}: {stderr}"
        );
        assert!(
            stderr.contains("could not store the workload certificate"),
            "{stderr}"
        );
        assert!(!output.status.success());
        let other = if name == "cert.der" {
            "key.der"
        } else {
            "cert.der"
        };
        assert!(
            !fixture.join(other).exists(),
            "preflight both destinations: {stderr}"
        );
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn enrollment_refuses_an_identity_directory_other_users_can_write() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::create("journal-tests", "enrollment-directory").unwrap();
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
    let output = enroll_into(fixture.path(), synthetic_identity()).await;
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("could not store the workload certificate"),
        "{stderr}"
    );
    assert!(
        stderr.contains("not writable by group or others"),
        "{stderr}"
    );
    assert!(!fixture.join("cert.der").exists());
    assert!(!fixture.join("key.der").exists());
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn enrollment_refuses_inherited_acl_grants_before_writing() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::create("journal-tests", "enrollment-acl").unwrap();
    std::fs::set_permissions(fixture.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    // Native macOS chmod is a test-only OS dependency. A GNU chmod from PATH
    // does not implement this public ACL interface.
    assert!(Command::new("/bin/chmod")
        .args(["+a", "everyone allow read,file_inherit,directory_inherit"])
        .arg(fixture.path())
        .status()
        .unwrap()
        .success());
    let output = enroll_into(fixture.path(), synthetic_identity()).await;
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("could not store the workload certificate"),
        "{stderr}"
    );
    assert!(stderr.contains("no extended ACLs"), "{stderr}");
    assert!(
        std::fs::read_dir(fixture.path()).unwrap().next().is_none(),
        "refuse before creating any identity or staging file"
    );
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[tokio::test]
async fn enrollment_refuses_non_ascii_hex_without_panicking_or_writing_files() {
    let fixture = Fixture::create("journal-tests", "enrollment-hex").unwrap();
    let mut response = synthetic_identity();
    response["key_der"] = serde_json::json!("€0");
    let output = enroll_into(fixture.path(), response).await;
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains("panicked at"), "{stderr}");
    assert!(
        stderr.contains("could not store the workload certificate"),
        "{stderr}"
    );
    assert!(
        !fixture.join("cert.der").exists(),
        "validate both fields before writing"
    );
    assert!(!fixture.join("key.der").exists());
}
