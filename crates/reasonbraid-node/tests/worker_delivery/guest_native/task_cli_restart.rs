//! Real process boundaries with original journal state; synthetic peer only.
use super::task_work::{limits, parent};
use super::*;
use reasonbraid_node::GuestTaskRun;
use sha2::{Digest, Sha256};

type AttemptSnapshot = (String, Option<String>, Option<String>, String, String);

async fn snapshot(pool: &sqlx::SqlitePool, attempt: &str) -> AttemptSnapshot {
    sqlx::query_as("SELECT status,evidence,provider_request_id,created_at,updated_at FROM attempts WHERE attempt_id=?")
        .bind(attempt).fetch_one(pool).await.unwrap()
}

async fn scope(pool: &sqlx::SqlitePool, attempt: &str) -> (String, String) {
    sqlx::query_as("SELECT s.scope_id,c.closed_at FROM host_budget_scopes s JOIN host_budget_closures c ON c.scope_id=s.scope_id WHERE s.attempt_id=?")
        .bind(attempt).fetch_one(pool).await.unwrap()
}

async fn deny_new_work(node: &Node, raw: &str, tag: &str) -> String {
    let mut payload: Value = serde_json::from_str(raw).unwrap();
    // This is a NEW original command, not an edit of the admitted original.
    payload["reservation"]["dimensions"]["calls"] = json!(1);
    task_cli_goal::record_work(
        node,
        &payload.to_string(),
        tag,
        "2",
        "Fresh central refusal bounds restart without any producer",
    )
    .await
    .0
}

fn fresh_enrollment(fixture: &Fixture, stub: &StubControlPlane, first_cert: &[u8]) {
    assert_ne!(std::fs::read(fixture.join("cert.der")).unwrap(), first_cert);
    assert_eq!(stub.cli_activity().0, 2);
    let fingerprints = stub.cli_enrollment_fingerprints();
    assert_eq!(fingerprints.len(), 2);
    assert_ne!(fingerprints[0].0, fingerprints[1].0);
    assert_ne!(fingerprints[0].1, fingerprints[1].1);
}

#[tokio::test]
#[ignore = "actual task CLI same-journal unknown restart/fresh synthetic enrollment/no reexecution; no VM/provider"]
async fn task_cli_restart_keeps_original_unknown_and_first_evidence() {
    let stub = StubControlPlane::start_for_cli(
        std::collections::BTreeMap::from([(TENANT.into(), 7)]),
        task_cli::identity(),
    )
    .await;
    let (fixture, node, _local, operation, _work, raw) = task_binding::seeded_with_spec(
        &stub,
        "task-cli-restart-unknown",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original unknown restart Ω".into(),
        },
    )
    .await;
    let config = task_cli::configuration(&fixture);
    let first = task_cli::run_configured_cli(
        &fixture,
        &node,
        &stub,
        parent(),
        &config,
        Duration::from_secs(40),
        "initial.log",
    )
    .await;
    assert!(
        first.contains("original task completion unverified"),
        "{first}"
    );
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "outcome_unknown");
    let attempt = attempts[0].attempt_id.clone();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let before = snapshot(&pool, &attempt).await;
    let history = node.journal().attempt_history(&attempt).await.unwrap();
    let original_scope = scope(&pool, &attempt).await;
    let first_cert = std::fs::read(fixture.join("cert.der")).unwrap();
    let denied = deny_new_work(&node, &raw, "cmd_unknown_restart_refusal").await;
    stub.replace_cli_identity(task_cli::identity());
    let output = task_cli::run_configured_cli(
        &fixture,
        &node,
        &stub,
        parent(),
        &config,
        Duration::from_secs(40),
        "restart.log",
    )
    .await;
    assert!(
        output.contains("host limits exceed metered parent dimensions"),
        "{output}"
    );
    assert!(!output.contains("completion unverified"), "{output}");
    fresh_enrollment(&fixture, &stub, &first_cert);
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(snapshot(&pool, &attempt).await, before);
    assert_eq!(
        node.journal().attempt_history(&attempt).await.unwrap(),
        history
    );
    assert_eq!(scope(&pool, &attempt).await, original_scope);
    assert!(node
        .journal()
        .attempts_for_operation(&denied)
        .await
        .unwrap()
        .is_empty());
    assert!(node
        .journal()
        .host_turn_finalization(&original_scope.0)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(!fixture.join("runtime-attempts").exists());
    let saved:String=sqlx::query_scalar("SELECT c.payload FROM commands c JOIN operations o ON o.command_id=c.command_id WHERE o.operation_id=?")
        .bind(&operation).fetch_one(&pool).await.unwrap();
    assert_eq!(saved, raw);
    pool.close().await;
}

#[tokio::test]
#[ignore = "actual CLI VM goal/pending ACK failure/restart preserves original event and no second execution; qualified task artifacts required"]
async fn task_cli_restart_delivers_original_known_event_without_new_work() {
    let stub = StubControlPlane::start_for_cli(
        std::collections::BTreeMap::from([(TENANT.into(), 7)]),
        task_cli::identity(),
    )
    .await;
    let (fixture, node, _local, operation, work, raw) = task_binding::seeded_with_spec(
        &stub,
        "task-cli-restart-known",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original durable restart goal 雪".into(),
        },
    )
    .await;
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TRIGGER block_cli_outgoing_ack BEFORE UPDATE OF acked_at ON outgoing_events BEGIN SELECT RAISE(FAIL,'blocked original outgoing ack'); END")
        .execute(&pool).await.unwrap();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(&fixture, None);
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
    assert_eq!(ready["phase"], "ready");
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = task_cli_goal::configuration(
        &fixture,
        native_config(&fixture, listener.local_addr().unwrap().port(), 18000),
        u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
    );
    let first = task_cli::run_configured_cli(
        &fixture,
        &node,
        &stub,
        parent(),
        &config,
        Duration::from_secs(40),
        "initial.log",
    )
    .await;
    let finished = tls.finish();
    // The first actual CLI/native/SDK/source/VM/TLS joins precede restart.
    assert!(first.contains("blocked original outgoing ack"), "{first}");
    let requests: Vec<_> = std::fs::read_dir(fixture.join("attempts"))
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("call-"))
        .map(|entry| std::fs::read(entry.path().join("request.json")).unwrap())
        .collect();
    assert_eq!(requests.len(), 1);
    let task = GuestTaskRun::from_work(
        &work,
        UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
    )
    .unwrap();
    assert!(task.matches_source_request(&requests[0]));
    assert!(outer::host_goal(
        &finished["state"],
        &format!("{:x}", Sha256::digest(&requests[0]))
    ));
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "completed");
    let attempt = attempts[0].attempt_id.clone();
    let before = snapshot(&pool, &attempt).await;
    let history = node.journal().attempt_history(&attempt).await.unwrap();
    let original_scope = scope(&pool, &attempt).await;
    let receipt = node
        .journal()
        .host_turn_finalization(&original_scope.0)
        .await
        .unwrap()
        .unwrap();
    let pending = node.journal().pending_events().await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].event_id, receipt.event().event_id);
    let first_events = stub.events();
    assert_eq!(first_events.len(), 1);
    let mut runtime_before: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    runtime_before.sort();
    let first_cert = std::fs::read(fixture.join("cert.der")).unwrap();
    sqlx::query("DROP TRIGGER block_cli_outgoing_ack")
        .execute(&pool)
        .await
        .unwrap();
    let denied = deny_new_work(&node, &raw, "cmd_known_restart_refusal").await;
    stub.replace_cli_identity(task_cli::identity());
    let output = task_cli::run_configured_cli(
        &fixture,
        &node,
        &stub,
        parent(),
        &config,
        Duration::from_secs(40),
        "restart.log",
    )
    .await;
    assert!(
        output.contains("host limits exceed metered parent dimensions"),
        "{output}"
    );
    assert!(!output.contains("completion unverified"), "{output}");
    fresh_enrollment(&fixture, &stub, &first_cert);
    let events = stub.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0], events[1]);
    assert_eq!(events[0], first_events[0]);
    assert_eq!(events[1].channel_version, HOST_TERMINAL_REPORT_VERSION);
    assert_eq!(events[1].event_id, receipt.event().event_id);
    assert_eq!(events[1].payload, receipt.event().payload);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(snapshot(&pool, &attempt).await, before);
    assert_eq!(
        node.journal().attempt_history(&attempt).await.unwrap(),
        history
    );
    assert_eq!(scope(&pool, &attempt).await, original_scope);
    let replay = node
        .journal()
        .host_turn_finalization(&original_scope.0)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(replay.recorded_at(), receipt.recorded_at());
    assert_eq!(replay.charge(), receipt.charge());
    assert_eq!(replay.event().event_id, receipt.event().event_id);
    assert!(node
        .journal()
        .attempts_for_operation(&denied)
        .await
        .unwrap()
        .is_empty());
    let mut runtime_after: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    runtime_after.sort();
    assert_eq!(runtime_after, runtime_before);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_budget_scopes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    pool.close().await;
    drop(listener);
}
