//! Selected original Node/native source controls; trusted opt-in stays separately gated.
use super::*;
use reasonbraid_node::{
    GuestSourceCallCustody, GuestSourceCallPhase, HostBudgetLimits, HostCallEvent,
    HostGuestCallPolicy, HostGuestConfig,
};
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

fn native_config(fixture: &Fixture, port: u16, lifetime_ms: u64) -> HostGuestConfig {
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
    let root = reasonbraid_core::repository_root().unwrap();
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
    HostGuestConfig::new(&relative(&root, &profile), &artifacts, port, lifetime_ms).unwrap()
}

#[tokio::test]
#[ignore = "native calibrated macOS arm64, held guest assets/artifacts and installed public runtime; no VM/provider grant"]
async fn bound_guest_native_original_source_preparation_and_pregrant_stop() {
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
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = native_config(&fixture, port, 15000);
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

#[tokio::test]
#[ignore = "actual calibrated macOS arm64 Node/VM/source/TLS fixture; protected artifacts and synthetic key only"]
async fn bound_guest_native_original_vm_source_exchange_and_stopped_fact() {
    native_exchange(None).await;
}

#[tokio::test]
#[ignore = "actual original Node/VM/source clock scheduling and synthetic TLS; selected native artifacts required"]
async fn bound_guest_native_original_source_clock() {
    if let Ok(mode) = std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        assert!(matches!(mode.as_str(), "positive" | "cancel" | "late"));
        native_exchange(Some(&mode)).await;
        return;
    }
    let root = reasonbraid_core::repository_root().unwrap();
    let python = std::process::Command::new("python3")
        .args(["-I", "-B", "-S", "-c", "import sys; print(sys.executable)"])
        .output()
        .unwrap();
    assert!(python.status.success());
    let python = String::from_utf8(python.stdout).unwrap();
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\\''"));
    let path = std::env::var_os("PATH").unwrap();
    for mode in ["positive", "cancel", "late"] {
        let wrapper = Fixture::create("native-clock", mode).unwrap();
        let pid_file = wrapper.join("source.pid");
        let interpreter = wrapper.join("python3");
        let script = format!(
            "#!/bin/sh\nset -eu\numask 077\ncase \"${{4-}}\" in\n\
             */harness_source_fixture_worker.py)\n\
             task_root=${{4%/scripts/harness_source_fixture_worker.py}}\n\
             set -C\nprintf '%s %s\\n' \"$$\" \"$PPID\" > \"$task_root\"/{}\n\
             sleep 0.75\n;;\nesac\nexec {} \"$@\"\n",
            quote(&relative(&root, &pid_file)),
            quote(python.trim()),
        );
        std::fs::write(&interpreter, script).unwrap();
        std::fs::set_permissions(&interpreter, std::fs::Permissions::from_mode(0o700)).unwrap();
        let isolated_path = std::env::join_paths(
            std::iter::once(wrapper.path().to_path_buf()).chain(std::env::split_paths(&path)),
        )
        .unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "guest_native::bound_guest_native_original_source_clock",
                "--ignored",
                "--nocapture",
            ])
            .current_dir(&root)
            .env("PATH", isolated_path)
            .env("REASONBRAID_SOURCE_CLOCK_CHILD", mode)
            .env("REASONBRAID_SOURCE_CLOCK_PID", relative(&root, &pid_file))
            .status()
            .unwrap();
        assert!(status.success(), "native clock arm {mode}: {status}");
    }
}

// The test-only interpreter records its own PID immediately before exec. The
// Node retains that exact unreaped Child until source.finish() below, so the PID
// cannot be recycled. Resume on unwind before any original source owner drops.
struct PausedSource(rustix::process::Pid);
impl PausedSource {
    fn stop(root: &Path) -> Self {
        let path = std::env::var("REASONBRAID_SOURCE_CLOCK_PID").unwrap();
        let raw = std::fs::read_to_string(root.join(path)).unwrap();
        let ids: Vec<i32> = raw
            .split_whitespace()
            .map(|id| id.parse().unwrap())
            .collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(u32::try_from(ids[1]).unwrap(), std::process::id());
        let pid = rustix::process::Pid::from_raw(ids[0]).unwrap();
        let paused = Self(pid);
        rustix::process::kill_process(pid, rustix::process::Signal::STOP).unwrap();
        let until = Instant::now() + Duration::from_secs(1);
        loop {
            let observed = std::process::Command::new("ps")
                .args(["-o", "state=", "-p", &ids[0].to_string()])
                .output()
                .unwrap();
            assert!(observed.status.success());
            if String::from_utf8(observed.stdout).unwrap().contains('T') {
                break;
            }
            assert!(Instant::now() < until, "actual source must be stopped");
            std::thread::sleep(Duration::from_millis(5));
        }
        paused
    }
}
impl Drop for PausedSource {
    fn drop(&mut self) {
        rustix::process::kill_process(self.0, rustix::process::Signal::CONT)
            .expect("resume original source before its owner can wait");
    }
}

async fn native_exchange(clock: Option<&str>) {
    let stub = StubControlPlane::start().await;
    // The pinned SDK omits max_output_tokens; the existing validator supplies
    // its documented 2048 default. This reservation covers that default without
    // changing production normalization or cap predicates.
    let reservation = BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(8192),
        output_tokens: Some(8192),
        wall_clock_seconds: Some(60),
    };
    let root_limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(4096),
            output_tokens: Some(4096),
            wall_clock_seconds: Some(30),
        },
        262144,
        262144,
    )
    .unwrap();
    let (fixture, node, local, turn) = host_calls::active_with_budgets(
        &stub,
        "native-guest-source",
        reservation.clone(),
        root_limits,
    )
    .await;
    let scope = turn.scope().scope_id.clone();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(&fixture, None);
    // This trusted fixture baseline is not the guest's eventual canonical body.
    // The independent server observation is compared to the original Call hash.
    for path in [
        fixture.join("provider.json"),
        fixture.join("attempts/worker/request.json"),
    ] {
        let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["model"] = json!("reasonbraid-probe-model");
        std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
    }
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready", "sanitized TLS startup: {ready}");
    let provider_port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let canary = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(&fixture, canary.local_addr().unwrap().port(), 18000);
    let prepared = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(config.prepare_source_broker_sources().unwrap())
        .unwrap();
    let call_limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2048),
            output_tokens: Some(2048),
            wall_clock_seconds: Some(10),
        },
        131072,
        131072,
    )
    .unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        provider_port,
        call_limits,
        if clock.is_some() { 3000 } else { 2000 },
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
    assert_eq!(worker.receive_ready().unwrap().scope_id(), scope);
    worker.grant_execution().await.unwrap();
    let offered = worker.receive_broker_call().unwrap();
    assert_eq!(offered.scope_id(), scope);
    let request_digest = offered.request_sha256().to_owned();
    let mut source = worker.prepare_source_call();
    assert_eq!(
        source.reserve().await,
        GuestSourceCallPhase::InputReady,
        "original reservation error: {}",
        source
            .reservation_error()
            .map(ToString::to_string)
            .unwrap_or_else(|| "none".into())
    );
    let call_id = match source.custody() {
        GuestSourceCallCustody::Input(input) => input.hold().call_id.clone(),
        _ => unreachable!("actual input phase checked"),
    };
    let source_preparation_started = Instant::now();
    assert_eq!(
        source.prepare(),
        GuestSourceCallPhase::Prepared,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.launch(),
        GuestSourceCallPhase::Running,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.receive_ready(),
        GuestSourceCallPhase::Ready,
        "{:?}",
        source.custody()
    );
    let paused = (clock == Some("late")).then(|| PausedSource::stop(&root));
    let cancelled = clock == Some("cancel");
    if !cancelled {
        assert_eq!(
            source.grant().await,
            GuestSourceCallPhase::Granted,
            "{:?}",
            source.custody()
        );
    }
    if cancelled || paused.is_some() {
        if let Some(paused) = paused {
            let after_original_cut = source_preparation_started + Duration::from_millis(3100);
            std::thread::sleep(after_original_cut.saturating_duration_since(Instant::now()));
            let pid = paused.0;
            drop(paused);
            // Keep original control alive while the actual resumed worker redeems
            // queued bytes. This is deliberately later than the Node source cut,
            // but earlier than the old consumer's startup-shifted local cut.
            let until = Instant::now() + Duration::from_secs(2);
            loop {
                let observed = std::process::Command::new("ps")
                    .args([
                        "-o",
                        "state=",
                        "-p",
                        &pid.as_raw_nonzero().get().to_string(),
                    ])
                    .output()
                    .unwrap();
                assert!(observed.status.success());
                if String::from_utf8(observed.stdout).unwrap().contains('Z') {
                    break;
                }
                assert!(Instant::now() < until, "source must exit before parent EOF");
                std::thread::sleep(Duration::from_millis(10));
            }
            println!(
                "original source exited before parent EOF after {:?} from preparation",
                source_preparation_started.elapsed()
            );
        }
        let phase = source.finish();
        assert_eq!(
            phase,
            GuestSourceCallPhase::Stopped,
            "{:?}",
            source.custody()
        );
        assert_eq!(
            source.record_fact().await,
            GuestSourceCallPhase::FactRecorded
        );
        if cancelled {
            assert!(matches!(
                source.recorded_fact().unwrap().event,
                HostCallEvent::Unused { .. }
            ));
        } else {
            assert!(matches!(
                source.recorded_fact().unwrap().event,
                HostCallEvent::OutcomeUnknown { .. }
            ));
        }
        drop(source);
        let stopped = worker.finish().unwrap();
        assert!(stopped.exit_status().is_some());
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
        let finished = tls.finish();
        assert_eq!(finished["state"]["threads_consumed"], true);
        assert_eq!(finished["state"]["handler_errors"], 0);
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        assert_eq!(facts.len(), if cancelled { 1 } else { 2 });
        if !cancelled {
            assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
        }
        for request in finished["state"]["requests"].as_array().unwrap() {
            assert_eq!(request["body_sha256"], request_digest);
            assert_eq!(request["authorization_matches"], true);
            assert_eq!(request["tls"], "TLSv1.3");
        }
        println!(
            "original source clock arm {clock:?} TLS facts: {}",
            finished
        );
        assert!(
            finished["state"]["requests"].as_array().unwrap().is_empty(),
            "a queued original grant must not permit POST beyond the original source cut"
        );
        return;
    }
    assert_eq!(
        source.receive_completion(),
        GuestSourceCallPhase::CompletionReceived,
        "{:?}",
        source.custody()
    );
    let completed = source.completion().unwrap();
    assert_eq!(completed.calls(), 1);
    assert_eq!(completed.input_tokens(), Some(1));
    assert_eq!(completed.output_tokens(), Some(1));
    assert_eq!(
        source.finish(),
        GuestSourceCallPhase::Stopped,
        "{:?}",
        source.custody()
    );
    assert_eq!(
        source.record_fact().await,
        GuestSourceCallPhase::FactRecorded,
        "{:?}",
        source.custody()
    );
    assert!(matches!(
        source.recorded_fact().unwrap().event,
        HostCallEvent::Completed { .. }
    ));
    drop(source); // actual provider loans end before exclusive guest finish
    let observed = worker.receive_execution_observation().unwrap();
    assert_eq!(observed.child_outcome(), "completed");
    assert_eq!(observed.child_exit(), 0);
    assert!(observed.direct_child_reaped());
    assert!(observed.group_signals_confirmed());
    assert!(observed.output_complete());
    assert!(observed.input_reverified());
    assert!(observed.original_deadline_applied());
    assert!(observed.broker_response_delivered());
    assert!(!observed.launch_qualified());
    let stopped = worker.finish().unwrap();
    let exit = stopped.exit_status().unwrap();
    assert!(exit.success(), "original guest/source exit: {exit}");
    assert!(stopped.execution_observation().is_some());
    let active = stopped.into_turn();
    assert_eq!(active.scope().scope_id, scope);
    let finished = tls.finish();
    assert_eq!(finished["phase"], "stopped");
    let state = &finished["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    let requests = state["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    for key in [
        "path_matches",
        "host_matches",
        "content_type_matches",
        "authorization_matches",
    ] {
        assert_eq!(request[key], true, "actual request {key}");
    }
    assert_eq!(request["tls"], "TLSv1.3");
    assert_eq!(request["credential_in_body"], false);
    assert_eq!(request["body_sha256"], request_digest);
    let facts = node.journal().host_call_facts(&call_id).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
    assert!(matches!(facts[1].event, HostCallEvent::Completed { .. }));
    assert_eq!(local.consumed().await, reservation);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    println!("original Node/VM/Call/eight-right source/TLS/body/FIFO/observations/direct waits/source fact consumed; synthetic only, outer charge retained");
}
