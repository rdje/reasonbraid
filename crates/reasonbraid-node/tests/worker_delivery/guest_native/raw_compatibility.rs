//! Actual standalone raw mains; data constructors retain original Node custody.
//! This does not replace or qualify the managed launcher's source-origin path.
use super::*;

fn limits() -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(20),
            output_tokens: Some(20),
            wall_clock_seconds: Some(30),
        },
        8192,
        32768,
    )
    .unwrap()
}

fn probe(fixture: &Fixture, family: &str, frame: &[u8]) {
    let root = reasonbraid_core::repository_root().unwrap();
    let path = fixture.join("raw-preparation.frame");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    file.write_all(frame).unwrap();
    drop(file);
    let output = std::process::Command::new("python3")
        .args(["-I", "-B", "-S"])
        .arg(root.join("scripts/tests/raw_compatibility_mains.py"))
        .arg(family)
        .arg(relative(&root, &path))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{family}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let facts: Value = serde_json::from_slice(&output.stdout).unwrap();
    let cases = facts.as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for (case, mode) in cases
        .iter()
        .zip(["positive", "prepare-rights", "active-rights"])
    {
        assert_eq!(case["family"], family);
        assert_eq!(case["mode"], mode);
        assert_eq!(case["ready"], mode != "prepare-rights");
        assert_eq!(case["main_exit"], if mode == "positive" { 0 } else { 1 });
        assert_eq!(case["direct_child_consumed"], true);
        assert_eq!(case["test_reader_consumed"], true);
    }
    println!("standalone raw {family}: {facts}; actual unmodified mains/public frame data/isolated test reads/exact direct children, no managed launch origin or outer receipt");
}

#[tokio::test]
#[ignore = "actual three old raw CLI mains, native preparation inputs and isolated test reads; selected calibrated profile/artifacts required"]
async fn bound_original_raw_mains_preparation_and_refusal() {
    for family in ["fixture", "guest", "broker"] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, local, turn) =
            host_calls::active_with_limits(&stub, family, limits()).await;
        let scope = turn.scope().scope_id.clone();
        let root = reasonbraid_core::repository_root().unwrap();
        host_process::native_inputs(
            &fixture,
            Some(b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n"),
        );
        let provider = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let gateway = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        if family == "fixture" {
            let control = turn
                .reserve_call(host_calls::one())
                .await
                .unwrap()
                .prepare_control()
                .unwrap();
            let original = control.hold().clone();
            let payload = serde_json::to_vec(&json!({
                "protocol":1, "kind":"prepare", "scope_id":scope,
                "call_id":original.call_id,
                "profile":relative(&root, &fixture.join("provider.json")),
                "work":relative(&root, &fixture.join("attempts/worker")),
                "port":provider.local_addr().unwrap().port(), "lifetime_ms":5000,
            }))
            .unwrap();
            let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
            frame.extend(payload);
            probe(&fixture, family, &frame);
            assert_eq!(control.hold().call_id, original.call_id);
            assert!(node
                .journal()
                .host_call_facts(&original.call_id)
                .await
                .unwrap()
                .is_empty());
        } else {
            let config = native_config(&fixture, gateway.local_addr().unwrap().port(), 5000);
            let sources = if family == "guest" {
                config.prepare_sources().unwrap()
            } else {
                config.prepare_broker_sources().unwrap()
            };
            let prepared = turn
                .prepare_guest_control()
                .unwrap()
                .prepare_guest_worker(sources)
                .unwrap();
            let frame = if family == "guest" {
                prepared.preparation_frame().unwrap()
            } else {
                let policy = HostGuestCallPolicy::new(
                    &relative(&root, &fixture.join("provider.json")),
                    provider.local_addr().unwrap().port(),
                    host_calls::one(),
                    2000,
                )
                .unwrap();
                prepared
                    .broker_preparation_frame(
                        &policy,
                        &relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                    )
                    .unwrap()
            };
            probe(&fixture, family, &frame);
            assert_eq!(prepared.scope().scope_id, scope);
            prepared.check().unwrap();
        }
        for listener in [provider, gateway] {
            listener.set_nonblocking(true).unwrap();
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
        }
        assert_eq!(local.consumed().await, host_calls::parent());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
    }
}
