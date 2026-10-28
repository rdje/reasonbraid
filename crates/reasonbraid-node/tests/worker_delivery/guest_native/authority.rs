//! Selected native grant boundaries; journal transitions are not central issuer proof.
use super::*;
use reasonbraid_node::HostBudgetError;

#[tokio::test]
#[ignore = "actual fixed source-broker readiness, original local closure/epoch and VM-start marker; calibrated native runtime required"]
async fn bound_guest_native_execution_authority() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if mode.starts_with("execution-authority-") => execution(&mode).await,
        Err(_) => {
            for mode in [
                "execution-authority-positive",
                "execution-authority-closed",
                "execution-authority-revoked",
            ] {
                native_clock_arm(
                    "authority::bound_guest_native_execution_authority",
                    mode,
                    false,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed execution authority arm required"),
    }
}

async fn execution(mode: &str) {
    let positive = mode == "execution-authority-positive";
    assert!(
        positive
            || matches!(
                mode,
                "execution-authority-closed" | "execution-authority-revoked"
            )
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
    let (fixture, node, local, turn) = host_calls::active_with_limits(&stub, mode, limits).await;
    let original = turn.scope().clone();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(
        &fixture,
        Some(
            b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n",
        ),
    );
    let gateway = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let provider = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = native_config(&fixture, gateway.local_addr().unwrap().port(), 5000);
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
        .prepare_guest_worker(config.prepare_source_broker_sources().unwrap())
        .unwrap()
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
    assert!(!worker.execution_grant_attempted());
    assert!(!worker.execution_grant_published());
    let held = node
        .journal()
        .host_budget_held(&original.scope_id)
        .await
        .unwrap();
    let marker = root.join(std::env::var("REASONBRAID_NATIVE_VM_MARKER").unwrap());
    assert!(
        !marker.try_exists().unwrap(),
        "original preparation starts no VM"
    );
    let pid = original_clock_child_pid(&root);
    assert!(guest_vm_children(pid).is_empty());
    if mode == "execution-authority-closed" {
        node.journal()
            .close_host_budget_scope(&original.scope_id, Utc::now())
            .await
            .unwrap();
    } else if mode == "execution-authority-revoked" {
        node.journal()
            .set_revocation_epoch_for(TENANT, 8)
            .await
            .unwrap();
    }
    let result = worker.grant_execution().await;
    let refused = if positive {
        result.unwrap();
        None
    } else {
        let error = result.unwrap_err();
        let expected = if mode == "execution-authority-closed" {
            "host budget scope is closed"
        } else {
            "host cached allow is stale, future-dated or refused"
        };
        assert!(
            matches!(error.get_ref().and_then(|inner| inner.downcast_ref::<HostBudgetError>()),
                        Some(HostBudgetError::Refused(reason)) if *reason == expected),
            "fresh original authority cause: {error:?}"
        );
        Some(error)
    };
    assert!(worker.execution_grant_attempted());
    assert_eq!(worker.execution_grant_published(), positive);
    let observed = observe_guest_vm(pid, Instant::now() + Duration::from_secs(6));
    worker.cancel_guest();
    let stopped = worker.finish().unwrap();
    assert!(stopped.exit_status().is_some());
    assert!(stopped.broker_call().is_none());
    assert!(stopped.execution_observation().is_none());
    let active = stopped.into_turn();
    for pid in &observed {
        let remaining = std::process::Command::new("ps")
            .args(["-o", "pid=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        assert_eq!(remaining.status.code(), Some(1));
        assert!(remaining.stdout.is_empty() && remaining.stderr.is_empty());
    }
    assert_eq!(active.scope().scope_id, original.scope_id);
    assert_eq!(active.scope().attempt_id, original.attempt_id);
    assert_eq!(active.scope().binding, original.binding);
    assert_eq!(
        node.journal()
            .host_budget_held(&original.scope_id)
            .await
            .unwrap(),
        held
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
    provider.set_nonblocking(true).unwrap();
    assert_eq!(
        provider.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    if positive {
        assert!(
            !observed.is_empty(),
            "same public observer must see actual permitted QEMU"
        );
        assert_eq!(
            std::fs::read_to_string(&marker).unwrap(),
            "original-vm-entry\n"
        );
    } else {
        assert!(refused.is_some());
        assert!(observed.is_empty(), "fresh refusal permits no actual VM");
        assert!(
            !marker.try_exists().unwrap(),
            "no late VM entry after exact original guest wait"
        );
        gateway.set_nonblocking(true).unwrap();
        assert_eq!(
            gateway.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
    println!("original execution authority {mode}: actual Ready, one fresh original grant, permitted VM={positive}, denied marker/VM/provider work zero, exact original guest wait and full root/no new call or terminal retained; local journal scope only");
}
