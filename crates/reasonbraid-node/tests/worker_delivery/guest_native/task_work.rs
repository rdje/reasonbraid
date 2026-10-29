//! Original owning flow begins before SQL admission, fixed synthetic task only.
use super::*;
use reasonbraid_node::{
    GuestTaskRun, GuestTaskWorkCustody, GuestTaskWorkExecution, GuestTaskWorkPhase,
    GuestTaskWorkerConfig,
};
use sha2::{Digest, Sha256};

fn parent() -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(6144),
        output_tokens: Some(6144),
        wall_clock_seconds: Some(60),
    }
}
fn limits() -> HostBudgetLimits {
    HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(2),
            input_tokens: Some(4096),
            output_tokens: Some(4096),
            wall_clock_seconds: Some(30),
        },
        262144,
        262144,
    )
    .unwrap()
}
fn config(fixture: &Fixture, guest: HostGuestConfig, port: u16) -> GuestTaskWorkerConfig {
    let root = reasonbraid_core::repository_root().unwrap();
    GuestTaskWorkerConfig::parse(&serde_json::to_vec(&json!({
        "version":1,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,"output_tokens":4096,"wall_clock_seconds":30,"request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":guest.runtime_profile(),"artifacts":guest.artifacts(),"host_control_port":guest.host_control_port(),"lifetime_ms":guest.lifetime_ms()},
        "call":{"provider_profile":relative(&root,&fixture.join("provider.json")),"fixture_port":port,"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,"request_bytes":131072,"response_bytes":131072}},
        "certificate":relative(&root,&fixture.join("attempts/worker/certificate.pem")),
    })).unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "actual fixed task owner from original Node admission through SDK/native joins and host terminal; qualified task artifacts required"]
async fn bound_native_task_work_owns_original_admission_execution_and_host_finish() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, operation, work, _) = task_binding::seeded_with_spec(
        &stub,
        "task-work-positive",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original owning work Ω\n$(literal)".into(),
        },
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
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let config = config(
        &fixture,
        native_config(&fixture, listener.local_addr().unwrap().port(), 18000),
        u16::try_from(ready["port"].as_u64().unwrap()).unwrap(),
    );
    let run = GuestTaskRun::from_work(&work, Utc::now() + chrono::Duration::seconds(25)).unwrap();
    let execution =
        GuestTaskWorkExecution::spawn(node.clone(), &operation, run.clone(), config, local.clone())
            .unwrap();
    let control = execution.control().unwrap();
    assert_eq!(control.phase(), GuestTaskWorkPhase::Queued);
    control.start().unwrap();
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    let finished = tls.finish();
    // All original owning/SDK/source/guest/VM/TLS joins precede assertions.
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(result.operation_id(), operation);
    assert_eq!(result.run(), &run);
    assert!(result.errors().is_empty(), "{result:?}");
    let (custody, errors) = result.into_parts();
    assert!(errors.is_empty());
    let GuestTaskWorkCustody::Finished(mut finisher) = custody else {
        panic!("actual original settled finisher required: {custody:?}")
    };
    let receipt = finisher.receipt().unwrap().clone();
    assert!(finisher.locally_settled());
    let requests: Vec<_> = std::fs::read_dir(fixture.join("attempts"))
        .unwrap()
        .map(Result::unwrap)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("call-"))
        .collect();
    assert_eq!(requests.len(), 1);
    let request = std::fs::read(requests[0].path().join("request.json")).unwrap();
    assert!(run.matches_source_request(&request));
    let digest = format!("{:x}", Sha256::digest(&request));
    assert!(outer::host_goal(&finished["state"], &digest));
    assert_eq!(
        receipt.event().payload["content"],
        "reasonbraid synthetic startup response"
    );
    assert_eq!(receipt.measured().calls, Some(1));
    assert_eq!(local.consumed().await, receipt.charge());
    let replay = finisher.finish().await.unwrap();
    assert_eq!(replay.event().event_id, receipt.event().event_id);
    assert_eq!(local.consumed().await, receipt.charge());
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].attempt_id, receipt.attempt_id());
    assert_eq!(attempts[0].status, "completed");
    node.deliver_journaled_event(
        &operation,
        &receipt.event().event_id,
        &receipt.event().payload,
    )
    .await
    .unwrap();
    assert_eq!(stub.events().len(), 1);
    assert_eq!(stub.events()[0].channel_version, 8);
    assert_eq!(stub.events()[0].payload, receipt.event().payload);
    drop(listener);
}

#[tokio::test]
#[ignore = "actual fixed owning thread and original SQLite admission wait on supported Darwin arm64; no VM/provider starts"]
async fn bound_native_task_work_stop_during_admission_retains_original_prepared_root() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, operation, work, _) = task_binding::seeded_with_spec(
        &stub,
        "task-work-sql-stop",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original blocked preparation".into(),
        },
    )
    .await;
    let config = config(
        &fixture,
        HostGuestConfig::new(
            "target/unopened-task/runtime.json",
            "target/unopened-task/artifacts",
            4312,
            18000,
        )
        .unwrap(),
        4313,
    );
    let run = GuestTaskRun::from_work(&work, Utc::now() + chrono::Duration::seconds(25)).unwrap();
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let execution =
        GuestTaskWorkExecution::spawn(node.clone(), &operation, run.clone(), config, local.clone())
            .unwrap();
    let control = execution.control().unwrap();
    control.start().unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while control.phase() != GuestTaskWorkPhase::Preparing {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!execution.body_finished());
    // Admission owns the journal's sole connection while BEGIN is blocked.
    // Observe through the fixture pool without delaying writer rollback.
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE operation_id=?")
        .bind(&operation)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    control.request_stop();
    writer.rollback().await.unwrap();
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(result.run(), &run);
    assert!(result.errors().is_empty(), "{result:?}");
    let GuestTaskWorkCustody::Prepared(prepared) = result.custody() else {
        panic!("actual stopped admission owner retained: {result:?}")
    };
    assert_eq!(prepared.scope().binding["operation_id"], operation);
    assert_eq!(prepared.scope().deadline, run.deadline());
    assert_eq!(local.consumed().await, parent());
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "prepared");
    assert!(node
        .journal()
        .attempt_history(&attempts[0].attempt_id)
        .await
        .unwrap()
        .is_empty());
    let holds: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_call_holds")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(holds, 0);
    assert!(!fixture.join("runtime-attempts").exists());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    pool.close().await;
}
