//! Actual serial parent receives original grant bytes under original real cuts.
use super::*;

#[tokio::test]
#[ignore = "actual serial preparation and original Ready timeout, fixed labeled latency; qualified native default image required"]
async fn bound_native_serial_readiness_cut_custody() {
    let modes = ["serial-ready-positive", "serial-ready-timeout"];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => {
            let late = mode == "serial-ready-timeout";
            native_preparation_custody(false, None, GuestBrokerRoute::Serial, late).await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes =
                std::fs::read(root.join(std::env::var("REASONBRAID_NATIVE_FRAME_FACTS").unwrap()))
                    .unwrap();
            assert!(bytes.len() <= 2048);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            for field in ["observer_errors", "vm_entries"] {
                assert_eq!(facts[field], 0, "{mode}/{field}: {facts}");
            }
            for field in ["reader_joined", "startup_finished", "slots_closed"] {
                assert_eq!(facts[field], true, "{mode}/{field}: {facts}");
            }
            assert_eq!(facts["slots_claimed"], json!([false, false]));
            assert_eq!(facts["data_seen"], false);
            assert_eq!(facts["execution_received"], false);
            assert_eq!(facts["execution_taken"], false);
            assert_eq!(facts["disk_verified_bytes"], 1073741824_u64);
            let started = facts["preparation_started"].as_f64().unwrap();
            let finished = facts["preparation_finished"].as_f64().unwrap();
            assert!(finished > started);
            assert!(facts["disk_verify_seconds"].as_f64().unwrap() > 0.0);
            if late {
                let delay = facts["delay_finished"].as_f64().unwrap()
                    - facts["delay_started"].as_f64().unwrap();
                assert!(delay >= 5.1);
            } else {
                assert!(facts["delay_started"].is_null() && facts["delay_finished"].is_null());
                assert_eq!(facts["main_exit"], 0);
            }
            assert!(!root
                .join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap())
                .try_exists()
                .unwrap());
            println!("actual original serial Ready preparation/cut custody {mode}: {facts}");
        }
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_frame::bound_native_serial_readiness_cut_custody",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial readiness calibration arm required"),
    }
}

#[tokio::test]
#[ignore = "actual serial parent real frame/root cuts with labeled byte-consumption delay; qualified native runtime/default image required"]
async fn bound_native_serial_original_frame_cut() {
    let modes = [
        "serial-frame-positive",
        "serial-frame-window",
        "serial-frame-root",
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.contains(&mode.as_str()) => frame_case(&mode).await,
        Err(_) => {
            for mode in modes {
                native_clock_arm(
                    "serial_frame::bound_native_serial_original_frame_cut",
                    mode,
                    false,
                    ClockChild::Serial,
                );
            }
        }
        Ok(_) => panic!("fixed serial frame-cut arm required"),
    }
}

async fn frame_case(mode: &str) {
    let positive = mode == "serial-frame-positive";
    let root_clips = mode == "serial-frame-root";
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
    let (fixture, node, local, turn) = host_calls::active_with_limits(&stub, mode, limits).await;
    let original = turn.scope().clone();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(
        &fixture,
        Some(
            b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n",
        ),
    );
    let key = fixture.join("secrets/api-key.json");
    let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
    assert!(synthetic["value"]
        .as_str()
        .unwrap()
        .starts_with("synthetic-node-"));
    std::fs::remove_file(&key).unwrap();
    let gateway = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let provider = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(
        &fixture,
        gateway.local_addr().unwrap().port(),
        if root_clips { 4000 } else { 18000 },
    );
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        provider.local_addr().unwrap().port(),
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
    let worker = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(config.prepare_serial_broker_sources().unwrap())
        .unwrap()
        .launch_serial_broker(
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
    let pid = original_clock_child_pid(&root);
    let marker = root.join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap());
    assert!(!marker.try_exists().unwrap());
    worker.grant_execution().await.unwrap();
    assert!(worker.execution_grant_published());
    let vms = if positive {
        let vms = observe_guest_vm(pid, Instant::now() + Duration::from_secs(3));
        assert!(
            !vms.is_empty(),
            "same original grant must start actual VM in calibration"
        );
        worker.cancel_guest();
        vms
    } else {
        // Preserve original Node control/Root until the real parent frame/root
        // guard ends the actual broker. EOF cannot supply the refusal here.
        observe_owned_child_exit(pid, Instant::now() + Duration::from_secs(8));
        assert!(!marker.try_exists().unwrap());
        assert!(guest_vm_children(pid).is_empty());
        Vec::new()
    };
    assert!(
        worker.received_broker_call().is_none()
            && worker.received_execution_observation().is_none()
    );
    let stopped = worker.finish().unwrap();
    assert!(stopped.exit_status().is_some());
    if !positive {
        assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
    }
    let active = stopped.into_turn();
    assert_eq!(active.scope().scope_id, original.scope_id);
    assert_eq!(active.scope().binding, original.binding);
    for vm in vms {
        let seen = std::process::Command::new("ps")
            .args(["-o", "pid=", "-p", &vm.to_string()])
            .output()
            .unwrap();
        assert_eq!(seen.status.code(), Some(1));
        assert!(seen.stdout.is_empty() && seen.stderr.is_empty());
    }
    let facts: Value = serde_json::from_slice(
        &std::fs::read(root.join(std::env::var("REASONBRAID_NATIVE_FRAME_FACTS").unwrap()))
            .unwrap(),
    )
    .unwrap();
    for field in [
        "data_seen",
        "reader_joined",
        "startup_finished",
        "slots_closed",
    ] {
        assert_eq!(facts[field], true, "{mode} {field}: {facts}");
    }
    assert_eq!(facts["observer_errors"], 0);
    assert_eq!(facts["vm_entries"], u64::from(positive));
    assert_eq!(facts["execution_received"], positive);
    assert_eq!(facts["execution_taken"], positive);
    let window = facts["window"].as_f64().unwrap();
    assert!(window > 0.0 && window <= 5.0);
    if !positive {
        assert!(facts["held_bytes"].as_u64().unwrap() > 0);
        assert_eq!(facts["slots_claimed"], json!([false, false]));
        assert_eq!(facts["cut_is_root"], root_clips);
        if root_clips {
            assert!(facts["root_remaining"].as_f64().unwrap() < 5.0);
            let guard_observed =
                facts["root_guard_refusals"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|stack| {
                        stack.as_array().unwrap().iter().any(|frame| {
                            frame[0] == "harness_runtime_profile.py"
                                && frame[1] == "_preparation_guard"
                        })
                    });
            assert!(
                facts["reason"] == "deadline" || (facts["reason"].is_null() && guard_observed),
                "one actual original root guard must expire, regardless of scheduling: {facts}"
            );
        } else {
            assert_eq!(facts["reason"], "serial_frame_deadline");
            assert_eq!(facts["root_guard_refusals"], json!([]));
            assert!(window > 4.5 && facts["root_remaining"].as_f64().unwrap() > 5.0);
        }
    }
    assert!(!key.exists());
    assert_eq!(
        node.journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(0)
    );
    assert_eq!(local.consumed().await, host_calls::parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    println!("actual serial frame {mode}: {facts}; original grant bytes/real cut, exact cleanup/full parent, no source/provider or outer result");
}
