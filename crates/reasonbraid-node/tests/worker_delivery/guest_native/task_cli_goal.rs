//! Actual CLI task success; the following local refusal owns process shutdown.
use super::task_work::{limits, parent};
use super::*;
use reasonbraid_node::GuestTaskRun;
use sha2::{Digest, Sha256};

pub(super) fn configuration(fixture: &Fixture, guest: HostGuestConfig, port: u16) -> String {
    let root = reasonbraid_core::repository_root().unwrap();
    let value = json!({
        "version":1,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,
            "output_tokens":4096,"wall_clock_seconds":30,"request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":guest.runtime_profile(),"artifacts":guest.artifacts(),
            "host_control_port":guest.host_control_port(),"lifetime_ms":guest.lifetime_ms()},
        "call":{"provider_profile":relative(&root,&fixture.join("provider.json")),
            "fixture_port":port,"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2048,
                "output_tokens":2048,"wall_clock_seconds":10,"request_bytes":131072,"response_bytes":131072}},
        "certificate":relative(&root,&fixture.join("attempts/worker/certificate.pem")),
    });
    let path = fixture.join("positive-worker.json");
    private_file(&path, &value);
    relative(&root, &path)
}

async fn subsequent_work(node: &Node, original: &str) -> String {
    record_work(
        node,
        original,
        "cmd_task_cli_after_success",
        "2",
        "This separate task must refuse after the first actual charge",
    )
    .await
    .0
}

pub(super) async fn record_work(
    node: &Node,
    original: &str,
    command: &str,
    cursor: &str,
    objective: &str,
) -> (String, reasonbraid_core::WorkItem) {
    let now = UtcTimestamp::now();
    let mut payload: Value = serde_json::from_str(original).unwrap();
    payload["objective"] = json!(objective);
    payload["reservation"]["reservation_id"] = json!(format!("res_{}", uuid::Uuid::now_v7()));
    payload["reservation"]["issued_at"] = json!(now.to_rfc3339());
    payload["reservation"]["expires_at"] =
        json!(now.checked_add_millis(600_000).unwrap().to_rfc3339());
    let decision = now.to_rfc3339();
    let work = serde_json::from_value(payload.clone()).unwrap();
    node.journal()
        .record_command(
            &CommandInput {
                command_id: command,
                tenant_id: TENANT,
                thread_id: "thr_00000000-0000-7000-8000-000000000000",
                payload: &payload,
                authz_ref: Some("authz_00000000-0000-7000-8000-000000000001"),
                policy_digest: Some("digest-a"),
                decided_at: Some(&decision),
                revocation_epoch: Some(7),
                server_cursor: cursor,
            },
            now,
        )
        .await
        .unwrap();
    let operation = node
        .journal()
        .ensure_operation(command, now)
        .await
        .unwrap()
        .operation_id;
    (operation, work)
}

#[tokio::test]
#[ignore = "actual rb-node CLI original task/VM/source/TLS/terminal/delivery then real local refusal; qualified task artifacts required"]
async fn task_cli_original_goal_is_durable_before_subsequent_local_refusal() {
    let stub = StubControlPlane::start_for_cli(
        std::collections::BTreeMap::from([(TENANT.into(), 7)]),
        task_cli::identity(),
    )
    .await;
    let (fixture, node, _local, operation, work, raw) = task_binding::seeded_with_spec(
        &stub,
        "task-cli-original-goal",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original CLI task Ω\n$(literal input only)".into(),
        },
    )
    .await;
    let subsequent = subsequent_work(&node, &raw).await;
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
    let config = configuration(
        &fixture,
        native_config(&fixture, listener.local_addr().unwrap().port(), 18000),
        u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
    );
    // The first full-parent hold fits exactly. Once that task actually settles
    // a known nonzero charge, the second original parent no longer fits.
    let output = task_cli::run_configured_cli(
        &fixture,
        &node,
        &stub,
        parent(),
        &config,
        Duration::from_secs(40),
        "cli.log",
    )
    .await;
    let finished = tls.finish();
    // CLI/native/SDK/source/VM and fixture joins precede all success assertions.
    assert!(output.contains("headroom"), "{output}");
    assert!(!output.contains("completion unverified"), "{output}");
    let requests: Vec<_> = std::fs::read_dir(fixture.join("attempts"))
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("call-"))
        .collect();
    assert_eq!(requests.len(), 1);
    let request = std::fs::read(requests[0].path().join("request.json")).unwrap();
    let expected = GuestTaskRun::from_work(
        &work,
        UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
    )
    .unwrap();
    assert!(expected.matches_source_request(&request));
    assert!(outer::host_goal(
        &finished["state"],
        &format!("{:x}", Sha256::digest(&request))
    ));
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "completed");
    assert!(node
        .journal()
        .attempts_for_operation(&subsequent)
        .await
        .unwrap()
        .is_empty());
    let events = stub.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].operation_id, operation);
    assert_eq!(events[0].channel_version, HOST_TERMINAL_REPORT_VERSION);
    assert_eq!(
        events[0].payload["content"],
        "reasonbraid synthetic startup response"
    );
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let scopes: Vec<(String, String)> =
        sqlx::query_as("SELECT scope_id,attempt_id FROM host_budget_scopes")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(scopes.len(), 1);
    assert_eq!(scopes[0].1, attempts[0].attempt_id);
    let receipt = node
        .journal()
        .host_turn_finalization(&scopes[0].0)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(receipt.attempt_id(), attempts[0].attempt_id);
    assert_eq!(receipt.measured().calls, Some(1));
    assert_eq!(receipt.event().event_id, events[0].event_id);
    assert_eq!(receipt.event().payload, events[0].payload);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let saved:String=sqlx::query_scalar("SELECT c.payload FROM commands c JOIN operations o ON o.command_id=c.command_id WHERE o.operation_id=?")
        .bind(&operation).fetch_one(&pool).await.unwrap();
    assert_eq!(saved, raw);
    pool.close().await;
    drop(listener);
}

#[tokio::test]
#[ignore = "actual two original CLI tasks and distinct bounded synthetic answers, original joins/terminal delivery; qualified task image required"]
async fn task_cli_two_original_tasks_have_distinct_correlated_answers() {
    let stub = StubControlPlane::start_for_cli(
        std::collections::BTreeMap::from([(TENANT.into(), 7)]),
        task_cli::identity(),
    )
    .await;
    let (fixture, node, _local, first, first_work, raw) = task_binding::seeded_with_spec(
        &stub,
        "task-cli-two-answers",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "First distinct original task Ω".into(),
        },
    )
    .await;
    let (second, second_work) = record_work(
        &node,
        &raw,
        "cmd_task_cli_second_goal",
        "2",
        "Second distinct original task 雪; literal $(not a selector)",
    )
    .await;
    let (third, _) = record_work(
        &node,
        &raw,
        "cmd_task_cli_third_refusal",
        "3",
        "Third original parent must locally refuse after two actual charges",
    )
    .await;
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
    let mut tls =
        host_complete::TlsFixture::start(&relative(&root, fixture.path()), "distinct-task-answers");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = configuration(
        &fixture,
        native_config(&fixture, listener.local_addr().unwrap().port(), 18000),
        u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
    );
    let ceiling = BudgetDimensions {
        calls: Some(4),
        input_tokens: Some(20000),
        output_tokens: Some(20000),
        wall_clock_seconds: Some(300),
    };
    // Two independently bounded25s turns plus original cleanup, without
    // weakening either task's own budget or deadline.
    let output = task_cli::run_configured_cli(
        &fixture,
        &node,
        &stub,
        ceiling,
        &config,
        Duration::from_secs(70),
        "cli.log",
    )
    .await;
    let finished = tls.finish();
    // Every actual CLI/SDK/source/VM/TLS join is consumed before correlation.
    assert!(output.contains("headroom"), "{output}");
    assert!(!output.contains("completion unverified"), "{output}");
    let state = &finished["state"];
    assert_eq!(state["threads_consumed"], true);
    assert_eq!(state["handler_errors"], 0);
    assert_eq!(state["responses_written"], 2);
    assert_eq!(state["task_answers_refused"], 0);
    let wire = state["requests"].as_array().unwrap();
    assert_eq!(wire.len(), 2);
    let sources: Vec<_> = std::fs::read_dir(fixture.join("attempts"))
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("call-"))
        .map(|entry| std::fs::read(entry.path().join("request.json")).unwrap())
        .collect();
    assert_eq!(sources.len(), 2);
    assert_ne!(sources[0], sources[1]);
    let events = stub.events();
    assert_eq!(events.len(), 2);
    assert_ne!(events[0].event_id, events[1].event_id);
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    for (index, (operation, work, answer)) in [
        (&first, &first_work, "reasonbraid alpha task response"),
        (&second, &second_work, "reasonbraid beta task response"),
    ]
    .into_iter()
    .enumerate()
    {
        let task = GuestTaskRun::from_work(
            work,
            UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
        )
        .unwrap();
        let matched: Vec<_> = sources
            .iter()
            .filter(|body| task.matches_source_request(body))
            .collect();
        assert_eq!(matched.len(), 1);
        let digest = format!("{:x}", Sha256::digest(matched[0]));
        let observed: Vec<_> = wire
            .iter()
            .filter(|request| request["body_sha256"] == digest)
            .collect();
        assert_eq!(observed.len(), 1);
        let request = observed[0];
        assert_eq!(request["method"], "POST");
        assert_eq!(request["tls"], "TLSv1.3");
        assert_eq!(request["credential_in_body"], false);
        assert_eq!(request["task_answer_index"], index);
        for key in [
            "path_matches",
            "host_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(request[key], true, "{key}");
        }
        let delivered: Vec<_> = events
            .iter()
            .filter(|event| &event.operation_id == operation)
            .collect();
        assert_eq!(delivered.len(), 1);
        assert_eq!(delivered[0].channel_version, HOST_TERMINAL_REPORT_VERSION);
        assert_eq!(delivered[0].payload["content"], answer);
        let attempts = node
            .journal()
            .attempts_for_operation(operation)
            .await
            .unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].status, "completed");
        let scope: String =
            sqlx::query_scalar("SELECT scope_id FROM host_budget_scopes WHERE attempt_id=?")
                .bind(&attempts[0].attempt_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let receipt = node
            .journal()
            .host_turn_finalization(&scope)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(receipt.measured().calls, Some(1));
        assert_eq!(receipt.event().event_id, delivered[0].event_id);
        assert_eq!(receipt.event().payload, delivered[0].payload);
    }
    assert!(node
        .journal()
        .attempts_for_operation(&third)
        .await
        .unwrap()
        .is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let scopes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_budget_scopes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(scopes, 2);
    assert_ne!(events[0].payload["content"], events[1].payload["content"]);
    pool.close().await;
    drop(listener);
}
