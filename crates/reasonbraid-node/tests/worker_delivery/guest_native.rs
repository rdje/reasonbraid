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

#[path = "guest_native/action_failure.rs"]
mod action_failure;
#[path = "guest_native/actions.rs"]
mod actions;
#[path = "guest_native/authority.rs"]
mod authority;
#[path = "guest_native/custody.rs"]
mod custody;
#[path = "guest_native/fact_retry.rs"]
mod fact_retry;
#[path = "guest_native/legacy.rs"]
mod legacy;
#[path = "guest_native/mcp_refusal.rs"]
mod mcp_refusal;
#[path = "guest_native/outer.rs"]
mod outer;
#[path = "guest_native/policy.rs"]
mod policy;
#[path = "guest_native/prepare_thread.rs"]
mod prepare_thread;
#[path = "guest_native/raw_compatibility.rs"]
mod raw_compatibility;
#[path = "guest_native/redirect.rs"]
mod redirect;
#[path = "guest_native/sdk.rs"]
mod sdk;
#[path = "guest_native/sdk_conformance.rs"]
mod sdk_conformance;
#[path = "guest_native/sdk_lifecycle.rs"]
mod sdk_lifecycle;
#[path = "guest_native/serial.rs"]
mod serial;
#[path = "guest_native/serial_authority.rs"]
mod serial_authority;
#[path = "guest_native/serial_clock.rs"]
mod serial_clock;
#[path = "guest_native/serial_custody.rs"]
mod serial_custody;
#[path = "guest_native/serial_frame.rs"]
mod serial_frame;
#[path = "guest_native/serial_pending.rs"]
mod serial_pending;
#[path = "guest_native/serial_policy.rs"]
mod serial_policy;
#[path = "guest_native/serial_thread.rs"]
mod serial_thread;
#[path = "guest_native/serial_transport.rs"]
mod serial_transport;
#[path = "guest_native/serial_unknown.rs"]
mod serial_unknown;
#[path = "guest_native/serial_wait.rs"]
mod serial_wait;
#[path = "guest_native/system_boundary.rs"]
mod system_boundary;
#[path = "guest_native/system_call.rs"]
mod system_call;
#[path = "guest_native/system_call_dispatch.rs"]
mod system_call_dispatch;
#[path = "guest_native/system_call_launch.rs"]
mod system_call_launch;
#[path = "guest_native/system_call_prepare.rs"]
mod system_call_prepare;
#[path = "guest_native/system_child.rs"]
mod system_child;
#[path = "guest_native/system_consumed.rs"]
mod system_consumed;
#[path = "guest_native/system_fact.rs"]
mod system_fact;
#[path = "guest_native/system_grant.rs"]
mod system_grant;
#[path = "guest_native/system_input.rs"]
mod system_input;
#[path = "guest_native/system_prepare.rs"]
mod system_prepare;
#[path = "guest_native/system_receipt.rs"]
mod system_receipt;
#[path = "guest_native/system_retirement.rs"]
mod system_retirement;
#[path = "guest_native/system_serial_run.rs"]
mod system_serial_run;
#[path = "guest_native/system_task.rs"]
mod system_task;
#[path = "guest_native/system_task_driver.rs"]
mod system_task_driver;
#[path = "guest_native/system_task_sdk.rs"]
mod system_task_sdk;
#[path = "guest_native/system_task_work.rs"]
mod system_task_work;
#[path = "guest_native/system_task_worker.rs"]
mod system_task_worker;
#[path = "guest_native/task.rs"]
mod task;
#[path = "guest_native/task_cli.rs"]
mod task_cli;
#[path = "guest_native/task_cli_goal.rs"]
mod task_cli_goal;
#[path = "guest_native/task_cli_restart.rs"]
mod task_cli_restart;
#[path = "guest_native/task_completion.rs"]
mod task_completion;
#[path = "guest_native/task_conformance.rs"]
mod task_conformance;
#[path = "guest_native/task_driver.rs"]
mod task_driver;
#[path = "guest_native/task_image.rs"]
mod task_image;
#[path = "guest_native/task_input.rs"]
mod task_input;
#[path = "guest_native/task_prepare.rs"]
mod task_prepare;
#[path = "guest_native/task_refusal.rs"]
mod task_refusal;
#[path = "guest_native/task_sdk.rs"]
mod task_sdk;
#[path = "guest_native/task_source.rs"]
mod task_source;
#[path = "guest_native/task_work.rs"]
mod task_work;
#[path = "guest_native/task_worker_diagnostics.rs"]
mod task_worker_diagnostics;
#[path = "guest_native/task_worker_lifecycle.rs"]
mod task_worker_lifecycle;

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

fn ambient_canary(fixture: &Fixture) -> (std::fs::File, rustix::io::FdFlags) {
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(fixture.join("inherited-canary"))
        .unwrap();
    file.write_all(b"owned native descriptor canary\n").unwrap();
    let flags = rustix::io::fcntl_getfd(&file).unwrap();
    assert!(flags.contains(rustix::io::FdFlags::CLOEXEC));
    rustix::io::fcntl_setfd(&file, flags & !rustix::io::FdFlags::CLOEXEC).unwrap();
    (file, flags)
}

fn restore_canary_flags(file: &std::fs::File, original: rustix::io::FdFlags) {
    assert_eq!(
        rustix::io::fcntl_getfd(file).unwrap(),
        original & !rustix::io::FdFlags::CLOEXEC,
        "fixed exec must not change the parent's descriptor flags"
    );
    rustix::io::fcntl_setfd(file, original).unwrap();
}

fn observe_excluded_canary(fixture: &Fixture) {
    observe_excluded_canary_path(&fixture.join("inherited-canary"));
}

fn observe_excluded_canary_path(path: &Path) {
    let observed = std::process::Command::new("lsof")
        .args(["-n", "-P", "-t", "--"])
        .arg(path)
        .output()
        .unwrap();
    assert!(observed.status.success(), "owned-file observer must run");
    assert!(
        observed.stderr.is_empty(),
        "owned-file observer diagnostics"
    );
    let holders: std::collections::BTreeSet<u32> = String::from_utf8(observed.stdout)
        .unwrap()
        .split_whitespace()
        .map(|pid| pid.parse().unwrap())
        .collect();
    assert_eq!(
        holders,
        std::collections::BTreeSet::from([std::process::id()]),
        "only the original parent may hold its canary after fixed child readiness"
    );
    println!(
        "actual canary holders: original parent only; ready fixed child excludes the held file"
    );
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
    native_preparation(false).await;
}

#[tokio::test]
#[ignore = "selected actual Node/native ambient descriptor exclusion; no VM/provider grant"]
async fn bound_guest_native_original_descriptor_exclusion() {
    if native_canary_child("bound_guest_native_original_descriptor_exclusion", "broker") {
        native_preparation(true).await;
    }
}

// Ambient FD flags belong to a process. Mutate them only in an isolated exact
// test re-execution, so another concurrently selected test cannot inherit them.
fn native_canary_child(name: &str, kind: &str) -> bool {
    if std::env::var("REASONBRAID_NATIVE_CANARY_CHILD").as_deref() == Ok(kind) {
        return true;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("guest_native::{name}"),
            "--ignored",
            "--nocapture",
        ])
        .env("REASONBRAID_NATIVE_CANARY_CHILD", kind)
        .status()
        .unwrap();
    assert!(status.success(), "isolated native canary {kind}: {status}");
    false
}

const DELAYED_GUEST_LIFETIME_MS: u64 = 5000;

#[derive(Clone, Copy)]
enum GuestClockArm {
    InCut,
    Late,
}

#[derive(Clone, Copy)]
enum GuestBrokerRoute {
    OneCall,
    Serial,
}

async fn native_preparation(inherit_canary: bool) {
    native_preparation_case(inherit_canary, None, GuestBrokerRoute::OneCall).await;
}

async fn native_preparation_case(
    inherit_canary: bool,
    guest_clock: Option<GuestClockArm>,
    route: GuestBrokerRoute,
) {
    native_preparation_custody(inherit_canary, guest_clock, route, false).await;
}

async fn native_preparation_custody(
    inherit_canary: bool,
    guest_clock: Option<GuestClockArm>,
    route: GuestBrokerRoute,
    expect_ready_timeout: bool,
) {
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
    let config = native_config(
        &fixture,
        port,
        if guest_clock.is_some() {
            DELAYED_GUEST_LIFETIME_MS
        } else {
            15000
        },
    );
    let sources = match route {
        GuestBrokerRoute::OneCall => config.prepare_source_broker_sources().unwrap(),
        GuestBrokerRoute::Serial => config.prepare_serial_broker_sources().unwrap(),
    };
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
        if matches!(guest_clock, Some(GuestClockArm::InCut)) {
            DELAYED_GUEST_LIFETIME_MS
        } else {
            2000
        },
    )
    .unwrap();
    // Only this test's held file loses CLOEXEC for the original spawn. Keep it
    // alive until exact child cleanup, then verify its bytes remain unchanged.
    let canary_path = fixture.join("inherited-canary");
    let canary = inherit_canary.then(|| ambient_canary(&fixture));
    let launch_requested = Instant::now();
    let spawn_observer = guest_clock.map(|_| {
        let path = root.join(std::env::var("REASONBRAID_SOURCE_CLOCK_PID").unwrap());
        assert!(
            !path.try_exists().unwrap(),
            "fresh original wrapper observation"
        );
        std::thread::spawn(move || {
            let until = launch_requested + Duration::from_secs(5);
            loop {
                if path.try_exists().unwrap() {
                    return Instant::now();
                }
                assert!(Instant::now() < until, "original wrapper must start");
                std::thread::sleep(Duration::from_millis(2));
            }
        })
    });
    let launched = match route {
        GuestBrokerRoute::OneCall => {
            prepared
                .launch_source_broker(
                    policy,
                    relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                    Instant::now() + Duration::from_secs(5),
                )
                .await
        }
        GuestBrokerRoute::Serial => {
            prepared
                .launch_serial_broker(
                    policy,
                    relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                    Instant::now() + Duration::from_secs(5),
                )
                .await
        }
    };
    let original_spawn_observed = spawn_observer.map(|observer| {
        let observed = observer.join().unwrap();
        assert!(
            observed.duration_since(launch_requested) < Duration::from_millis(500),
            "spawn observation must precede the fixed2s interpreter delay"
        );
        observed
    });
    if let Some((file, flags)) = &canary {
        restore_canary_flags(file, *flags);
    }
    let (worker, readiness, launch_succeeded) = match launched {
        Ok(worker) => {
            let ready = worker
                .receive_ready()
                .map(|ready| ready.scope_id().to_owned());
            println!("actual original inherited-canary={inherit_canary} readiness: {ready:?}");
            (worker, ready, true)
        }
        Err(error) => {
            let (cause, worker) = error.into_parts();
            println!("actual original inherited-canary={inherit_canary} launch refusal: {cause}");
            (worker, Err(cause), false)
        }
    };
    let ready = readiness.is_ok();
    let readiness_observed_after = launch_requested.elapsed();
    let mut vm_observed_at = None;
    let observed_vm = if let Some(arm) = guest_clock {
        // These original configured bounds ensure5s guest time dominates the
        // root here, and begin() follows launch_requested. This is a lower
        // bound for the in-cut observer, separate from the late upper bound.
        assert_eq!(
            worker.turn().scope().limits.dimensions().wall_clock_seconds,
            Some(30)
        );
        assert!(worker.turn().elapsed() < Duration::from_secs(25));
        assert!(ready, "original guest clock arm requires readiness");
        let pid = original_clock_child_pid(&root);
        println!(
            "original guest clock ready at {:?} after launch request",
            launch_requested.elapsed()
        );
        let paused = matches!(arm, GuestClockArm::Late).then(|| PausedChild::stop(&root));
        if paused.is_some() {
            // A stopped original child cannot redeem this queued grant. Publish
            // while Node time is live, before slow whole-host process inventory.
            worker.grant_execution().await.unwrap();
            assert!(
                guest_vm_children(pid).is_empty(),
                "no VM before stopped child redeems grant"
            );
        } else {
            assert!(
                guest_vm_children(pid).is_empty(),
                "no VM before original grant"
            );
            worker.grant_execution().await.unwrap();
        }
        if let Some(paused) = paused {
            // Original Node begin() precedes wrapper PID-file creation. The
            // observed spawn bounds its cut independently of a launch method
            // that may wait for a clock preface before returning.
            let after_cut = original_spawn_observed.unwrap()
                + Duration::from_millis(DELAYED_GUEST_LIFETIME_MS + 100);
            std::thread::sleep(after_cut.saturating_duration_since(Instant::now()));
            drop(paused); // Resume exact still-owned child before any wait.
        }
        let observed = observe_guest_vm(pid, Instant::now() + Duration::from_secs(2));
        vm_observed_at = Some(Instant::now());
        println!("original guest clock late={} actual VM children={observed:?}; parent/control/root held",
                 matches!(arm, GuestClockArm::Late));
        observed
    } else {
        Vec::new()
    };
    assert_eq!(worker.execution_grant_published(), guest_clock.is_some());
    assert!(worker.received_broker_call().is_none());
    assert!(worker.received_execution_observation().is_none());
    if inherit_canary && ready {
        observe_excluded_canary(&fixture);
    }
    worker.cancel_guest();
    let stopped = worker.finish().unwrap();
    assert!(stopped.was_started());
    let status = stopped.exit_status().unwrap();
    if expect_ready_timeout {
        assert!(
            launch_succeeded,
            "timeout must be in Ready collection, not launch"
        );
        assert!(!ready && stopped.readiness().is_none());
        assert_eq!(
            readiness.as_ref().unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        assert!(readiness_observed_after >= Duration::from_secs(5));
        assert!(readiness_observed_after < Duration::from_secs(10));
        assert!(
            status.code().is_some(),
            "actual direct-child status required"
        );
        println!("original Ready timeout retained through actual finish: {readiness:?}, after={readiness_observed_after:?}, child={status}");
    } else if guest_clock.is_none() {
        assert!(ready, "normal original readiness required");
        assert!(status.success(), "original pre-grant source exit: {status}");
        assert_eq!(stopped.readiness().unwrap().scope_id(), original.scope_id);
    }
    assert_eq!(stopped.execution_grant_published(), guest_clock.is_some());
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
    if inherit_canary {
        assert_eq!(
            std::fs::read(&canary_path).unwrap(),
            b"owned native descriptor canary\n"
        );
        assert!(
            ready,
            "excluded ambient descriptor must allow original readiness"
        );
        let (file, flags) = canary.as_ref().unwrap();
        assert_eq!(rustix::io::fcntl_getfd(file).unwrap(), *flags);
    }
    if let Some(arm) = guest_clock {
        for pid in &observed_vm {
            let remaining = std::process::Command::new("ps")
                .args(["-o", "comm=", "-p", &pid.to_string()])
                .output()
                .unwrap();
            assert_eq!(
                remaining.status.code(),
                Some(1),
                "observed late VM must be gone after original broker cleanup"
            );
            assert!(
                remaining.stdout.is_empty() && remaining.stderr.is_empty(),
                "native stopped-VM observer failed"
            );
        }
        println!("original guest clock direct wait/root/empty facts consumed; key absent, no provider grant or accounting release");
        match arm {
            GuestClockArm::InCut => {
                assert!(
                    !observed_vm.is_empty(),
                    "same observer must see original in-cut VM"
                );
                assert!(
                    vm_observed_at.unwrap()
                        < launch_requested + Duration::from_millis(DELAYED_GUEST_LIFETIME_MS),
                    "positive VM observation must precede the original Node cut"
                );
            }
            GuestClockArm::Late => {
                assert!(observed_vm.is_empty(),
                "queued original grant must not launch actual VM after the original Node guest cut")
            }
        }
    } else {
        println!("original Node/protected source readiness/pre-grant EOF/direct wait consumed; key absent, no execution grant or accounting release");
    }
}

#[tokio::test]
#[ignore = "actual calibrated macOS arm64 Node/VM/source/TLS fixture; protected artifacts and synthetic key only"]
async fn bound_guest_native_original_vm_source_exchange_and_stopped_fact() {
    native_exchange(None).await;
}

#[tokio::test]
#[ignore = "actual Node/VM/Call/source ambient descriptor exclusion; synthetic TLS and no provider grant"]
async fn bound_guest_native_original_source_descriptor_exclusion() {
    if native_canary_child(
        "bound_guest_native_original_source_descriptor_exclusion",
        "source",
    ) {
        native_exchange(Some("inherit-source")).await;
    }
}

#[tokio::test]
#[ignore = "actual original Node/VM/source clock scheduling and synthetic TLS; selected native artifacts required"]
async fn bound_guest_native_original_source_clock() {
    if let Ok(mode) = std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        assert!(matches!(mode.as_str(), "positive" | "cancel" | "late"));
        native_exchange(Some(&mode)).await;
        return;
    }
    for mode in ["positive", "cancel", "late"] {
        native_source_arm("bound_guest_native_original_source_clock", mode, true);
    }
}

#[tokio::test]
#[ignore = "actual original Node/VM/source exit and buffered completion; selected native artifacts required"]
async fn bound_guest_native_original_exited_source_completion() {
    if std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() == Ok("exit-completion") {
        native_exchange(Some("exit-completion")).await;
    } else {
        native_source_arm(
            "bound_guest_native_original_exited_source_completion",
            "exit-completion",
            false,
        );
    }
}

#[tokio::test]
#[ignore = "actual original Node guest cut and queued grant; native VM and installed calibrated runtime required"]
async fn bound_guest_native_original_guest_clock() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("guest-positive") => {
            native_preparation_case(false, Some(GuestClockArm::InCut), GuestBrokerRoute::OneCall)
                .await
        }
        Ok("guest-late") => {
            native_preparation_case(false, Some(GuestClockArm::Late), GuestBrokerRoute::OneCall)
                .await
        }
        Err(_) => {
            for mode in ["guest-positive", "guest-late"] {
                native_clock_arm(
                    "bound_guest_native_original_guest_clock",
                    mode,
                    true,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed original guest clock arm required"),
    }
}

enum ClockChild {
    Source,
    Guest,
    Serial,
    Fixture,
    Preparation,
    Broker,
}

#[tokio::test]
#[ignore = "actual original Node/VM/source cancellation after an owned held TLS POST; calibrated runtime required"]
async fn bound_guest_native_original_post_cancel() {
    if std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() == Ok("post-cancel") {
        native_exchange(Some("post-cancel")).await;
    } else {
        native_clock_arm(
            "bound_guest_native_original_post_cancel",
            "post-cancel",
            false,
            ClockChild::Guest,
        );
    }
}

#[tokio::test]
#[ignore = "actual original VM/source pending cleanup with labeled injected refusal/interruption; calibrated runtime required"]
async fn bound_guest_native_original_pending_cleanup() {
    if std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() == Ok("pending-fault") {
        native_exchange(Some("pending-fault")).await;
    } else {
        native_clock_arm(
            "bound_guest_native_original_pending_cleanup",
            "pending-fault",
            false,
            ClockChild::Guest,
        );
    }
}

fn native_source_arm(name: &str, mode: &str, delayed: bool) {
    native_clock_arm(name, mode, delayed, ClockChild::Source);
}

// Test-only interpreter scheduling; fixed scripts/stdio/custody remain original.
fn native_clock_arm(name: &str, mode: &str, delayed: bool, child: ClockChild) {
    let script_name = match &child {
        ClockChild::Source => "harness_source_fixture_worker.py",
        ClockChild::Guest => "harness_guest_source_broker_worker.py",
        ClockChild::Serial => "harness_serial_broker_worker.py",
        ClockChild::Fixture => "harness_managed_fixture_worker.py",
        ClockChild::Preparation => "harness_managed_guest_worker.py",
        ClockChild::Broker => "harness_managed_guest_broker_worker.py",
    };
    let observe_policy = mode.starts_with("cap-")
        || mode.starts_with("serial-cap-")
        || mode.starts_with("selection-")
        || mode.starts_with("serial-selection-")
        || matches!(mode, "serial-exhaustion-one" | "serial-exhaustion-two")
        || mode == "exhaustion";
    let observe_execution_inputs =
        mode.starts_with("execution-custody-") || mode.starts_with("serial-execution-custody-");
    let delay = if mode.starts_with("legacy-inherit-") {
        "" // The fixed fault driver delays in the same original PID below.
    } else if delayed {
        match child {
            ClockChild::Source | ClockChild::Fixture => "sleep 0.75\n",
            ClockChild::Guest
            | ClockChild::Serial
            | ClockChild::Preparation
            | ClockChild::Broker => "sleep 2\n",
        }
    } else {
        ""
    };
    let root = reasonbraid_core::repository_root().unwrap();
    let python = std::process::Command::new("python3")
        .args(["-I", "-B", "-S", "-c", "import sys; print(sys.executable)"])
        .output()
        .unwrap();
    assert!(python.status.success());
    let python = String::from_utf8(python.stdout).unwrap();
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\\''"));
    let path = std::env::var_os("PATH").unwrap();
    let wrapper = Fixture::create("native-clock", mode).unwrap();
    let pid_file = wrapper.join("source.pid");
    let interpreter = wrapper.join("python3");
    let fault_driver = if mode.starts_with("legacy-inherit-") {
        // A shell `sleep` forks an extra inheriting child. Delay in the exact
        // held PID and exec the unchanged fixed main, keeping custody singular.
        let code = "import os,sys,time;time.sleep(2);os.execv(sys.executable,[sys.executable,*sys.argv[1:]])";
        format!(
            "exec {} -I -B -S -c {} \"$@\"\n",
            quote(python.trim()),
            quote(code)
        )
    } else if matches!(mode, "pending-fault" | "serial-pending-fault") {
        format!(
            "exec {} -I -B -S \"$task_root\"/scripts/tests/guest_pending_fault.py {} \"$@\"\n",
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("pending-facts.json"))),
        )
    } else if matches!(mode, "serial-transport" | "serial-wait") {
        format!(
            "exec {} -I -B -S \"$task_root\"/scripts/tests/serial_transport_fault.py {} \"$@\"\n",
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("transport-facts.json"))),
        )
    } else if mode.starts_with("serial-frame-")
        || mode.starts_with("serial-ready-")
        || mode.starts_with("serial-work-custody-")
    {
        format!(
            r#"exec {} -I -B -S "$task_root"/scripts/tests/serial_frame_observer.py {} {} "$@"
"#,
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("frame-facts.json"))),
            quote(match mode {
                "serial-ready-positive" => "preparation-pass",
                "serial-ready-timeout"
                | "serial-work-custody-ready-timeout"
                | "serial-work-custody-unexpected-ready-timeout" => "preparation-delay",
                "serial-frame-positive" => "pass",
                mode if mode.starts_with("serial-work-custody-") => "preparation-pass",
                _ => "hold",
            }),
        )
    } else if observe_execution_inputs {
        format!(
            "exec {} -I -B -S \"$task_root\"/scripts/tests/guest_execution_input_observer.py {} \"$@\"\n",
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("execution-input-facts.json"))),
        )
    } else if observe_policy {
        format!(
            "exec {} -I -B -S \"$task_root\"/scripts/tests/guest_policy_observer.py {} \"$@\"\n",
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("policy-facts.json"))),
        )
    } else if mode.starts_with("legacy-control-") {
        format!(
            "exec {} -I -B -S \"$task_root\"/scripts/tests/legacy_control_observer.py {} \"$@\"\n",
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("legacy-control-facts.json"))),
        )
    } else {
        String::new()
    };
    let input_observer = mode.starts_with("input-custody-")
        || mode.starts_with("queued-custody-")
        || mode.starts_with("serial-input-custody-")
        || mode.starts_with("serial-queued-custody-");
    let input_arm = if input_observer {
        format!(
            "*/harness_source_fixture_worker.py)\n\
             task_root=${{4%/scripts/harness_source_fixture_worker.py}}\n\
             set -C\nprintf '%s %s\\n' \"$$\" \"$PPID\" > \"$task_root\"/{}\n\
             exec {} -I -B -S \"$task_root\"/scripts/tests/guest_input_observer.py {} \"$@\";;\n",
            quote(&relative(&root, &wrapper.join("input-source.pid"))),
            quote(python.trim()),
            quote(&relative(&root, &wrapper.join("input-facts.json"))),
        )
    } else {
        String::new()
    };
    let script = format!(
        "#!/bin/sh\nset -eu\numask 077\ncase \"${{4-}}\" in\n\
         */{script_name})\n\
         task_root=${{4%/scripts/{script_name}}}\n\
         set -C\nprintf '%s %s\\n' \"$$\" \"$PPID\" > \"$task_root\"/{}\n\
         {}{};;\n{}esac\nexec {} \"$@\"\n",
        quote(&relative(&root, &pid_file)),
        delay,
        fault_driver,
        input_arm,
        quote(python.trim()),
    );
    std::fs::write(&interpreter, script).unwrap();
    std::fs::set_permissions(&interpreter, std::fs::Permissions::from_mode(0o700)).unwrap();
    let execution_authority = mode.starts_with("execution-authority-")
        || matches!(
            mode,
            "serial-execution-authority-positive"
                | "serial-execution-authority-closed"
                | "serial-execution-authority-revoked"
        )
        || observe_execution_inputs
        || mode.starts_with("serial-frame-")
        || mode.starts_with("serial-ready-")
        || mode.starts_with("serial-work-custody-")
        || observe_policy;
    if execution_authority {
        let qemu = std::process::Command::new(python.trim())
            .args([
                "-I",
                "-B",
                "-S",
                "-c",
                "import shutil; print(shutil.which('qemu-system-aarch64') or '')",
            ])
            .output()
            .unwrap();
        assert!(qemu.status.success());
        let qemu = String::from_utf8(qemu.stdout).unwrap();
        assert!(
            !qemu.trim().is_empty(),
            "original installed public QEMU required"
        );
        let observer = wrapper.join("qemu-system-aarch64");
        // Only fixed workload entry is recorded, before exec of the original
        // public tool. No argv/output/credential is copied and help queries pass.
        let script = format!(
            "#!/bin/sh\nset -eu\numask 077\n\
             task_observer_dir=${{0%/qemu-system-aarch64}}\n\
             for task_argument do\n\
             if [ \"$task_argument\" = '-kernel' ]; then\n\
             printf 'original-vm-entry\\n' >> \"$task_observer_dir\"/vm-starts\n\
             fi\ndone\nexec {} \"$@\"\n",
            quote(qemu.trim()),
        );
        std::fs::write(&observer, script).unwrap();
        std::fs::set_permissions(&observer, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let isolated_path = std::env::join_paths(
        std::iter::once(wrapper.path().to_path_buf()).chain(std::env::split_paths(&path)),
    )
    .unwrap();
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            &format!("guest_native::{name}"),
            "--ignored",
            "--nocapture",
        ])
        .current_dir(&root)
        .env("PATH", isolated_path)
        .env("REASONBRAID_SOURCE_CLOCK_CHILD", mode)
        .env("REASONBRAID_SOURCE_CLOCK_PID", relative(&root, &pid_file));
    if matches!(mode, "pending-fault" | "serial-pending-fault") {
        command.env(
            "REASONBRAID_NATIVE_PENDING_FACTS",
            relative(&root, &wrapper.join("pending-facts.json")),
        );
    }
    if matches!(mode, "serial-transport" | "serial-wait") {
        command.env(
            "REASONBRAID_NATIVE_TRANSPORT_FACTS",
            relative(&root, &wrapper.join("transport-facts.json")),
        );
    }
    if mode.starts_with("serial-frame-")
        || mode.starts_with("serial-ready-")
        || mode.starts_with("serial-work-custody-")
    {
        command.env(
            "REASONBRAID_NATIVE_FRAME_FACTS",
            relative(&root, &wrapper.join("frame-facts.json")),
        );
    }
    if input_observer {
        command.env(
            "REASONBRAID_NATIVE_INPUT_FACTS",
            relative(&root, &wrapper.join("input-facts.json")),
        );
        command.env(
            "REASONBRAID_NATIVE_INPUT_SOURCE_PID",
            relative(&root, &wrapper.join("input-source.pid")),
        );
    }
    if execution_authority {
        command.env(
            "REASONBRAID_NATIVE_VM_MARKER",
            relative(&root, &wrapper.join("vm-starts")),
        );
    }
    if observe_execution_inputs {
        command.env(
            "REASONBRAID_NATIVE_EXECUTION_INPUT_FACTS",
            relative(&root, &wrapper.join("execution-input-facts.json")),
        );
    }
    if observe_policy {
        command.env(
            "REASONBRAID_NATIVE_POLICY_FACTS",
            relative(&root, &wrapper.join("policy-facts.json")),
        );
    }
    if mode.starts_with("legacy-control-") {
        command.env(
            "REASONBRAID_NATIVE_LEGACY_CONTROL_FACTS",
            relative(&root, &wrapper.join("legacy-control-facts.json")),
        );
    }
    let wait_instrument = if mode == "serial-wait" {
        let work = serial_wait::build_instrument(&root, python.trim());
        command
            .env(
                "DYLD_INSERT_LIBRARIES",
                root.join(&work).join("wait-fault.dylib"),
            )
            .env("REASONBRAID_WAIT_FAULT_ARM", format!("{work}/fault-arm"))
            .env(
                "REASONBRAID_WAIT_FAULT_COUNT",
                format!("{work}/fault-count"),
            );
        Some(work)
    } else {
        None
    };
    let refusal_receipt = wrapper.join("ready-refusal.json");
    if mode == "serial-work-custody-unexpected-ready-timeout" {
        command.env(
            "REASONBRAID_NATIVE_READY_REFUSAL_RECEIPT",
            relative(&root, &refusal_receipt),
        );
    }
    let mut isolated = command.spawn().unwrap();
    let isolated_pid = isolated.id();
    let status = isolated.wait().unwrap();
    if mode == "serial-work-custody-unexpected-ready-timeout" {
        assert_eq!(
            status.code(),
            Some(101),
            "unexpected Ready must fail after actual cleanup"
        );
        let bytes = std::fs::read(refusal_receipt).unwrap();
        assert!(bytes.len() <= 1024);
        let receipt: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(receipt["first_error"], "TimedOut");
        assert_eq!(receipt["guest_exit"], 1);
        assert_eq!(receipt["tls_threads_consumed"], true);
        assert_eq!(receipt["tls_requests"], 0);
        assert_eq!(receipt["preparation_checked"], true);
        println!("expected calibration failure101 after actual original cleanup: {receipt}");
    } else {
        assert!(status.success(), "native source arm {mode}: {status}");
    }
    if let Some(work) = wait_instrument {
        serial_wait::after_isolated_exit(&root, &pid_file, isolated_pid, &work);
    }
}

// The test-only interpreter records its own PID immediately before exec. The
// Node retains that exact unreaped Child until source.finish() below, so the PID
// cannot be recycled. Resume on unwind before any original source owner drops.
struct PausedChild(rustix::process::Pid);
impl PausedChild {
    fn stop(root: &Path) -> Self {
        Self::stop_pid(original_clock_child_pid(root))
    }

    fn stop_pid(pid: rustix::process::Pid) -> Self {
        let paused = Self(pid);
        rustix::process::kill_process(pid, rustix::process::Signal::STOP).unwrap();
        let until = Instant::now() + Duration::from_secs(1);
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
            let state = String::from_utf8(observed.stdout).unwrap();
            if state.contains('T') {
                break;
            }
            assert!(
                !state.contains('Z'),
                "original child exited before pause: {state:?}"
            );
            assert!(
                Instant::now() < until,
                "actual original child must be stopped; last state={state:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        paused
    }
}
impl Drop for PausedChild {
    fn drop(&mut self) {
        rustix::process::kill_process(self.0, rustix::process::Signal::CONT)
            .expect("resume original source before its owner can wait");
    }
}

fn original_clock_child_pid(root: &Path) -> rustix::process::Pid {
    original_named_child_pid(root, "REASONBRAID_SOURCE_CLOCK_PID")
}

fn original_named_child_pid(root: &Path, name: &str) -> rustix::process::Pid {
    let path = std::env::var(name).unwrap();
    let raw = std::fs::read_to_string(root.join(path)).unwrap();
    let ids: Vec<i32> = raw
        .split_whitespace()
        .map(|id| id.parse().unwrap())
        .collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(u32::try_from(ids[1]).unwrap(), std::process::id());
    rustix::process::Pid::from_raw(ids[0]).unwrap()
}

fn observe_original_source_exit(root: &Path, cut: Instant) {
    observe_owned_child_exit(original_clock_child_pid(root), cut);
}

fn observe_owned_child_exit(pid: rustix::process::Pid, cut: Instant) {
    loop {
        assert!(
            Instant::now() < cut,
            "original source must exit within its original cut"
        );
        let observed = std::process::Command::new("ps")
            .args([
                "-o",
                "ppid=,state=",
                "-p",
                &pid.as_raw_nonzero().get().to_string(),
            ])
            .output()
            .unwrap();
        assert!(observed.status.success(), "inspect exact unreaped source");
        let output = String::from_utf8(observed.stdout).unwrap();
        let fields: Vec<_> = output.split_whitespace().collect();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].parse::<u32>().unwrap(), std::process::id());
        if fields[1].contains('Z') {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(Instant::now() < cut);
}

// Observe only actual direct QEMU VM invocations, never version queries. Full
// command text stays private; only matching actual child PIDs are reported.
fn guest_vm_children(parent: rustix::process::Pid) -> Vec<u32> {
    let result = std::process::Command::new("ps")
        .args(["-axo", "pid=,ppid=,command="])
        .output()
        .unwrap();
    assert!(result.status.success(), "native process observer must run");
    let listing = String::from_utf8(result.stdout).unwrap();
    let mut children = Vec::new();
    for line in listing.lines() {
        let line = line.trim_start();
        let Some((pid, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let rest = rest.trim_start();
        let Some((ppid, command)) = rest.split_once(char::is_whitespace) else {
            continue;
        };
        if ppid.parse::<u32>().ok() != Some(parent.as_raw_nonzero().get() as u32) {
            continue;
        }
        if command.contains("qemu-system-aarch64")
            && command.contains(" -machine virt ")
            && command.contains(" -accel hvf ")
            && command.contains(" -kernel ")
        {
            let actual = std::process::Command::new("ps")
                .args(["-o", "comm=", "-p", pid])
                .output()
                .unwrap();
            if !actual.status.success() {
                assert_eq!(actual.status.code(), Some(1));
                assert!(
                    actual.stdout.is_empty() && actual.stderr.is_empty(),
                    "native candidate observer failed"
                );
                continue; // Candidate exited before inspection.
            }
            let executable = String::from_utf8(actual.stdout).unwrap();
            if Path::new(executable.trim())
                .file_name()
                .and_then(|name| name.to_str())
                == Some("qemu-system-aarch64")
            {
                children.push(pid.parse().unwrap());
            }
        }
    }
    children
}

fn observe_guest_vm(parent: rustix::process::Pid, until: Instant) -> Vec<u32> {
    loop {
        let children = guest_vm_children(parent);
        if !children.is_empty() {
            return children;
        }
        assert!(
            Instant::now() < until,
            "unresolved original broker observation must not imply no late VM"
        );
        let state = std::process::Command::new("ps")
            .args([
                "-o",
                "ppid=,state=",
                "-p",
                &parent.as_raw_nonzero().get().to_string(),
            ])
            .output()
            .unwrap();
        assert!(
            state.status.success(),
            "original broker is still owned and unreaped"
        );
        let output = String::from_utf8(state.stdout).unwrap();
        let fields: Vec<_> = output.split_whitespace().collect();
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].parse::<u32>().unwrap(), std::process::id());
        if fields[1].contains('Z') {
            return Vec::new();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

async fn native_exchange(clock: Option<&str>) {
    let serial_work_custody = matches!(
        clock,
        Some(
            "serial-work-custody-positive"
                | "serial-work-custody-replaced"
                | "serial-work-custody-mode"
                | "serial-work-custody-ready-timeout"
                | "serial-work-custody-unexpected-ready-timeout"
        )
    );
    let serial_queued_custody = matches!(
        clock,
        Some(
            "serial-queued-custody-positive"
                | "serial-queued-custody-profile"
                | "serial-queued-custody-body"
                | "serial-queued-custody-ca"
        )
    );
    let serial_input_custody = matches!(
        clock,
        Some(
            "serial-input-custody-positive"
                | "serial-input-custody-profile"
                | "serial-input-custody-body"
                | "serial-input-custody-ca"
                | "serial-input-custody-mode"
                | "serial-input-custody-version"
        )
    );
    let serial_source_clock = matches!(
        clock,
        Some(
            "serial-source-positive"
                | "serial-source-cancel"
                | "serial-source-late"
                | "serial-source-exit-completion"
        )
    );
    let serial_policy_mode = matches!(
        clock,
        Some(
            "serial-cap-request"
                | "serial-cap-output"
                | "serial-selection-positive"
                | "serial-selection-endpoint"
                | "serial-selection-model"
        )
    );
    let clock = if serial_input_custody || serial_queued_custody || serial_work_custody {
        clock.and_then(|mode| mode.strip_prefix("serial-"))
    } else if serial_source_clock {
        clock.and_then(|mode| mode.strip_prefix("serial-source-"))
    } else if serial_policy_mode {
        clock.and_then(|mode| mode.strip_prefix("serial-"))
    } else {
        clock
    };
    let serial_cancel = matches!(clock, Some("serial-unknown" | "serial-pending-fault"));
    let serial_broker = serial_cancel
        || serial_policy_mode
        || serial_source_clock
        || serial_input_custody
        || serial_queued_custody
        || serial_work_custody;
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
    let (fixture, node, local, turn) =
        host_calls::active_with_budgets(&stub, "native-guest-source", reservation, root_limits)
            .await;
    let scope = turn.scope().scope_id.clone();
    let attempt = turn.scope().attempt_id.clone();
    let outer_late = outer::mode(clock);
    let pending_fault = matches!(clock, Some("pending-fault" | "serial-pending-fault"));
    let post_cancel = matches!(
        clock,
        Some(
            "post-cancel"
                | "pending-fault"
                | "outer-unresolved"
                | "serial-unknown"
                | "serial-pending-fault"
        )
    );
    let provider_authority = matches!(
        clock,
        Some(
            "provider-authority-positive"
                | "provider-authority-closed"
                | "provider-authority-revoked"
        )
    );
    let provider_denied = matches!(
        clock,
        Some("provider-authority-closed" | "provider-authority-revoked")
    );
    let work_custody = clock.is_some_and(|mode| mode.starts_with("work-custody-"));
    let work_denied = work_custody && clock != Some("work-custody-positive");
    let input_custody = clock.is_some_and(|mode| mode.starts_with("input-custody-"));
    let input_denied = input_custody && clock != Some("input-custody-positive");
    let queued_custody = clock.is_some_and(|mode| mode.starts_with("queued-custody-"));
    let queued_denied = queued_custody && clock != Some("queued-custody-positive");
    let caps = clock.is_some_and(|mode| mode.starts_with("cap-"));
    let caps_denied = caps && clock != Some("cap-positive");
    let selection = clock.is_some_and(|mode| mode.starts_with("selection-"));
    let endpoint_denied = clock == Some("selection-endpoint");
    let model_denied = clock == Some("selection-model");
    let exhaustion = clock == Some("exhaustion");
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
    let policy_profile = if selection {
        let path = fixture.join("provider.json");
        let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        if endpoint_denied {
            value["endpoint"] = json!("https://other.example.invalid/v1/responses");
        } else if model_denied {
            value["model"] = json!("reasonbraid-refused-model");
        }
        // Keep the independently qualified TLS fixture baseline intact. All
        // selection arms admit this original host-selected profile before any
        // guest/source lease is opened; no received association is substituted.
        let selected = fixture.join("selection-provider.json");
        private_file(&selected, &value);
        relative(&root, &selected)
    } else {
        relative(&root, &fixture.join("provider.json"))
    };
    let mut tls = host_complete::TlsFixture::start(
        &relative(&root, fixture.path()),
        if post_cancel {
            "held-armed"
        } else {
            "positive"
        },
    );
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready", "sanitized TLS startup: {ready}");
    let provider_port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let canary = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(&fixture, canary.local_addr().unwrap().port(), 18000);
    let prepared = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(if serial_broker {
            config.prepare_serial_broker_sources().unwrap()
        } else {
            config.prepare_source_broker_sources().unwrap()
        })
        .unwrap();
    let call_limits = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(2048),
            output_tokens: Some(if clock == Some("cap-output") {
                2047
            } else {
                2048
            }),
            wall_clock_seconds: Some(10),
        },
        if clock == Some("cap-request") {
            1
        } else {
            131072
        },
        131072,
    )
    .unwrap();
    let policy = HostGuestCallPolicy::new(
        &policy_profile,
        provider_port,
        call_limits,
        if clock.is_some()
            && !post_cancel
            && !provider_authority
            && !work_custody
            && !input_custody
            && !queued_custody
            && !caps
            && !selection
            && !exhaustion
        {
            3000
        } else {
            2000
        },
    )
    .unwrap();
    let readiness_requested = Instant::now();
    let launched = if serial_broker {
        prepared
            .launch_serial_broker(
                policy,
                relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                Instant::now() + Duration::from_secs(5),
            )
            .await
    } else {
        prepared
            .launch_source_broker(
                policy,
                relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                Instant::now() + Duration::from_secs(5),
            )
            .await
    };
    let worker = launched.unwrap();
    let ready = worker
        .receive_ready()
        .map(|ready| ready.scope_id().to_owned());
    let readiness_elapsed = readiness_requested.elapsed();
    let expected_ready_timeout = clock == Some("work-custody-ready-timeout");
    if !endpoint_denied && (ready.is_err() || expected_ready_timeout) {
        // Retain the first actual Result until all available original cleanup
        // and bounded observations are consumed. An unexpected refusal still
        // fails the calibration; no retry or replacement Ready is attempted.
        let uncertainty = match worker
            .prepare_uncertainty("original guest readiness refused; outer work unresolved".into())
        {
            Ok(uncertainty) => uncertainty.record().await,
            Err(error) => Err(error),
        };
        let stopped = worker.finish();
        let finished = tls.finish();
        let preparation = std::env::var("REASONBRAID_NATIVE_FRAME_FACTS")
            .ok()
            .map(|path| {
                let bytes = std::fs::read(root.join(path))?;
                if bytes.len() > 2048 {
                    return Err(std::io::Error::other(
                        "bounded preparation observations required",
                    ));
                }
                serde_json::from_slice::<Value>(&bytes).map_err(std::io::Error::other)
            });
        println!("original Ready result={ready:?}, elapsed={readiness_elapsed:?}, guest wait confirmed={}, TLS stopped={}, preparation={preparation:?}",
            stopped.is_ok(), finished["phase"] == "stopped");
        let stopped = stopped.unwrap();
        assert!(!stopped.execution_grant_published());
        assert!(stopped.broker_call().is_none() && stopped.execution_observation().is_none());
        let guest_exit = stopped.exit_status().expect("actual guest wait").code();
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
        assert!(uncertainty.is_ok(), "original uncertainty: {uncertainty:?}");
        assert_eq!(finished["state"]["threads_consumed"], true);
        assert_eq!(finished["state"]["handler_errors"], 0);
        assert!(finished["state"]["requests"].as_array().unwrap().is_empty());
        assert_eq!(
            node.journal()
                .host_budget_held(&scope)
                .await
                .unwrap()
                .dimensions()
                .calls,
            Some(0)
        );
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        assert_eq!(
            ready.as_ref().unwrap_err().kind(),
            std::io::ErrorKind::TimedOut
        );
        assert!(readiness_elapsed >= Duration::from_secs(5));
        let facts = preparation.expect("fixed preparation observer").unwrap();
        for field in ["reader_joined", "startup_finished", "slots_closed"] {
            assert_eq!(facts[field], true, "{field}: {facts}");
        }
        assert_eq!(facts["observer_errors"], 0);
        assert_eq!(facts["vm_entries"], 0);
        assert_eq!(facts["disk_verified_bytes"], 1073741824_u64);
        assert_eq!(facts["slots_claimed"], json!([false, false]));
        assert_eq!(facts["execution_received"], false);
        assert_eq!(facts["execution_taken"], false);
        assert!(
            facts["delay_finished"].as_f64().unwrap() - facts["delay_started"].as_f64().unwrap()
                >= 5.1
        );
        assert!(!root
            .join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap())
            .try_exists()
            .unwrap());
        if let Ok(path) = std::env::var("REASONBRAID_NATIVE_READY_REFUSAL_RECEIPT") {
            assert_eq!(clock, Some("work-custody-unexpected-ready-timeout"));
            let receipt = serde_json::to_vec(&json!({
                "first_error": format!("{:?}", ready.as_ref().unwrap_err().kind()),
                "guest_exit": guest_exit,
                "tls_threads_consumed": finished["state"]["threads_consumed"],
                "tls_requests": finished["state"]["requests"].as_array().unwrap().len(),
                "preparation_checked": true,
            }))
            .unwrap();
            assert!(receipt.len() <= 1024);
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(root.join(path))
                .unwrap()
                .write_all(&receipt)
                .unwrap();
        }
        assert!(
            expected_ready_timeout,
            "unexpected original Ready refusal after actual cleanup: {ready:?}"
        );
        println!("actual serial source-work Ready timeout: original cause/preparation facts retained through guest/TLS cleanup, zero Call/hold/source/POST and full unresolved parent; labeled delay only");
        return;
    }
    let refusal = if endpoint_denied {
        assert!(!worker.execution_grant_attempted() && !worker.execution_grant_published());
        Some(ready.unwrap_err())
    } else {
        assert_eq!(ready.unwrap(), scope);
        worker.grant_execution().await.unwrap();
        if caps_denied || model_denied {
            Some(worker.receive_broker_call().unwrap_err())
        } else {
            None
        }
    };
    if let Some(call_error) = refusal {
        let held = node.journal().host_budget_held(&scope).await.unwrap();
        assert_eq!(held.dimensions().calls, Some(0));
        assert!(worker.received_broker_call().is_none());
        let uncertainty = worker
            .prepare_uncertainty(
                "original guest request/endpoint policy refused; outer work unresolved".into(),
            )
            .unwrap();
        uncertainty.record().await.unwrap();
        drop(uncertainty);
        let stopped = worker.finish().unwrap();
        assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
        assert!(stopped.broker_call().is_none() && stopped.execution_observation().is_none());
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
        assert_eq!(node.journal().host_budget_held(&scope).await.unwrap(), held);
        let finished = tls.finish();
        assert_eq!(finished["state"]["threads_consumed"], true);
        assert_eq!(finished["state"]["handler_errors"], 0);
        assert!(finished["state"]["requests"].as_array().unwrap().is_empty());
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        assert_ne!(
            call_error.kind(),
            std::io::ErrorKind::TimedOut,
            "actual policy refusal must close original guest before work expiry"
        );
        println!("original policy {clock:?}: before-VM endpoint refusal={endpoint_denied}, before-Call request refusal={}, no staging/source/Dispatch/POST, exact original guest/VM/TLS cleanup, full Root/outer unknown and no new hold/terminal", caps_denied || model_denied);
        return;
    }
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
    let (work, profile) = if work_custody || input_custody || queued_custody {
        let GuestSourceCallCustody::Prepared(prepared) = source.custody() else {
            unreachable!("original source preparation checked")
        };
        (
            Some(root.join(prepared.config().work())),
            Some(root.join(prepared.config().profile())),
        )
    } else {
        (None, None)
    };
    // Source refusal can itself cancel/join the original broker/VM before a
    // later sample. Establish actual VM capability before changing its inputs.
    let input_vms = input_custody.then(|| guest_vm_children(original_clock_child_pid(&root)));
    if input_denied {
        custody::change_inputs(
            work.as_deref().unwrap(),
            profile.as_deref().unwrap(),
            clock.unwrap(),
        );
    }
    let conservative_source_cut = if clock == Some("exit-completion") || queued_denied {
        let GuestSourceCallCustody::Prepared(prepared) = source.custody() else {
            unreachable!("actual original prepared source required")
        };
        // This recorded start precedes the original config's remaining-time
        // sampling. Its rounded-down lifetime therefore supplies an earlier
        // observation bound, including when guest/root time clips the call.
        Some(source_preparation_started + Duration::from_millis(prepared.config().lifetime_ms()))
    } else {
        None
    };
    let inherit_source = clock == Some("inherit-source");
    let source_canary = inherit_source.then(|| ambient_canary(&fixture));
    let launched = source.launch();
    if let Some((file, flags)) = &source_canary {
        restore_canary_flags(file, *flags);
    }
    let ready = if launched == GuestSourceCallPhase::Running {
        source.receive_ready()
    } else {
        launched
    };
    if inherit_source {
        println!(
            "actual inherited source launch={launched:?}, ready={ready:?}: {:?}",
            source.custody()
        );
        assert_eq!(
            launched,
            GuestSourceCallPhase::Running,
            "{:?}",
            source.custody()
        );
        assert_eq!(ready, GuestSourceCallPhase::Ready, "{:?}", source.custody());
        observe_excluded_canary(&fixture);
    } else if input_denied {
        assert_eq!(
            launched,
            GuestSourceCallPhase::Running,
            "{:?}",
            source.custody()
        );
        assert_eq!(
            ready,
            GuestSourceCallPhase::ReadinessFailed,
            "{:?}",
            source.custody()
        );
    } else {
        assert_eq!(
            launched,
            GuestSourceCallPhase::Running,
            "{:?}",
            source.custody()
        );
        assert_eq!(ready, GuestSourceCallPhase::Ready, "{:?}", source.custody());
    }
    let authority_vms = if input_custody {
        input_vms
    } else {
        (provider_authority || work_custody || queued_custody || outer_late.is_some())
            .then(|| guest_vm_children(original_clock_child_pid(&root)))
    };
    let queued_pause = queued_custody.then(|| {
        PausedChild::stop_pid(original_named_child_pid(
            &root,
            "REASONBRAID_NATIVE_INPUT_SOURCE_PID",
        ))
    });
    if provider_denied || work_denied || input_denied || queued_denied {
        let failures = if queued_denied {
            custody::refuse_queued(
                &mut source,
                &worker,
                &node,
                clock.unwrap(),
                (work.as_deref().unwrap(), profile.as_deref().unwrap()),
                conservative_source_cut.unwrap(),
                queued_pause.unwrap(),
            )
            .await
        } else if input_denied {
            custody::stop_refused_inputs(&mut source, &worker, &node).await
        } else if work_denied {
            custody::refuse_work(
                &mut source,
                &worker,
                &node,
                clock.unwrap(),
                work.as_deref().unwrap(),
            )
            .await
        } else {
            authority::refuse_provider(&mut source, &worker, &node, clock.unwrap()).await
        };
        drop(source);
        let stopped = worker.finish().unwrap();
        assert!(stopped.exit_status().is_some());
        assert!(stopped.execution_observation().is_none());
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
        let finished = tls.finish();
        assert_eq!(finished["phase"], "stopped");
        assert_eq!(finished["state"]["threads_consumed"], true);
        assert_eq!(finished["state"]["handler_errors"], 0);
        assert!(finished["state"]["requests"].as_array().unwrap().is_empty());
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert!(stub.events().is_empty());
        let vms = authority_vms.unwrap();
        assert_eq!(
            vms.len(),
            1,
            "actual original VM observed before selected input mutation or grant refusal"
        );
        for pid in vms {
            let observed = std::process::Command::new("ps")
                .args(["-o", "pid=", "-p", &pid.to_string()])
                .output()
                .unwrap();
            assert_eq!(observed.status.code(), Some(1));
            assert!(observed.stdout.is_empty() && observed.stderr.is_empty());
        }
        assert!(
            failures.is_empty(),
            "original selected source refusal failures: {failures:?}"
        );
        println!("original source refusal {clock:?}: actual VM/Call, initial source phase={ready:?}, Dispatch already admitted={queued_denied}, retained original cause/no POST, stopped fact/custody checked, source/guest/VM/TLS consumed; full parent root and no terminal/retry");
        return;
    }
    let paused = (clock == Some("late")).then(|| PausedChild::stop(&root));
    let cancelled = matches!(clock, Some("cancel" | "inherit-source"));
    let original_vm = post_cancel.then(|| {
        let pid = original_clock_child_pid(&root);
        let children = guest_vm_children(pid);
        assert_eq!(
            children.len(),
            1,
            "actual original QEMU before cancellation"
        );
        tls.arm();
        children
    });
    if !cancelled {
        assert_eq!(
            source.grant().await,
            GuestSourceCallPhase::Granted,
            "{:?}",
            source.custody()
        );
    }
    drop(queued_pause);
    if let Some(original_vm) = original_vm {
        assert_eq!(tls.read()["phase"], "post_arrived");
        let reason = "original coupled VM/source cancelled after actual held POST";
        let uncertainty = worker.prepare_uncertainty(reason.into()).unwrap();
        uncertainty.record().await.unwrap();
        assert!(uncertainty.recorded());
        // The response remains held while both original loans and Root remain
        // live. Consume the exact source child before releasing server response.
        assert_eq!(
            source.finish(),
            GuestSourceCallPhase::Stopped,
            "{:?}",
            source.custody()
        );
        let GuestSourceCallCustody::Stopped { owner, .. } = source.custody() else {
            unreachable!("original stopped source required")
        };
        assert!(owner.was_started());
        assert!(owner.exit_status().is_some());
        assert!(owner.completion().is_none());
        let finished = tls.finish();
        assert_eq!(
            source.record_fact().await,
            GuestSourceCallPhase::FactRecorded,
            "{:?}",
            source.custody()
        );
        assert!(matches!(
            source.recorded_fact().unwrap().event,
            HostCallEvent::OutcomeUnknown { .. }
        ));
        if serial_cancel {
            let stopped = match source.custody() {
                GuestSourceCallCustody::FactRecorded { owner, prior: None } => {
                    std::ptr::from_ref(&**owner)
                }
                _ => panic!("actual canceled/Unknown source custody required"),
            };
            assert_eq!(
                source.publish_source_consumed(),
                GuestSourceCallPhase::SourceConsumptionFailed
            );
            let first_error = std::ptr::from_ref(source.source_consumption_error().unwrap());
            assert_eq!(
                source.publish_source_consumed(),
                GuestSourceCallPhase::SourceConsumptionFailed
            );
            assert!(std::ptr::eq(
                source.source_consumption_error().unwrap(),
                first_error
            ));
            match source.custody() {
                GuestSourceCallCustody::FactRecorded { owner, prior: None } => {
                    assert!(std::ptr::eq(&**owner, stopped));
                    assert!(matches!(
                        owner.resolved_fact().unwrap().event,
                        HostCallEvent::OutcomeUnknown { .. }
                    ));
                }
                _ => panic!("Unknown consumption failure replaced original custody"),
            }
            assert!(worker.receive_serial_event().is_err());
            assert_eq!(worker.received_broker_call().unwrap().sequence(), 1);
            assert!(worker.received_execution_observation().is_none());
            println!("actual canceled serial source/Unknown fact refuses consumed before IO, retains same original stopped owner/first publication error, no next event or source");
        }
        let first = node.journal().attempt_summary(&attempt).await.unwrap();
        assert_eq!(first.status, "outcome_unknown");
        let evidence: Value = serde_json::from_str(first.evidence.as_ref().unwrap()).unwrap();
        assert_eq!(evidence["reason"], reason);
        assert_eq!(evidence["host_scope_id"], scope);
        uncertainty.record().await.unwrap();
        drop(uncertainty);
        drop(source);
        let stopped = worker.finish().unwrap();
        assert!(
            stopped.exit_status().is_some(),
            "exact original guest reaped"
        );
        if pending_fault || serial_cancel {
            assert!(stopped.execution_observation().is_none());
        }
        let active = stopped.into_turn();
        assert_eq!(active.scope().scope_id, scope);
        for pid in original_vm {
            let observed = std::process::Command::new("ps")
                .args(["-o", "pid=", "-p", &pid.to_string()])
                .output()
                .unwrap();
            assert_eq!(observed.status.code(), Some(1));
            assert!(observed.stdout.is_empty());
            assert!(observed.stderr.is_empty());
        }
        let mut owned = active
            .prepare_uncertainty("later original owner after cleanup".into())
            .unwrap();
        owned.record().await.unwrap();
        let after = node.journal().attempt_summary(&attempt).await.unwrap();
        assert_eq!(after.evidence, first.evidence);
        assert_eq!(after.updated_at, first.updated_at);
        assert_eq!(
            node.journal()
                .attempt_history(&attempt)
                .await
                .unwrap()
                .iter()
                .filter(|entry| entry.to_status == "outcome_unknown")
                .count(),
            1
        );
        let unresolved_outer = if clock == Some("outer-unresolved") {
            Some(owned)
        } else {
            drop(owned);
            None
        };
        assert_eq!(finished["phase"], "stopped");
        let state = &finished["state"];
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["handler_errors"], 0);
        assert_eq!(state["response_hold_observed"], true);
        assert_eq!(state["response_hold_released"], true);
        assert_eq!(state["response_hold_timed_out"], false);
        let requests = state["requests"].as_array().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0]["method"], "POST");
        assert_eq!(requests[0]["tls"], "TLSv1.3");
        for key in [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(requests[0][key], true, "actual held request {key}");
        }
        assert_eq!(requests[0]["credential_in_body"], false);
        assert_eq!(requests[0]["body_sha256"], request_digest);
        let facts = node.journal().host_call_facts(&call_id).await.unwrap();
        assert_eq!(facts.len(), 2);
        assert_eq!(facts[0].event, HostCallEvent::Dispatch);
        assert!(matches!(
            facts[1].event,
            HostCallEvent::OutcomeUnknown { .. }
        ));
        assert!(node
            .journal()
            .host_budget_closure(&scope)
            .await
            .unwrap()
            .is_some());
        assert!(node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .is_none());
        assert_eq!(local.consumed().await, reservation);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        if pending_fault {
            let path = root.join(std::env::var("REASONBRAID_NATIVE_PENDING_FACTS").unwrap());
            let facts: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            for key in [
                "faults_injected",
                "joined_before_retry",
                "images_after_wait",
                "outer_after_images",
                "first_cause_retained",
                "second_cause_retained",
                "original_pending_child",
                "pending_receipt_unknown",
                "result_absent",
                "original_child_reaped",
                "real_cleanup_confirmed",
                "signal_order",
            ] {
                assert_eq!(facts[key], true, "original pending cleanup {key}: {facts}");
            }
            assert_eq!(facts["cleanup_calls"], 3);
            assert_eq!(facts["real_cleanup_errors"], json!([]));
            assert_eq!(facts["observer_errors"], json!([]));
            assert_eq!(facts["held_across_faults"], json!([true, true, true]));
            assert_eq!(facts["serial"], serial_cancel);
            if serial_cancel {
                assert_eq!(facts["serial_states"], json!([true, true, true]));
                assert_eq!(facts["serial_after_images"], true);
                assert_eq!(facts["serial_held_count"], 5);
                assert_eq!(facts["serial_control_finishes"], json!([]));
            }

            let events = facts["events"].as_array().unwrap();
            let kinds: Vec<_> = events
                .iter()
                .map(|event| event["kind"].as_str().unwrap())
                .collect();
            assert_eq!(
                kinds,
                [
                    "injected_refusal",
                    "injected_interrupt",
                    "signal",
                    "signal",
                    "wait",
                    "wait_consumed"
                ]
            );
            for event in &events[..5] {
                assert_eq!(event["unreaped"], true);
            }
            assert_eq!(events[5]["reaped"], true);
            println!("original native pending cleanup facts: {facts}");
            println!("actual original QEMU pending owner/images/Call/CA/profile/work held across labeled injected pre-signal refusal and recovery interruption; original causes retained; real TERM/KILL before one wait and image release, no observation/result promotion");
        }
        if let Some(owned) = unresolved_outer {
            outer::refuse_unresolved(owned, &node, &local, &reservation, &scope, &attempt).await;
        }
        println!("actual original QEMU/Call/source held POST precedes borrowed uncertainty; exact source wait before response release, original guest/VM/TLS consumed, call/outer unknown with first evidence/time and full Root, exactly one POST/no terminal; hostile descendants and outer-known proof separate");
        return;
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
        if inherit_source {
            let GuestSourceCallCustody::Stopped { owner, .. } = source.custody() else {
                unreachable!("actual stopped owner required")
            };
            assert!(owner.was_started());
            assert!(owner.exit_status().is_some());
        }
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
        if inherit_source {
            assert_eq!(
                std::fs::read(fixture.join("inherited-canary")).unwrap(),
                b"owned native descriptor canary\n"
            );
            assert_eq!(
                ready,
                GuestSourceCallPhase::Ready,
                "excluded ambient descriptor must allow original source readiness"
            );
            let (file, flags) = source_canary.as_ref().unwrap();
            assert_eq!(rustix::io::fcntl_getfd(file).unwrap(), *flags);
        }
        return;
    }
    if let Some(cut) = conservative_source_cut {
        observe_original_source_exit(&root, cut);
        println!("actual unreaped original source exited before completion read at {:?}; conservative original bound {:?}; control/call/root held",
                 source_preparation_started.elapsed(), cut.duration_since(source_preparation_started));
    }
    assert_eq!(
        source.receive_completion(),
        GuestSourceCallPhase::CompletionReceived,
        "{:?}",
        source.custody()
    );
    if let Some(cut) = conservative_source_cut {
        assert!(
            Instant::now() < cut,
            "buffered original completion collected within original source cut"
        );
    }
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
    if serial_broker {
        assert_eq!(
            source.publish_source_consumed(),
            GuestSourceCallPhase::SourceConsumed
        );
    }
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
    drop(source); // Retain actual known source through final data; end loan before exclusive finish.
    let stopped = worker.finish().unwrap();
    let exit = stopped.exit_status().unwrap();
    assert!(exit.success(), "original guest/source exit: {exit}");
    assert!(stopped.execution_observation().is_some());
    let active = stopped.into_turn();
    assert_eq!(active.scope().scope_id, scope);
    if let Some(vms) = authority_vms {
        assert_eq!(
            vms.len(),
            1,
            "same positive original VM before provider grant"
        );
        for pid in vms {
            let observed = std::process::Command::new("ps")
                .args(["-o", "pid=", "-p", &pid.to_string()])
                .output()
                .unwrap();
            assert_eq!(observed.status.code(), Some(1));
            assert!(observed.stdout.is_empty() && observed.stderr.is_empty());
        }
    }
    let pending_outer = if let Some(late) = outer_late {
        Some(outer::Pending::prepare(active, late, &node, &local, &reservation).await)
    } else {
        None
    };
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
    if exhaustion {
        assert_eq!(
            node.journal().host_budget_held(&scope).await.unwrap(),
            call_limits,
            "actual later guest frames add no original call hold or maximum"
        );
    }
    assert_eq!(local.consumed().await, reservation);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    if let Some(pending) = pending_outer {
        assert!(outer::host_goal(state, &request_digest));
        pending.resolve(&node, &local).await;
        return;
    }
    println!("original Node/VM/Call/eight-right source/TLS/body/FIFO/observations/direct waits/source fact consumed; synthetic only, outer charge retained");
}
