//! Same public seven-invariant harness with actual original host operations.
use super::*;
use reasonbraid_adapter::{
    certify_with_bound_operations, BoxStatus, ConformanceScenario, ConformanceSuite, HarnessLimits,
    SixBoxEvidence, Trigger, Verdict, INVARIANTS,
};
use reasonbraid_node::{
    prepare_guest_fixture_sdk, GuestFixtureRun, GuestFixtureSerialCustody,
    GuestFixtureSerialResult, HostBudgetScope,
};

struct OriginalScenario {
    name: String,
    trigger: Trigger,
    join: tokio::task::JoinHandle<std::thread::Result<GuestFixtureSerialResult>>,
    tls: host_complete::TlsFixture,
    node: Node,
    local: std::sync::Arc<LocalBudget>,
    scope: HostBudgetScope,
    parent: BudgetDimensions,
    _canary: std::net::TcpListener,
    _fixture: Fixture, // Last: keep original journal/work until owners close.
}

#[tokio::test]
#[ignore = "actual original host SDK suite through shared seven-invariant kit; qualified default composite artifacts"]
async fn bound_native_original_guest_passes_shared_sdk_conformance() {
    let stub = StubControlPlane::start().await;
    let mut scenarios = Vec::new();
    let mut operations = std::collections::BTreeMap::new();
    let mut originals = Vec::new();
    // The kit's Hang branch checks cancellation strength on accepted work.
    // This actual bounded profile promises None/Ignored; no injected infinite
    // hang, confirmed stop or native wait-error qualification is claimed here.
    for (name, trigger, calls) in [
        ("guest-refuse", Trigger::Refuse, 2),
        ("guest-lose", Trigger::Lose, 4),
        ("guest-cancel-declaration", Trigger::Hang, 2),
        ("guest-complete", Trigger::Complete, 2),
    ] {
        let (fixture, node, local, prepared, config, mut request, tls, canary) =
            sdk::fixture_run(&stub, name, calls, std::time::Duration::from_secs(25)).await;
        let scope = prepared.scope().clone();
        let parent = prepared.parent().dimensions;
        let operation = scope.binding["operation_id"].as_str().unwrap().to_owned();
        let (adapter, execution) =
            prepare_guest_fixture_sdk(prepared, &request, &operation, config).unwrap();
        if trigger == Trigger::Refuse {
            request.payload["profile"] = json!("unsupported");
        }
        operations.insert(name.to_owned(), operation);
        scenarios.push(ConformanceScenario {
            name: name.into(),
            adapter,
            trigger,
            expected: GuestFixtureRun::capabilities(),
            request,
        });
        // Actual execution/result custody never belongs to the cert future.
        let join = tokio::task::spawn_blocking(move || execution.into_result());
        originals.push(OriginalScenario {
            name: name.into(),
            trigger,
            join,
            tls,
            node,
            local,
            scope,
            parent,
            _canary: canary,
            _fixture: fixture,
        });
    }
    let untested = || BoxStatus::Untested {
        reason: "not measured by this focused synthetic SDK conformance run".into(),
    };
    let boxes = SixBoxEvidence {
        stub_mechanics: BoxStatus::Qualified {
            evidence: "selected actual original Node/VM/source/synthetic TLS SDK scenarios".into(),
        },
        live_dispatch: untested(),
        credential_containment: untested(),
        manifest_entry: untested(),
        dependency_ledger: untested(),
    };
    println!(
        "original_operation_bindings={}",
        serde_json::to_string(&operations).unwrap()
    );
    let report = certify_with_bound_operations(
        ConformanceSuite {
            adapter: "reasonbraid:fixed-guest-fixture".into(),
            scenarios,
        },
        boxes,
        HarnessLimits::default(),
        operations,
    )
    .await;
    // Consume every actual original join before assertions on the report.
    let mut results = Vec::new();
    for original in &mut originals {
        results.push((&mut original.join).await);
    }
    let mut states = Vec::new();
    for original in &mut originals {
        states.push(original.tls.finish());
    }
    let report = report.unwrap();
    assert_eq!(report.verdict, Verdict::Passed, "{report:?}");
    assert!(report.digest_verifies() && report.sdk_version_matches());
    assert_eq!(report.sdk_version, "2");
    assert_eq!(report.scenarios.len(), 4);
    assert_eq!(
        report.six_box.conformance,
        BoxStatus::Qualified {
            evidence: format!(
                "7 invariants passed across 4 scenarios: {}",
                INVARIANTS.join(", ")
            ),
        }
    );
    assert!(matches!(
        report.six_box.live_dispatch,
        BoxStatus::Untested { .. }
    ));
    assert!(matches!(
        report.six_box.credential_containment,
        BoxStatus::Untested { .. }
    ));
    assert!(matches!(
        report.six_box.manifest_entry,
        BoxStatus::Untested { .. }
    ));
    assert!(matches!(
        report.six_box.dependency_ledger,
        BoxStatus::Untested { .. }
    ));
    for ((original, result), finished) in originals.iter().zip(results).zip(states) {
        let result = result.unwrap().unwrap();
        let state = &finished["state"];
        assert_eq!(state["threads_consumed"], true);
        assert_eq!(state["handler_errors"], 0);
        let requests = state["requests"].as_array().unwrap();
        match original.trigger {
            Trigger::Refuse => assert!(requests.is_empty()),
            Trigger::Lose | Trigger::Complete => assert_eq!(requests.len(), 2),
            Trigger::Hang => assert!((1..=2).contains(&requests.len())),
            Trigger::RefuseMissingBinary => unreachable!(),
        }
        for request in requests {
            assert_eq!(request["tls"], "TLSv1.3");
            assert_eq!(request["credential_in_body"], false);
            for key in [
                "path_matches",
                "host_matches",
                "authorization_matches",
                "content_type_matches",
            ] {
                assert_eq!(request[key], true);
            }
        }
        assert_eq!(original.local.consumed().await, original.parent);
        assert!(original
            .node
            .journal()
            .host_turn_finalization(&original.scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(original
            .node
            .journal()
            .pending_events()
            .await
            .unwrap()
            .is_empty());
        let (custody, _first_errors) = result.into_parts();
        match custody {
            GuestFixtureSerialCustody::Attachment(attachment)
                if original.trigger == Trigger::Refuse =>
            {
                assert_eq!(attachment.scope().binding, original.scope.binding);
                assert!(original
                    .node
                    .journal()
                    .attempt_history(&original.scope.attempt_id)
                    .await
                    .unwrap()
                    .is_empty());
            }
            GuestFixtureSerialCustody::Stopped(stopped) => {
                assert_eq!(stopped.scope().binding, original.scope.binding);
                let mut uncertain = stopped
                    .into_turn()
                    .prepare_uncertainty(
                        "SDK conformance does not establish an independently verified host goal"
                            .into(),
                    )
                    .unwrap();
                uncertain.record().await.unwrap();
            }
            GuestFixtureSerialCustody::Uncertain(mut uncertain) => {
                uncertain.record().await.unwrap();
            }
            other => panic!("unexpected actual original custody: {other:?}"),
        }
        if original.trigger != Trigger::Refuse {
            assert_eq!(
                original
                    .node
                    .journal()
                    .attempt_summary(&original.scope.attempt_id)
                    .await
                    .unwrap()
                    .status,
                "outcome_unknown"
            );
        }
        assert_eq!(original.local.consumed().await, original.parent);
        println!("actual SDK scenario {}: joins/TLS consumed, requests={}, full original root/no terminal", original.name, requests.len());
    }
    assert!(stub.events().is_empty());
    println!(
        "original_guest_sdk_certification={}",
        serde_json::to_string(&report).unwrap()
    );
}
