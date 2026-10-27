//! Selected original Node/native preparation; execution remains separately gated.
use super::*;
use reasonbraid_node::{HostBudgetLimits, HostGuestCallPolicy, HostGuestConfig};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::Instant;

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

fn private_file(path: &Path, value: &Value) {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(&serde_json::to_vec(value).unwrap()).unwrap();
}

#[tokio::test]
#[ignore = "native calibrated macOS arm64, held guest assets/artifacts and installed public runtime; no VM/provider grant"]
async fn bound_guest_native_original_source_preparation_and_pregrant_stop() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_GUEST_ARTIFACTS")
        .expect("select repository-relative qualified guest artifacts explicitly");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    assert!(
        assets
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != ".."),
        "native asset configuration must remain repository-relative"
    );
    let stub = StubControlPlane::start().await;
    let limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        },
        8192,
        32768,
    )
    .unwrap();
    let (fixture, node, local, turn) =
        host_calls::active_with_limits(&stub, "native-guest-prepare", limits).await;
    let original = turn.scope().clone();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(
        &fixture,
        Some(
            b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n",
        ),
    );
    // Only this helper's fresh synthetic key is removed. Readiness must not
    // require credential access, and no provider grant is issued by this test.
    let key = fixture.join("secrets/api-key.json");
    let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
    assert!(synthetic["value"]
        .as_str()
        .unwrap()
        .starts_with("synthetic-node-"));
    std::fs::remove_file(&key).unwrap();
    let attempts = fixture.join("runtime-attempts");
    std::fs::create_dir(&attempts).unwrap();
    std::fs::set_permissions(&attempts, std::fs::Permissions::from_mode(0o700)).unwrap();
    let profile = fixture.join("runtime.json");
    private_file(
        &profile,
        &json!({
            "version":1,"profile":"codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
            "assets":assets,"attempts":relative(&root,&attempts)
        }),
    );
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = HostGuestConfig::new(&relative(&root, &profile), &artifacts, port, 15000).unwrap();
    let sources = config.prepare_source_broker_sources().unwrap();
    let prepared = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        HostBudgetLimits::new(
            BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(10),
                output_tokens: Some(10),
                wall_clock_seconds: Some(10),
            },
            4096,
            16384,
        )
        .unwrap(),
        2000,
    )
    .unwrap();
    let worker = prepared
        .launch_source_broker(
            policy,
            relative(&root, &fixture.join("attempts/worker/certificate.pem")),
            Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    assert_eq!(
        worker.receive_ready().unwrap().scope_id(),
        original.scope_id
    );
    assert!(!worker.execution_grant_published());
    assert!(worker.received_broker_call().is_none());
    assert!(worker.received_execution_observation().is_none());
    worker.cancel_guest();
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    let status = stopped.exit_status().unwrap();
    assert!(status.success(), "original pre-grant source exit: {status}");
    assert_eq!(stopped.readiness().unwrap().scope_id(), original.scope_id);
    assert!(!stopped.execution_grant_published());
    assert!(stopped.broker_call().is_none());
    assert!(stopped.execution_observation().is_none());
    assert!(!key.exists());
    let active = stopped.into_turn();
    assert_eq!(active.scope().scope_id, original.scope_id);
    assert_eq!(active.scope().binding, original.binding);
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    println!("original Node/protected source readiness/pre-grant EOF/direct wait consumed; key absent, no execution grant or accounting release");
}
