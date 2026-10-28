//! Actual managed reader association; a collected socket result is not safe receipt.
use super::*;

fn limits(calls: u64) -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(calls),
            input_tokens: Some(10 * calls),
            output_tokens: Some(10 * calls),
            wall_clock_seconds: Some(if calls == 1 { 10 } else { 30 }),
        },
        4096 * calls,
        16384 * calls,
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "actual original managed legacy fixture/guest/broker Ready and control reader association; supported native profile/artifacts required"]
async fn bound_guest_native_managed_control_readers() {
    let modes = [
        ("legacy-control-fixture", ClockChild::Fixture),
        ("legacy-control-guest", ClockChild::Preparation),
        ("legacy-control-broker", ClockChild::Broker),
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.iter().any(|(name, _)| *name == mode) => {
            preparation(&mode, false, false).await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes = std::fs::read(
                root.join(std::env::var("REASONBRAID_NATIVE_LEGACY_CONTROL_FACTS").unwrap()),
            )
            .unwrap();
            assert!(bytes.len() <= 1024);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(facts["stdin_socket"], true);
            assert_eq!(facts["main_exit"], 0, "{mode}: {facts}");
            assert_eq!(facts["factory_entries"], 1, "{mode}: {facts}");
            assert_eq!(facts["fifo_ends"], 2, "{mode}: {facts}");
            assert_eq!(facts["noninheritable_ends"], 2, "{mode}: {facts}");
            assert_eq!(facts["exec_survivors"], 0, "{mode}: {facts}");
            assert_eq!(facts["retired_rights_refused"], true, "{mode}: {facts}");
            assert_eq!(facts["observer_errors"], json!([]), "{mode}: {facts}");
            let socket = facts["socket_data_bytes"].as_u64().unwrap();
            let pipes = facts["pipe_data_bytes"].as_u64().unwrap();
            assert_eq!(
                socket, 0,
                "managed application data must never use the socket: {facts}"
            );
            assert!(
                pipes > 0,
                "original managed pipes must carry preparation: {facts}"
            );
            assert!(
                socket + pipes >= 4,
                "actual preparation data received: {facts}"
            );
            assert!(
                facts["socket_eofs"].as_u64().unwrap() + facts["pipe_eofs"].as_u64().unwrap() >= 1,
                "actual original parent EOF consumed: {facts}"
            );
            println!("original managed {mode}: {facts}; reader association only, no rights/origin/work/cleanup guarantee from collection");
        }
        Err(_) => {
            for (mode, child) in modes {
                native_clock_arm(
                    "legacy::bound_guest_native_managed_control_readers",
                    mode,
                    false,
                    child,
                );
            }
        }
        Ok(_) => panic!("fixed original managed family required"),
    }
}

async fn preparation(mode: &str, inherited: bool, cancelled: bool) {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) = host_calls::active_with_limits(&stub, mode, limits(2)).await;
    let scope = turn.scope().scope_id.clone();
    let root = reasonbraid_core::repository_root().unwrap();
    let request_bytes = host_process::native_inputs(
        &fixture,
        Some(
            b"-----BEGIN CERTIFICATE-----\nsynthetic preparation only\n-----END CERTIFICATE-----\n",
        ),
    );
    let provider = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let canary = inherited.then(|| ambient_canary(&fixture));
    let observer = inherited.then(|| {
        let path = fixture.join("inherited-canary");
        let pid_file = root.join(std::env::var("REASONBRAID_SOURCE_CLOCK_PID").unwrap());
        tokio::task::spawn_blocking(move || {
            let cut = Instant::now() + Duration::from_secs(5);
            while !pid_file.exists() {
                assert!(Instant::now() < cut);
                std::thread::sleep(Duration::from_millis(1));
            }
            observe_inherited_canary_path(&path);
        })
    });
    if mode.ends_with("-fixture") {
        let control = turn
            .reserve_call(limits(1))
            .await
            .unwrap()
            .prepare_control()
            .unwrap();
        let id = control.hold().call_id.clone();
        let config = reasonbraid_node::HostFixtureConfig::new(
            &relative(&root, &fixture.join("provider.json")),
            &relative(&root, &fixture.join("attempts/worker")),
            provider.local_addr().unwrap().port(),
            5000,
        )
        .unwrap();
        let launched = control
            .prepare_fixture(config)
            .unwrap()
            .launch(Instant::now() + Duration::from_secs(5));
        if let Some(observer) = observer {
            observer.await.unwrap();
        }
        let mut stopped = if inherited {
            let (error, owner) = launched.unwrap_err().into_parts();
            assert_eq!(owner.hold().call_id, id);
            assert!(owner.readiness().is_none() && !owner.grant_attempted());
            println!("original managed {mode} startup refused: {error}");
            owner.finish().unwrap()
        } else {
            let mut worker = launched.unwrap();
            let ready = worker.receive_ready().unwrap();
            assert_eq!(ready.request_bytes(), request_bytes as u64);
            assert_eq!(ready.output_tokens(), 8);
            assert!(!worker.grant_attempted() && worker.dispatch_fact().is_none());
            worker.finish().unwrap()
        };
        assert_eq!(
            stopped.exit_status().unwrap().code(),
            Some(if inherited { 1 } else { 0 })
        );
        assert!(stopped.was_started());
        assert_eq!(stopped.readiness().is_some(), !inherited);
        let fact = stopped.resolve().await.unwrap();
        assert!(matches!(fact.event, HostCallEvent::Unused { .. }));
        drop(stopped);
        let facts = node.journal().host_call_facts(&id).await.unwrap();
        assert_eq!(facts.len(), 1);
        assert!(matches!(facts[0].event, HostCallEvent::Unused { .. }));
    } else {
        let gateway = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let config = native_config(&fixture, gateway.local_addr().unwrap().port(), 5000);
        let sources = if mode.ends_with("-guest") {
            config.prepare_sources().unwrap()
        } else {
            assert!(mode.ends_with("-broker"));
            config.prepare_broker_sources().unwrap()
        };
        let prepared = turn
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        let launched = if mode.ends_with("-guest") {
            prepared
                .launch(Instant::now() + Duration::from_secs(5))
                .await
        } else {
            let policy = HostGuestCallPolicy::new(
                &relative(&root, &fixture.join("provider.json")),
                provider.local_addr().unwrap().port(),
                limits(1),
                2000,
            )
            .unwrap();
            prepared
                .launch_broker(
                    policy,
                    relative(&root, &fixture.join("attempts/worker/certificate.pem")),
                    Instant::now() + Duration::from_secs(5),
                )
                .await
        };
        if let Some(observer) = observer {
            observer.await.unwrap();
        }
        let stopped = if inherited {
            let (error, owner) = launched.unwrap_err().into_parts();
            assert_eq!(owner.turn().scope().scope_id, scope);
            assert!(!owner.execution_grant_attempted() && !owner.execution_grant_published());
            println!("original managed {mode} startup refused: {error}");
            owner.finish().unwrap()
        } else {
            let worker = launched.unwrap();
            assert_eq!(worker.receive_ready().unwrap().scope_id(), scope);
            assert!(!worker.execution_grant_attempted() && !worker.execution_grant_published());
            if cancelled {
                worker.cancel_guest();
                worker.cancel_guest(); // Original cancellation is idempotent.
                observe_original_source_exit(&root, Instant::now() + Duration::from_secs(3));
            }
            worker.finish().unwrap()
        };
        assert_eq!(
            stopped.exit_status().unwrap().code(),
            Some(if inherited { 1 } else { 0 })
        );
        assert_eq!(stopped.readiness().is_some(), !inherited);
        assert!(stopped.broker_call().is_none() && stopped.execution_observation().is_none());
        assert_eq!(stopped.into_turn().scope().scope_id, scope);
        gateway.set_nonblocking(true).unwrap();
        assert_eq!(
            gateway.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
    if let Some((file, flags)) = canary {
        rustix::io::fcntl_setfd(&file, flags).unwrap();
        assert_eq!(
            std::fs::read(fixture.join("inherited-canary")).unwrap(),
            b"owned native descriptor canary\n"
        );
    }
    provider.set_nonblocking(true).unwrap();
    assert_eq!(
        provider.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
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

#[tokio::test]
#[ignore = "actual fixed managed inherited-FD refusals and original guest cancellation; selected calibrated native profile/artifacts required"]
async fn bound_legacy_native_inheritance_and_cancellation() {
    let modes = [
        ("legacy-inherit-fixture", ClockChild::Fixture),
        ("legacy-inherit-guest", ClockChild::Preparation),
        ("legacy-inherit-broker", ClockChild::Broker),
        ("legacy-cancel-guest", ClockChild::Preparation),
        ("legacy-cancel-broker", ClockChild::Broker),
    ];
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode) if modes.iter().any(|(name, _)| *name == mode) => {
            preparation(
                &mode,
                mode.starts_with("legacy-inherit-"),
                mode.starts_with("legacy-cancel-"),
            )
            .await;
            println!("original managed {mode}: exact failed/running child consumed, original turn/full Root retained, no grant/Call/VM/provider/terminal");
        }
        Err(_) => {
            for (mode, child) in modes {
                native_clock_arm(
                    "legacy::bound_legacy_native_inheritance_and_cancellation",
                    mode,
                    false,
                    child,
                );
            }
        }
        Ok(_) => panic!("fixed original legacy fault arm required"),
    }
}

#[tokio::test]
#[ignore = "actual original legacy fixture cut, delayed exec and queued grant with owned valid TLS; calibrated runtime required"]
async fn bound_legacy_native_original_fixture_clock() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("legacy-clock-positive") => fixture_clock(false).await,
        Ok("legacy-clock-late") => fixture_clock(true).await,
        Err(_) => {
            for mode in ["legacy-clock-positive", "legacy-clock-late"] {
                native_clock_arm(
                    "legacy::bound_legacy_native_original_fixture_clock",
                    mode,
                    true,
                    ClockChild::Fixture,
                );
            }
        }
        Ok(_) => panic!("fixed original legacy clock arm required"),
    }
}

async fn fixture_clock(late: bool) {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, turn) =
        host_calls::active_with_limits(&stub, "legacy-fixture-clock", limits(2)).await;
    let scope = turn.scope().scope_id.clone();
    let root = reasonbraid_core::repository_root().unwrap();
    let request_bytes = host_process::native_inputs(&fixture, None);
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready", "owned TLS startup: {ready}");
    let config = reasonbraid_node::HostFixtureConfig::new(
        &relative(&root, &fixture.join("provider.json")),
        &relative(&root, &fixture.join("attempts/worker")),
        u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
        3000,
    )
    .unwrap();
    let prepared = turn
        .reserve_call(limits(1))
        .await
        .unwrap()
        .prepare_control()
        .unwrap()
        .prepare_fixture(config)
        .unwrap();
    let call = prepared.hold().call_id.clone();
    let before = Instant::now();
    let pid_file = root.join(std::env::var("REASONBRAID_SOURCE_CLOCK_PID").unwrap());
    // Observe the original exec wrapper before its fixed delay. The parent's
    // observation is later than spawn/Node's launch origin, giving an upper
    // bound on the actual Node cut even when launch waits for a causal preface.
    // This timestamp is test observation, never an admitted runtime clock.
    let (mut worker, spawned_by) = std::thread::scope(|threads| {
        let observation = threads.spawn(|| {
            while !pid_file.exists() {
                assert!(before.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(1));
            }
            Instant::now()
        });
        let worker = prepared.launch(before + Duration::from_secs(5)).unwrap();
        (worker, observation.join().unwrap())
    });
    assert!(spawned_by.duration_since(before) < Duration::from_millis(500));
    assert_eq!(
        worker.receive_ready().unwrap().request_bytes(),
        request_bytes as u64
    );
    assert_eq!(
        worker.config().lifetime_ms(),
        3000,
        "original configuration cut retained"
    );
    let paused = late.then(|| PausedChild::stop(&root));
    worker
        .grant(Instant::now() + Duration::from_millis(250))
        .await
        .unwrap();
    assert!(matches!(
        worker.dispatch_fact().unwrap().event,
        HostCallEvent::Dispatch
    ));
    if let Some(paused) = paused {
        let after_original_cut = spawned_by + Duration::from_millis(3100);
        std::thread::sleep(after_original_cut.saturating_duration_since(Instant::now()));
        drop(paused); // Exact held child resumes while Node control stays open.
        observe_original_source_exit(&root, Instant::now() + Duration::from_secs(4));
    }
    let completion = worker
        .receive_completion(Instant::now() + Duration::from_secs(5))
        .map(|value| (value.calls(), value.input_tokens(), value.output_tokens()))
        .map_err(|error| error.to_string());
    let (mut stopped, finish_error) = match worker.finish() {
        Ok(stopped) => (stopped, None),
        Err(failure) => {
            let (error, owner) = failure.into_parts();
            // Retain the actual first refusal and original already-reaped
            // owner. Explicitly consume remaining custody; no signal, guessed
            // child or wait retry can replace a successfully reaped child.
            println!(
                "original legacy finish refusal retained: {error}; completion retained={:?}",
                owner.completion()
            );
            (owner.finish().unwrap(), Some(error))
        }
    };
    assert!(stopped.exit_status().is_some());
    let resolved = stopped.resolve().await.unwrap().event.clone();
    drop(stopped);
    let observed = tls.finish();
    assert_eq!(observed["state"]["threads_consumed"], true);
    assert_eq!(observed["state"]["handler_errors"], 0);
    let requests = observed["state"]["requests"].as_array().unwrap();
    for request in requests {
        assert_eq!(request["method"], "POST");
        assert_eq!(request["tls"], "TLSv1.3");
        for key in [
            "path_matches",
            "host_matches",
            "body_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(request[key], true, "original TLS request {key}");
        }
        assert_eq!(request["credential_in_body"], false);
    }
    assert_eq!(local.consumed().await, host_calls::parent());
    let facts = node.journal().host_call_facts(&call).await.unwrap();
    assert_eq!(facts.len(), 2);
    assert!(matches!(facts[0].event, HostCallEvent::Dispatch));
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .is_none());
    assert!(stub.events().is_empty());
    println!("original legacy fixture late={late}, spawn upper={:?}, elapsed={:?}, completion={completion:?}, finish_error={finish_error:?}, fact={resolved:?}, POSTs={}; original child/TLS consumed, full parent/no terminal", spawned_by.duration_since(before), before.elapsed(), requests.len());
    assert!(
        finish_error.is_none(),
        "managed cleanup must preserve clean original pipe custody: {finish_error:?}"
    );
    if late {
        assert!(
            requests.is_empty(),
            "queued legacy grant must not permit POST beyond actual original Node cut"
        );
        assert!(completion.is_err());
        assert!(matches!(resolved, HostCallEvent::OutcomeUnknown { .. }));
    } else {
        assert_eq!(requests.len(), 1);
        assert_eq!(completion.unwrap(), (1, Some(1), Some(1)));
        assert!(matches!(resolved, HostCallEvent::Completed { .. }));
    }
}
