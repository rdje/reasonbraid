//! Real CLI refusal/unknown controls against a synthetic channel peer.
use super::task_work::{limits, parent};
use super::*;

pub(super) fn identity() -> Value {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["synthetic-node.invalid".into()])
        .unwrap()
        .self_signed(&key)
        .unwrap();
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    json!({"cert_der":hex(cert.der()),"key_der":hex(&key.serialize_der()),
        "cert_fingerprint":"synthetic-cli-control"})
}

pub(super) fn configuration(fixture: &Fixture) -> String {
    let root = reasonbraid_core::repository_root().unwrap();
    let base = relative(&root, fixture.path());
    let value = json!({
        "version":1,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,
            "output_tokens":4096,"wall_clock_seconds":30,
            "request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":format!("{base}/missing-runtime.json"),
            "artifacts":format!("{base}/missing-artifacts"),"host_control_port":4312,
            "lifetime_ms":18000},
        "call":{"provider_profile":format!("{base}/missing-provider.json"),
            "fixture_port":4313,"lifetime_ms":5000,"limits":{"calls":1,
                "input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,
                "request_bytes":131072,"response_bytes":131072}},
        "certificate":format!("{base}/missing-certificate.pem")
    });
    let path = fixture.join("worker.json");
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    relative(&root, &path)
}

async fn run_cli(
    fixture: &Fixture,
    node: &Node,
    stub: &StubControlPlane,
    ceiling: BudgetDimensions,
) -> String {
    let config = configuration(fixture);
    run_configured_cli(
        fixture,
        node,
        stub,
        ceiling,
        &config,
        Duration::from_secs(40),
        "cli.log",
    )
    .await
}

pub(super) async fn run_configured_cli(
    fixture: &Fixture,
    node: &Node,
    stub: &StubControlPlane,
    ceiling: BudgetDimensions,
    config: &str,
    timeout: Duration,
    log_name: &str,
) -> String {
    let enrollments = stub.cli_activity().0;
    let generation = uuid::Uuid::now_v7();
    let token = format!("synthetic-cli-token-{generation}");
    let nonce = format!("synthetic-cli-nonce-{generation}");
    let output = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(fixture.join(log_name))
        .unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_rb-node"))
        .kill_on_drop(true)
        .arg("--journal")
        .arg(node.journal().path())
        .args([
            "--server",
            stub.base_url(),
            "--node-id",
            node.node_id(),
            "--guest-task-config",
            config,
            "--enroll-token",
            &token,
            "--enroll-nonce",
            &nonce,
            "--poll-ms",
            "5",
            "--heartbeat-ms",
            "5",
            "--local-ceiling",
            &serde_json::to_string(&ceiling).unwrap(),
        ])
        .stdout(output.try_clone().unwrap())
        .stderr(output)
        .spawn()
        .unwrap();
    let result = tokio::time::timeout(timeout, child.wait()).await;
    let status = match result {
        Ok(result) => result.unwrap(),
        Err(_) => {
            child.start_kill().unwrap();
            let status = child.wait().await.unwrap();
            panic!("CLI did not return through its owning teardown; reaped {status}");
        }
    };
    let output = std::fs::read_to_string(fixture.join(log_name)).unwrap();
    assert_eq!(status.code(), Some(1), "{output}");
    assert!(output.contains("fatal worker error"), "{output}");
    assert!(!output.contains("panicked at"), "{output}");
    assert_eq!(stub.cli_activity().0, enrollments + 1);
    output
}

#[tokio::test]
#[ignore = "actual Darwin arm64 task CLI and synthetic enrollment, original central/local refusal; no VM/provider"]
async fn task_cli_budget_denials_return_without_original_candidate_or_report() {
    for case in ["central", "local"] {
        let stub = StubControlPlane::start_for_cli(
            std::collections::BTreeMap::from([(TENANT.into(), 7)]),
            identity(),
        )
        .await;
        let mut reservation = parent();
        if case == "central" {
            reservation.calls = Some(1);
        }
        let (fixture, node, _local, operation, _work, raw) = task_binding::seeded_with_spec(
            &stub,
            &format!("task-cli-{case}"),
            None,
            task_binding::TaskSpec {
                parent: reservation,
                limits: limits(),
                objective: "Original CLI refusal Ω".into(),
            },
        )
        .await;
        let mut ceiling = parent();
        if case == "local" {
            ceiling.calls = Some(2);
        }
        let output = run_cli(&fixture, &node, &stub, ceiling).await;
        let expected = if case == "central" {
            "host limits exceed metered parent dimensions"
        } else {
            "headroom"
        };
        assert!(output.contains(expected), "{output}");
        assert!(node
            .journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .is_empty());
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        for table in [
            "host_budget_scopes",
            "host_call_holds",
            "host_budget_closures",
            "host_turn_finalizations",
        ] {
            let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(count, 0, "{case}: {table}");
        }
        let saved: String = sqlx::query_scalar("SELECT payload FROM commands")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(saved, raw);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!fixture.join("runtime-attempts").exists());
        pool.close().await;
    }
}

#[tokio::test]
#[ignore = "actual task CLI owns failed pre-ack source preparation and fatal teardown; no qualified runtime or provider opened"]
async fn task_cli_preack_unknown_returns_with_original_unfinalized_scope() {
    let stub = StubControlPlane::start_for_cli(
        std::collections::BTreeMap::from([(TENANT.into(), 7)]),
        identity(),
    )
    .await;
    let (fixture, node, _local, operation, _work, raw) = task_binding::seeded_with_spec(
        &stub,
        "task-cli-preack",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original CLI pre-ack unknown Ω".into(),
        },
    )
    .await;
    let output = run_cli(&fixture, &node, &stub, parent()).await;
    assert!(
        output.contains("original task completion unverified"),
        "{output}"
    );
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "outcome_unknown");
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let scopes: Vec<(String, String, i64)> =
        sqlx::query_as("SELECT scope_id,attempt_id,calls FROM host_budget_scopes")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(scopes.len(), 1);
    assert_eq!(scopes[0].1, attempts[0].attempt_id);
    assert_eq!(scopes[0].2, 2);
    assert!(node
        .journal()
        .host_turn_finalization(&scopes[0].0)
        .await
        .unwrap()
        .is_none());
    // Uncertainty closes further admission before recording outcome_unknown.
    // That closure is not a terminal settlement or a refund.
    let closed: Vec<String> = sqlx::query_scalar("SELECT scope_id FROM host_budget_closures")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(closed, vec![scopes[0].0.clone()]);
    for table in ["host_call_holds", "host_turn_finalizations"] {
        let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0, "{table}");
    }
    let saved: String = sqlx::query_scalar("SELECT payload FROM commands")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(saved, raw);
    assert_eq!(
        serde_json::from_str::<Value>(&saved).unwrap()["reservation"]["dimensions"],
        json!(parent())
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(!fixture.join("runtime-attempts").exists());
    pool.close().await;
}
