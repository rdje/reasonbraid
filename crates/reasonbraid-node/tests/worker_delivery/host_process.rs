//! Actual fixed worker process/EOF, without a provider grant or TLS/model call.
use super::*;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::fs::OpenOptions;
use std::fs::{self, DirBuilder};
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::os::unix::fs::OpenOptionsExt;
use std::time::Instant;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use reasonbraid_node::HostBudgetLimits;
use reasonbraid_node::HostFixtureConfig;

fn private(path: &std::path::Path) {
    DirBuilder::new().mode(0o700).create(path).unwrap();
}
fn relative(path: &std::path::Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}
fn config(fixture: &Fixture, lifetime: u64) -> HostFixtureConfig {
    HostFixtureConfig::new(
        &relative(&fixture.join("provider.json")),
        &relative(&fixture.join("worker")),
        12345,
        lifetime,
    )
    .unwrap()
}

#[tokio::test]
async fn bound_host_fixture_process_refusal_and_prestart_error_keep_original_custody() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) = host_calls::active(&stub, "fixed-process-refusal").await;
    private(&fixture.join("worker"));
    let control = turn
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let id = control.hold().call_id.clone();
    let prepared = control.prepare_fixture(config(&fixture, 2000)).unwrap();
    // Missing protected profile: the fixed actual child must refuse before any
    // public runtime/credential setup, never invent readiness from its exit.
    let mut worker = prepared
        .launch(Instant::now() + Duration::from_secs(5))
        .unwrap();
    assert_eq!(worker.hold().call_id, id);
    assert!(worker.receive_ready().is_err());
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
    assert!(stopped.readiness().is_none());
    assert_eq!(stopped.hold().call_id, id);
    drop(stopped);
    assert!(node
        .journal()
        .host_call_facts(&id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert_eq!(fs::read_dir(fixture.join("worker")).unwrap().count(), 0);

    let control = turn
        .reserve_call(host_calls::one())
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let second = control.hold().call_id.clone();
    let prepared = control.prepare_fixture(config(&fixture, 2000)).unwrap();
    let (_error, owner) = prepared.launch(Instant::now()).unwrap_err().into_parts();
    assert_eq!(owner.hold().call_id, second);
    let stopped = owner.finish().unwrap();
    assert!(!stopped.was_started());
    assert!(stopped.exit_status().is_none());
    drop(stopped);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node
        .journal()
        .host_call_facts(&second)
        .await
        .unwrap()
        .is_empty());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn write(path: &std::path::Path, value: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(value).unwrap();
    file.sync_all().unwrap();
}
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn limits(calls: u64, request: u64, response: u64) -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(calls),
            input_tokens: Some(10 * calls),
            output_tokens: Some(10 * calls),
            wall_clock_seconds: Some(if calls == 1 { 10 } else { 30 }),
        },
        request,
        response,
    )
    .unwrap()
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
#[ignore = "native fixed exact macOS27.0/27.0.1 arm64 Python/provider-curl profile; requalify host before explicit run"]
async fn bound_host_fixture_process_actual_private_readiness_and_eof_reap_without_dispatch() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) =
        host_calls::active_with_limits(&stub, "fixed-process-native", limits(2, 8192, 32768)).await;
    for name in ["worker", "secrets", "attempts"] {
        private(&fixture.join(name));
    }
    let attempt = fixture.join("attempts/worker");
    private(&attempt);
    let profile = json!({"version":1,"profile":"codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
        "endpoint":"https://provider.example.invalid/v1/responses","model":"operator-model",
        "credential":{"path":relative(&fixture.join("secrets/api-key.json")),"version":"key-v1"},
        "attempts":relative(&fixture.join("attempts")),"tls":{"minimum":"1.3","trust":"system"}});
    write(
        &fixture.join("provider.json"),
        &serde_json::to_vec(&profile).unwrap(),
    );
    write(
        &fixture.join("secrets/api-key.json"),
        &serde_json::to_vec(&json!({"kind":"api-key","version":"key-v1",
        "value":format!("synthetic-node-{}",uuid::Uuid::now_v7())}))
        .unwrap(),
    );
    let request = serde_json::to_vec(
        &json!({"model":"operator-model","input":[{"role":"user","content":"synthetic request"}],
        "tools":[],"stream":true,"store":false,"max_output_tokens":8}),
    )
    .unwrap();
    write(&attempt.join("request.json"), &request);
    write(
        &attempt.join("certificate.pem"),
        b"-----BEGIN CERTIFICATE-----\nsynthetic fixture only\n-----END CERTIFICATE-----\n",
    );
    let cfg = HostFixtureConfig::new(
        &relative(&fixture.join("provider.json")),
        &relative(&attempt),
        12345,
        5000,
    )
    .unwrap();
    let control = turn
        .reserve_call(limits(1, 4096, 16384))
        .await
        .unwrap()
        .prepare_control()
        .unwrap();
    let id = control.hold().call_id.clone();
    let mut worker = control
        .prepare_fixture(cfg)
        .unwrap()
        .launch(Instant::now() + Duration::from_secs(5))
        .unwrap();
    let ready = worker
        .receive_ready()
        .expect("actual qualified fixture must announce original readiness");
    assert_eq!(ready.request_bytes(), request.len() as u64);
    assert_eq!(ready.output_tokens(), 8);
    assert_eq!(ready.response_bytes(), 16384);
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
    assert!(stopped.readiness().is_some());
    assert_eq!(stopped.hold().call_id, id);
    drop(stopped);
    assert!(node
        .journal()
        .host_call_facts(&id)
        .await
        .unwrap()
        .is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert_eq!(local.consumed().await, host_calls::parent());
    assert_eq!(
        fs::read_dir(&attempt).unwrap().count(),
        2,
        "session creates no extra files"
    );
    println!(
        "actual fixed worker readiness and parent EOF/reap consumed; no provider dispatch API used"
    );
}
