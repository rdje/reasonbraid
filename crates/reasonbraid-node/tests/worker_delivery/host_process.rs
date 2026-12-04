//! Actual fixed worker process/EOF, without a provider grant or TLS/model call.
use super::*;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::fs::OpenOptions;
use std::fs::{self, DirBuilder};
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::io::Write;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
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
    assert!(worker
        .grant(Instant::now() + Duration::from_secs(1))
        .await
        .is_err());
    assert!(worker.grant_attempted());
    assert!(worker.dispatch_fact().is_none());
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
    assert_private_empty_cache(&fixture.join("worker"));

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

pub(super) fn assert_private_empty_cache(work: &std::path::Path) {
    let entries: Vec<_> = fs::read_dir(work)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1);
    let cache = &entries[0];
    assert!(cache
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("python-cache-"));
    let metadata = fs::symlink_metadata(cache).unwrap();
    assert!(metadata.is_dir());
    assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
    assert_eq!(metadata.uid(), rustix::process::geteuid().as_raw());
    assert_eq!(metadata.dev(), fs::metadata(work).unwrap().dev());
    assert_eq!(fs::read_dir(cache).unwrap().count(), 0);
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
pub(super) fn native_inputs(fixture: &Fixture, certificate: Option<&[u8]>) -> usize {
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
    if let Some(certificate) = certificate {
        write(&attempt.join("certificate.pem"), certificate);
    }
    request.len()
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn native_config(fixture: &Fixture, port: u16) -> (HostFixtureConfig, usize) {
    let request_bytes = native_inputs(
        fixture,
        Some(b"-----BEGIN CERTIFICATE-----\nsynthetic fixture only\n-----END CERTIFICATE-----\n"),
    );
    let attempt = fixture.join("attempts/worker");
    let cfg = HostFixtureConfig::new(
        &relative(&fixture.join("provider.json")),
        &relative(&attempt),
        port,
        5000,
    )
    .unwrap();
    (cfg, request_bytes)
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
#[ignore = "native fixed exact macOS27.0/27.0.1 arm64 Python/provider-curl profile; requalify host before explicit run"]
async fn bound_host_fixture_process_actual_private_readiness_and_eof_reap_without_dispatch() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) =
        host_calls::active_with_limits(&stub, "fixed-process-native", limits(2, 8192, 32768)).await;
    let (cfg, request_bytes) = native_config(&fixture, 12345);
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
    assert_eq!(ready.request_bytes(), request_bytes as u64);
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
        fs::read_dir(fixture.join("attempts/worker"))
            .unwrap()
            .count(),
        2,
        "session creates no extra files"
    );
    println!(
        "actual fixed worker readiness and parent EOF/reap consumed; no provider dispatch API used"
    );
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
#[ignore = "native exact calibrated macOS arm64 fixed worker; synthetic inputs, owned HTTP target, no valid TLS/model"]
async fn bound_host_fixture_process_grant_marker_once_and_fresh_refusal() {
    for case in ["grant-ok", "grant-closed", "grant-expired"] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, turn) =
            host_calls::active_with_limits(&stub, case, limits(2, 8192, 32768)).await;
        // Any attempted transport can reach only this owned plain HTTP stub.
        // Its invalid synthetic CA cannot establish provider TLS or a model POST.
        let port = stub.base_url().rsplit(':').next().unwrap().parse().unwrap();
        let (cfg, _) = native_config(&fixture, port);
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
        worker.receive_ready().unwrap();
        assert!(!worker.grant_attempted());
        assert!(worker.dispatch_fact().is_none());
        assert!(node
            .journal()
            .host_call_facts(&id)
            .await
            .unwrap()
            .is_empty());
        if case == "grant-closed" {
            node.journal()
                .close_host_budget_scope(&turn.scope().scope_id, UtcTimestamp::now())
                .await
                .unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(1);
        let result = worker
            .grant(if case == "grant-expired" {
                Instant::now()
            } else {
                deadline
            })
            .await;
        assert!(worker.grant_attempted());
        if case == "grant-ok" {
            result.unwrap();
            assert_eq!(
                worker.dispatch_fact().unwrap().event,
                reasonbraid_node::HostCallEvent::Dispatch
            );
            assert!(
                worker.grant(deadline).await.is_err(),
                "no second grant or marker"
            );
        } else {
            assert!(result.is_err());
            assert!(worker.dispatch_fact().is_none());
        }
        let stopped = worker.finish().unwrap();
        assert!(stopped.exit_status().is_some());
        assert!(stopped.grant_attempted());
        assert_eq!(stopped.hold().call_id, id);
        let facts = node.journal().host_call_facts(&id).await.unwrap();
        assert_eq!(facts.len(), usize::from(case == "grant-ok"));
        assert_eq!(stopped.dispatch_fact().is_some(), case == "grant-ok");
        drop(stopped);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert_eq!(
            fs::read_dir(fixture.join("attempts/worker"))
                .unwrap()
                .count(),
            2
        );
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
#[ignore = "native calibrated macOS fixed worker; synthetic invalid CA and owned HTTP only"]
async fn bound_host_fixture_resolution_original_stopped_unused_unknown_and_replay() {
    for granted in [false, true] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, turn) =
            host_calls::active_with_limits(&stub, "stopped-resolution", limits(2, 8192, 32768))
                .await;
        let port = stub.base_url().rsplit(':').next().unwrap().parse().unwrap();
        let (config, _) = native_config(&fixture, port);
        let pending = turn.reserve_call(limits(1, 4096, 16384)).await.unwrap();
        let id = pending.hold().call_id.clone();
        let mut worker = pending
            .prepare_control()
            .unwrap()
            .prepare_fixture(config)
            .unwrap()
            .launch(Instant::now() + Duration::from_secs(5))
            .unwrap();
        worker.receive_ready().unwrap();
        if granted {
            worker
                .grant(Instant::now() + Duration::from_secs(1))
                .await
                .unwrap();
        }
        let mut stopped = worker.finish().unwrap();
        assert!(stopped.resolved_fact().is_none());
        let before = node.journal().host_call_facts(&id).await.unwrap();
        assert_eq!(
            before.len(),
            usize::from(granted),
            "cleanup alone never resolves accounting"
        );
        node.journal()
            .close_host_budget_scope(&turn.scope().scope_id, UtcTimestamp::now())
            .await
            .unwrap();
        let first = stopped.resolve().await.unwrap().clone();
        if granted {
            assert!(matches!(
                first.event,
                reasonbraid_node::HostCallEvent::OutcomeUnknown { .. }
            ));
        } else {
            assert!(matches!(
                first.event,
                reasonbraid_node::HostCallEvent::Unused { .. }
            ));
        }
        let second = stopped.resolve().await.unwrap();
        assert_eq!(second.sequence, first.sequence);
        assert_eq!(second.recorded_at, first.recorded_at);
        assert_eq!(second.event, first.event);
        assert_eq!(
            node.journal().host_call_facts(&id).await.unwrap().len(),
            if granted { 2 } else { 1 }
        );
        drop(stopped);
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}
