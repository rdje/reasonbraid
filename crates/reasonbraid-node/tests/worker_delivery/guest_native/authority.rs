//! Selected native grant boundaries; journal transitions are not central issuer proof.
use super::*;
use reasonbraid_node::{GuestSourceCall, HostBudgetError, HostGuestWorker};

#[tokio::test]
#[ignore = "actual original VM/source Ready and valid TLS; fresh local scope/epoch provider refusal, calibrated native runtime required"]
async fn bound_guest_native_provider_authority() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode)
            if matches!(
                mode.as_str(),
                "provider-authority-positive"
                    | "provider-authority-closed"
                    | "provider-authority-revoked"
            ) =>
        {
            native_exchange(Some(&mode)).await
        }
        Err(_) => {
            for mode in [
                "provider-authority-positive",
                "provider-authority-closed",
                "provider-authority-revoked",
            ] {
                native_clock_arm(
                    "authority::bound_guest_native_provider_authority",
                    mode,
                    false,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed provider authority arm required"),
    }
}

fn provider_cause(error: &std::io::Error, mode: &str) -> bool {
    let expected = if mode == "provider-authority-closed" {
        "host budget scope is closed"
    } else {
        "host cached allow is stale, future-dated or refused"
    };
    matches!(error.get_ref().and_then(|inner| inner.downcast_ref::<HostBudgetError>()),
             Some(HostBudgetError::Refused(reason)) if *reason == expected)
}

// Collect assertion data while preserving the actual producer/guest loans.
// The caller checks it after consuming original source/guest/VM/TLS ownership.
pub(super) async fn refuse_provider(
    source: &mut GuestSourceCall<'_>,
    worker: &HostGuestWorker,
    node: &Node,
    mode: &str,
) -> Vec<String> {
    let scope = worker.turn().scope().scope_id.clone();
    let GuestSourceCallCustody::Ready(owner) = source.custody() else {
        unreachable!("actual original source Ready checked by caller")
    };
    let id = owner.hold().call_id.clone();
    assert!(!owner.grant_attempted() && owner.dispatch_fact().is_none());
    let held = node.journal().host_budget_held(&scope).await.unwrap();
    assert!(node
        .journal()
        .host_call_facts(&id)
        .await
        .unwrap()
        .is_empty());
    if mode == "provider-authority-closed" {
        node.journal()
            .close_host_budget_scope(&scope, UtcTimestamp::now())
            .await
            .unwrap();
    } else {
        assert_eq!(mode, "provider-authority-revoked");
        node.journal()
            .set_revocation_epoch_for(TENANT, 8)
            .await
            .unwrap();
    }
    let mut failures = Vec::new();
    let phase = source.grant().await;
    let original_refusal = match source.custody() {
        GuestSourceCallCustody::GrantFailed { error, owner } => {
            provider_cause(error, mode)
                && owner.grant_attempted()
                && owner.dispatch_fact().is_none()
                && owner.hold().call_id == id
        }
        _ => false,
    };
    if phase != GuestSourceCallPhase::GrantFailed || !original_refusal {
        failures.push(format!("fresh provider refusal: {:?}", source.custody()));
    }
    if source.grant().await != phase {
        failures.push("one original grant attempt changed on repeat".into());
    }
    if !node
        .journal()
        .host_call_facts(&id)
        .await
        .unwrap()
        .is_empty()
    {
        failures.push("fresh refused provider acquired a call fact".into());
    }
    let uncertainty = worker
        .prepare_uncertainty(
            "original provider grant refused after source readiness; outer work unresolved".into(),
        )
        .unwrap();
    if let Err(error) = uncertainty.record().await {
        failures.push(format!("original outer uncertainty: {error}"));
    }
    assert_eq!(
        source.finish(),
        GuestSourceCallPhase::Stopped,
        "{:?}",
        source.custody()
    );
    let GuestSourceCallCustody::Stopped { owner, prior } = source.custody() else {
        unreachable!("actual stopped source owner required")
    };
    if !(owner.was_started()
        && owner.exit_status().is_some()
        && owner.completion().is_none()
        && owner.hold().call_id == id
        && owner.grant_attempted()
        && owner.dispatch_fact().is_none()
        && prior
            .as_ref()
            .is_some_and(|error| provider_cause(error, mode)))
    {
        failures.push("original source/refusal custody changed at direct cleanup".into());
    }
    let phase = source.record_fact().await;
    if phase != GuestSourceCallPhase::FactRecorded {
        failures.push(format!("original stopped proof: {:?}", source.custody()));
    }
    let facts = node.journal().host_call_facts(&id).await.unwrap();
    if !(facts.len() == 1 && matches!(facts[0].event, HostCallEvent::Unused { .. })) {
        failures.push(format!("original stopped provider fact: {facts:?}"));
    }
    if node.journal().host_budget_held(&scope).await.unwrap() != held {
        failures.push("original source hold changed across refused grant".into());
    }
    drop(uncertainty);
    failures
}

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

pub(super) async fn execution(mode: &str) {
    execution_case(mode, GuestBrokerRoute::OneCall).await;
}

pub(super) async fn execution_case(mode: &str, route: GuestBrokerRoute) {
    let input_custody = mode.starts_with("execution-custody-");
    let positive = matches!(
        mode,
        "execution-authority-positive" | "execution-custody-positive"
    );
    assert!(
        positive
            || matches!(
                mode,
                "execution-authority-closed"
                    | "execution-authority-revoked"
                    | "execution-custody-runtime"
                    | "execution-custody-provider"
                    | "execution-custody-ca"
                    | "execution-custody-mode"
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
    // This earlier sample is conservative relative to the private launch cut;
    // it supplies no renewed time or worker authority.
    let guest_cut = Instant::now() + Duration::from_millis(config.lifetime_ms());
    let sources = match route {
        GuestBrokerRoute::OneCall => config.prepare_source_broker_sources().unwrap(),
        GuestBrokerRoute::Serial => config.prepare_serial_broker_sources().unwrap(),
    };
    let prepared = turn
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(sources)
        .unwrap();
    let certificate = relative(&root, &fixture.join("attempts/worker/certificate.pem"));
    let worker = match route {
        GuestBrokerRoute::OneCall => {
            prepared
                .launch_source_broker(policy, certificate, Instant::now() + Duration::from_secs(5))
                .await
        }
        GuestBrokerRoute::Serial => {
            prepared
                .launch_serial_broker(policy, certificate, Instant::now() + Duration::from_secs(5))
                .await
        }
    }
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
    let paused = input_custody.then(|| PausedChild::stop_pid(pid));
    if mode == "execution-authority-closed" {
        node.journal()
            .close_host_budget_scope(&original.scope_id, UtcTimestamp::now())
            .await
            .unwrap();
    } else if mode == "execution-authority-revoked" {
        node.journal()
            .set_revocation_epoch_for(TENANT, 8)
            .await
            .unwrap();
    }
    let result = worker.grant_execution().await;
    let refused = if positive || input_custody {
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
    assert_eq!(
        worker.execution_grant_published(),
        positive || input_custody
    );
    if input_custody && !positive {
        match mode {
            "execution-custody-runtime" => custody::replace_input(&fixture.join("runtime.json")),
            "execution-custody-provider" => custody::replace_input(&fixture.join("provider.json")),
            "execution-custody-ca" => {
                custody::replace_input(&fixture.join("attempts/worker/certificate.pem"))
            }
            "execution-custody-mode" => std::fs::set_permissions(
                fixture.join("runtime.json"),
                std::fs::Permissions::from_mode(0o644),
            )
            .unwrap(),
            _ => unreachable!("fixed execution input mutation checked"),
        }
    }
    drop(paused); // resume exact original guest before any original wait
    let observed = observe_guest_vm(
        pid,
        if input_custody && !positive {
            guest_cut
        } else {
            Instant::now() + Duration::from_secs(6)
        },
    );
    if input_custody && !positive {
        assert!(
            Instant::now() + Duration::from_millis(500) < guest_cut,
            "guest input refusal must precede conservative original cut by500ms"
        );
        let uncertainty = worker
            .prepare_uncertainty(
                "protected guest input changed after queued execution grant; outer work unresolved"
                    .into(),
            )
            .unwrap();
        uncertainty.record().await.unwrap();
        drop(uncertainty);
    }
    worker.cancel_guest();
    let stopped = worker.finish().unwrap();
    assert!(stopped.exit_status().is_some());
    if input_custody && !positive {
        assert_eq!(stopped.exit_status().unwrap().code(), Some(1));
    }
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
        assert_eq!(refused.is_some(), !input_custody);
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
    println!("original execution boundary {mode}: actual Ready, grant published={}, permitted VM={positive}, denied marker/VM/provider work zero, exact original guest wait and full root/no new call or terminal retained; local owned journal only", positive || input_custody);
}
