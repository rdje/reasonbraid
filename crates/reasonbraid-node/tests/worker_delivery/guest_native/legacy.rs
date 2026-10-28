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
            preparation(&mode).await;
            let root = reasonbraid_core::repository_root().unwrap();
            let bytes = std::fs::read(
                root.join(std::env::var("REASONBRAID_NATIVE_LEGACY_CONTROL_FACTS").unwrap()),
            )
            .unwrap();
            assert!(bytes.len() <= 1024);
            let facts: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(facts["stdin_socket"], true);
            assert_eq!(facts["main_exit"], 0, "{mode}: {facts}");
            let socket = facts["socket_data_bytes"].as_u64().unwrap();
            let pipes = facts["pipe_data_bytes"].as_u64().unwrap();
            assert_ne!(
                socket > 0,
                pipes > 0,
                "one observed active transport: {facts}"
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

async fn preparation(mode: &str) {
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
    if mode == "legacy-control-fixture" {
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
        let mut worker = control
            .prepare_fixture(config)
            .unwrap()
            .launch(Instant::now() + Duration::from_secs(5))
            .unwrap();
        let ready = worker.receive_ready().unwrap();
        assert_eq!(ready.request_bytes(), request_bytes as u64);
        assert_eq!(ready.output_tokens(), 8);
        assert!(!worker.grant_attempted() && worker.dispatch_fact().is_none());
        let mut stopped = worker.finish().unwrap();
        assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
        assert!(stopped.was_started() && stopped.readiness().is_some());
        let fact = stopped.resolve().await.unwrap();
        assert!(matches!(fact.event, HostCallEvent::Unused { .. }));
        drop(stopped);
        let facts = node.journal().host_call_facts(&id).await.unwrap();
        assert_eq!(facts.len(), 1);
        assert!(matches!(facts[0].event, HostCallEvent::Unused { .. }));
    } else {
        let gateway = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let config = native_config(&fixture, gateway.local_addr().unwrap().port(), 5000);
        let sources = if mode == "legacy-control-guest" {
            config.prepare_sources().unwrap()
        } else {
            assert_eq!(mode, "legacy-control-broker");
            config.prepare_broker_sources().unwrap()
        };
        let prepared = turn
            .prepare_guest_control()
            .unwrap()
            .prepare_guest_worker(sources)
            .unwrap();
        let worker = if mode == "legacy-control-guest" {
            prepared
                .launch(Instant::now() + Duration::from_secs(5))
                .await
                .unwrap()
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
                .unwrap()
        };
        assert_eq!(worker.receive_ready().unwrap().scope_id(), scope);
        assert!(!worker.execution_grant_attempted() && !worker.execution_grant_published());
        let stopped = worker.finish().unwrap();
        assert_eq!(stopped.exit_status().unwrap().code(), Some(0));
        assert!(stopped.readiness().is_some());
        assert!(stopped.broker_call().is_none() && stopped.execution_observation().is_none());
        assert_eq!(stopped.into_turn().scope().scope_id, scope);
        gateway.set_nonblocking(true).unwrap();
        assert_eq!(
            gateway.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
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
