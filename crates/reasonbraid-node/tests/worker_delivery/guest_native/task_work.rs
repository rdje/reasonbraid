//! Original owning flow begins before SQL admission, fixed synthetic task only.
use super::*;
use reasonbraid_node::{
    GuestTaskFinishError, GuestTaskRun, GuestTaskWorkControl, GuestTaskWorkCustody,
    GuestTaskWorkError, GuestTaskWorkExecution, GuestTaskWorkPhase, GuestTaskWorkerConfig,
};
use sha2::{Digest, Sha256};

pub(super) fn parent() -> BudgetDimensions {
    BudgetDimensions {
        calls: Some(3),
        input_tokens: Some(6144),
        output_tokens: Some(6144),
        wall_clock_seconds: Some(60),
    }
}
pub(super) fn limits() -> HostBudgetLimits {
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
pub(super) fn config(
    fixture: &Fixture,
    guest: HostGuestConfig,
    port: u16,
) -> GuestTaskWorkerConfig {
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
    let run = GuestTaskRun::from_work(
        &work,
        UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
    )
    .unwrap();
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
    // Host terminal reports keep their original v8 writer context even
    // when the current signed channel supports v9.
    assert_eq!(stub.events()[0].channel_version, 8);
    let saved = node
        .journal()
        .outgoing_event(&receipt.event().event_id)
        .await
        .unwrap();
    assert_eq!(saved.operation_id, operation);
    assert_eq!(
        saved.channel_version,
        Some(stub.events()[0].channel_version)
    );
    assert_eq!(
        serde_json::from_str::<Value>(&saved.payload).unwrap(),
        stub.events()[0].payload
    );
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
    let run = GuestTaskRun::from_work(
        &work,
        UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
    )
    .unwrap();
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

async fn await_recovery(control: &GuestTaskWorkControl) {
    tokio::time::timeout(Duration::from_secs(25), async {
        while !control.recovery_pending() {
            assert_ne!(
                control.phase(),
                GuestTaskWorkPhase::Returned,
                "original recovery owner returned early"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
#[ignore = "actual original owning task/source metadata fault and same-owner recovery; qualified task artifacts required"]
async fn work_owner_source_metadata_recovery_preserves_first_errors() {
    recovery_case(false).await;
}

#[tokio::test]
#[ignore = "actual original owning task frozen terminal retry after source joins; qualified task artifacts required"]
async fn work_owner_terminal_retry_keeps_original_frozen_finisher() {
    recovery_case(true).await;
}

async fn recovery_case(terminal: bool) {
    let stub = StubControlPlane::start().await;
    let tag = if terminal {
        "owner-terminal-recovery"
    } else {
        "owner-source-recovery"
    };
    let (fixture, node, local, operation, work, _) = task_binding::seeded_with_spec(
        &stub,
        tag,
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original recoverable task Ω".into(),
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
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let trigger = if terminal {
        "CREATE TRIGGER refuse_owner_recovery BEFORE INSERT ON host_turn_finalizations BEGIN SELECT RAISE(FAIL,'original owner terminal storage failure'); END"
    } else {
        "CREATE TRIGGER refuse_owner_recovery BEFORE INSERT ON host_call_facts WHEN NEW.kind='completed' BEGIN SELECT RAISE(FAIL,'original owner source storage failure'); END"
    };
    sqlx::query(trigger).execute(&pool).await.unwrap();
    let run = GuestTaskRun::from_work(
        &work,
        UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
    )
    .unwrap();
    let execution =
        GuestTaskWorkExecution::spawn(node.clone(), &operation, run.clone(), config, local.clone())
            .unwrap();
    let control = execution.control().unwrap();
    control.start().unwrap();
    await_recovery(&control).await;
    assert_eq!(local.consumed().await, parent());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    let frozen: Option<(String, String)> = if terminal {
        Some(
            sqlx::query_as("SELECT scope_id,closed_at FROM host_budget_closures")
                .fetch_one(&pool)
                .await
                .unwrap(),
        )
    } else {
        None
    };
    sqlx::query("DROP TRIGGER refuse_owner_recovery")
        .execute(&pool)
        .await
        .unwrap();
    if terminal {
        node.journal()
            .set_revocation_epoch_for(TENANT, 8)
            .await
            .unwrap();
    }
    control.retry_recovery().unwrap();
    let result = tokio::task::spawn_blocking(move || execution.into_result())
        .await
        .unwrap()
        .unwrap();
    let finished = tls.finish();
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["requests"].as_array().unwrap().len(), 1);
    assert_eq!(result.operation_id(), operation);
    assert_eq!(result.run(), &run);
    assert!(!control.recovery_pending());
    let (custody, errors) = result.into_parts();
    if terminal {
        assert_eq!(errors.len(), 1);
        let GuestTaskWorkError::Terminal(first) = &errors[0] else {
            panic!("first original terminal cause retained: {errors:?}")
        };
        assert!(first
            .to_string()
            .contains("original owner terminal storage failure"));
        let GuestTaskWorkCustody::Finished(mut finisher) = custody else {
            panic!("same original frozen finisher completed: {custody:?}")
        };
        let receipt = finisher.receipt().unwrap().clone();
        let (scope, at) = frozen.unwrap();
        assert_eq!(receipt.scope_id(), scope);
        assert_eq!(receipt.recorded_at().to_rfc3339(), at);
        assert_eq!(
            receipt.event().payload["content"],
            "reasonbraid synthetic startup response"
        );
        assert_eq!(receipt.measured().calls, Some(1));
        assert_eq!(local.consumed().await, receipt.charge());
        assert_eq!(
            finisher.finish().await.unwrap().event().event_id,
            receipt.event().event_id
        );
        assert_eq!(node.journal().pending_events().await.unwrap().len(), 1);
    } else {
        assert!(errors.is_empty());
        let GuestTaskWorkCustody::Completion(error) = custody else {
            panic!("original driver errors refuse host proof: {custody:?}")
        };
        let GuestTaskFinishError::Unverified(retained) = *error else {
            panic!("actual original unverified result required")
        };
        assert_eq!(retained.run(), &run);
        assert_eq!(retained.errors().len(), 2);
        assert!(
            format!("{:?}", retained.errors()).contains("original owner source storage failure")
        );
        assert_eq!(local.consumed().await, parent());
        let terminals: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_turn_finalizations")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(terminals, 0);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
    }
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(stub.events().is_empty());
    pool.close().await;
    drop(listener);
}

#[tokio::test]
#[ignore = "actual queued original scope and fixed pre-ack preparation refusal on supported Darwin arm64; no VM/provider"]
async fn work_owner_queued_stop_and_preack_unknown_retain_custody() {
    for queued in [true, false] {
        let stub = StubControlPlane::start().await;
        let tag = if queued {
            "owner-queued-stop"
        } else {
            "owner-preack-unknown"
        };
        let (fixture, node, local, operation, work, _) = task_binding::seeded_with_spec(
            &stub,
            tag,
            None,
            task_binding::TaskSpec {
                parent: parent(),
                limits: limits(),
                objective: "Original refused preparation".into(),
            },
        )
        .await;
        let config = config(
            &fixture,
            HostGuestConfig::new(
                &relative(
                    &reasonbraid_core::repository_root().unwrap(),
                    &fixture.join("missing-runtime.json"),
                ),
                &relative(
                    &reasonbraid_core::repository_root().unwrap(),
                    &fixture.join("missing-artifacts"),
                ),
                4312,
                18000,
            )
            .unwrap(),
            4313,
        );
        let run = GuestTaskRun::from_work(
            &work,
            UtcTimestamp::now().checked_add_millis(25_000).unwrap(),
        )
        .unwrap();
        let execution = GuestTaskWorkExecution::spawn(
            node.clone(),
            &operation,
            run.clone(),
            config,
            local.clone(),
        )
        .unwrap();
        let control = execution.control().unwrap();
        if queued {
            control.request_stop();
            assert_eq!(
                control.start().unwrap_err().kind(),
                std::io::ErrorKind::Interrupted
            );
        } else {
            control.start().unwrap();
        }
        let result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(result.run(), &run);
        assert!(result.errors().is_empty(), "{result:?}");
        let (custody, _) = result.into_parts();
        if queued {
            assert!(matches!(custody, GuestTaskWorkCustody::Unprepared));
            assert_eq!(local.consumed().await, BudgetDimensions::default());
        } else {
            let GuestTaskWorkCustody::Completion(error) = custody else {
                panic!("pre-ack unknown retains actual original result: {custody:?}")
            };
            let GuestTaskFinishError::Unverified(retained) = *error else {
                panic!("original unverified task required")
            };
            assert_eq!(retained.run(), &run);
            assert!(!retained.errors().is_empty());
            assert_eq!(retained.known_sources(), 0);
            assert!(retained.answer().is_none());
            assert_eq!(local.consumed().await, parent());
        }
        assert_eq!(
            node.journal()
                .attempts_for_operation(&operation)
                .await
                .unwrap()
                .len(),
            usize::from(!queued)
        );
        assert!(!fixture.join("runtime-attempts").exists());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
    }
}

#[tokio::test]
#[ignore = "actual explicit Worker task mode with retained original task/SDK/VM/source joins and terminal delivery; qualified task image required"]
async fn task_worker_original_goal_has_one_attempt_terminal_and_delivery() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, operation, work, _) = task_binding::seeded_with_spec(
        &stub,
        "explicit-task-worker",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original explicit Worker task Ω".into(),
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
    let worker = Worker::<reasonbraid_node::GuestTaskAdapter>::new_guest_task(
        node.clone(),
        config,
        local.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let item = node.journal().work_items().await.unwrap().remove(0);
    worker.process(&item).await.unwrap();
    tokio::time::timeout(Duration::from_secs(25), async {
        loop {
            worker.process(&item).await.unwrap();
            if !stub.events().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    // Even this original stale item cannot repeat the host-owned operation.
    worker.process(&item).await.unwrap();
    drop(worker);
    let finished = tls.finish();
    assert_eq!(finished["state"]["threads_consumed"], true);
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
    assert_eq!(stub.events().len(), 1);
    // Host terminal reports keep their original v8 writer context even
    // when the current signed channel supports v9.
    assert_eq!(stub.events()[0].channel_version, 8);
    assert_eq!(
        stub.events()[0].payload["content"],
        "reasonbraid synthetic startup response"
    );
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let scope: String = sqlx::query_scalar("SELECT scope_id FROM host_budget_scopes")
        .fetch_one(&pool)
        .await
        .unwrap();
    let receipt = node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(receipt.attempt_id(), attempts[0].attempt_id);
    let saved = node
        .journal()
        .outgoing_event(&receipt.event().event_id)
        .await
        .unwrap();
    assert_eq!(saved.operation_id, operation);
    assert_eq!(
        saved.channel_version,
        Some(stub.events()[0].channel_version)
    );
    assert_eq!(
        serde_json::from_str::<Value>(&saved.payload).unwrap(),
        stub.events()[0].payload
    );
    assert_eq!(receipt.measured().calls, Some(1));
    assert_eq!(local.consumed().await, receipt.charge());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    pool.close().await;
    drop(listener);
}

#[tokio::test]
#[ignore = "actual Worker Drop on current-thread runtime consumes original admission/owning join; no task VM/provider starts"]
async fn task_worker_drop_consumes_original_join_on_current_thread_runtime() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, local, operation, _, _) = task_binding::seeded_with_spec(
        &stub,
        "task-worker-drop",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original Worker teardown".into(),
        },
    )
    .await;
    let root = reasonbraid_core::repository_root().unwrap();
    let config = config(
        &fixture,
        HostGuestConfig::new(
            &relative(&root, &fixture.join("missing-runtime.json")),
            &relative(&root, &fixture.join("missing-artifacts")),
            4312,
            18000,
        )
        .unwrap(),
        4313,
    );
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let worker = Worker::<reasonbraid_node::GuestTaskAdapter>::new_guest_task(
        node.clone(),
        config,
        local.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let item = node.journal().work_items().await.unwrap().remove(0);
    worker.process(&item).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while worker.guest_task_phase(&operation) != Some(GuestTaskWorkPhase::Preparing) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempts")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(before, 0);
    let released = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let signal = released.clone();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(writer.rollback())
            .unwrap();
        signal.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    drop(worker);
    let release_seen = released.load(std::sync::atomic::Ordering::SeqCst);
    release.join().unwrap();
    // The release thread and actual original owning join are consumed before
    // assertions. Merely dropping/detaching the blocking job would return early.
    assert!(release_seen);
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
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(!fixture.join("runtime-attempts").exists());
    pool.close().await;
}

#[tokio::test]
#[ignore = "actual Worker local admission refusal and retained original diagnostic on supported Darwin arm64; no VM/provider"]
async fn task_worker_local_denial_surfaces_original_cause_without_report() {
    let stub = StubControlPlane::start().await;
    let (fixture, node, _, operation, _, _) = task_binding::seeded_with_spec(
        &stub,
        "task-worker-local-denial",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original denied task".into(),
        },
    )
    .await;
    let root = reasonbraid_core::repository_root().unwrap();
    let config = config(
        &fixture,
        HostGuestConfig::new(
            &relative(&root, &fixture.join("missing-runtime.json")),
            &relative(&root, &fixture.join("missing-artifacts")),
            4312,
            18000,
        )
        .unwrap(),
        4313,
    );
    let local = std::sync::Arc::new(LocalBudget::new(BudgetDimensions {
        calls: Some(0),
        ..parent()
    }));
    let worker = Worker::<reasonbraid_node::GuestTaskAdapter>::new_guest_task(
        node.clone(),
        config,
        local.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let item = node.journal().work_items().await.unwrap().remove(0);
    let error = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match worker.process(&item).await {
                Err(error) => break error,
                Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    })
    .await
    .unwrap();
    assert!(matches!(error, WorkerError::GuestTask(_)));
    assert!(error
        .to_string()
        .contains("local headroom does not cover original host parent"));
    drop(worker);
    assert_eq!(local.consumed().await, BudgetDimensions::default());
    assert!(node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap()
        .is_empty());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(!fixture.join("runtime-attempts").exists());
}

#[tokio::test]
#[ignore = "actual canceled Worker tick retains original pending SQL admission and owning joins; no VM/provider"]
async fn task_worker_canceled_tick_keeps_original_admission_and_unknown_custody() {
    use std::future::{poll_fn, Future};
    use std::task::Poll;

    let stub =
        StubControlPlane::start_with_epochs(std::collections::BTreeMap::from([(TENANT.into(), 7)]))
            .await;
    let (fixture, node, local, operation, _, _) = task_binding::seeded_with_spec(
        &stub,
        "task-canceled-tick",
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: "Original canceled tick Ω".into(),
        },
    )
    .await;
    let root = reasonbraid_core::repository_root().unwrap();
    let config = config(
        &fixture,
        HostGuestConfig::new(
            &relative(&root, &fixture.join("missing-runtime.json")),
            &relative(&root, &fixture.join("missing-artifacts")),
            4312,
            18000,
        )
        .unwrap(),
        4313,
    );
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let writer = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let worker = Worker::<reasonbraid_node::GuestTaskAdapter>::new_guest_task(
        node.clone(),
        config,
        local.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    let item = node.journal().work_items().await.unwrap().remove(0);
    worker.process(&item).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while worker.guest_task_phase(&operation) != Some(GuestTaskWorkPhase::Preparing) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM attempts")
        .fetch_one(&pool)
        .await
        .unwrap();
    let pending = {
        let tick = worker.tick();
        tokio::pin!(tick);
        // Poll the real future, then drop it lexically while admission cannot
        // commit. The journal has one connection; tick reads before channel I/O.
        poll_fn(|cx| Poll::Ready(tick.as_mut().poll(cx).is_pending())).await
    };
    let retained_phase = worker.guest_task_phase(&operation);
    writer.rollback().await.unwrap();
    let error = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match worker.tick().await {
                Err(error) => break error,
                Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    })
    .await
    .unwrap();
    let repeated = worker.tick().await.unwrap_err();
    let charge = local.consumed().await;
    drop(worker);
    // All original owning/SDK/source joins precede the observations below.
    assert!(pending, "an actual pending tick was canceled");
    assert_eq!(before, 0);
    assert_eq!(retained_phase, Some(GuestTaskWorkPhase::Preparing));
    assert!(matches!(error, WorkerError::GuestTask(_)), "{error}");
    assert!(
        error
            .to_string()
            .contains("original task completion unverified"),
        "{error}"
    );
    assert_eq!(repeated.to_string(), error.to_string());
    assert_eq!(charge, parent());
    assert_eq!(local.consumed().await, parent());
    let attempts = node
        .journal()
        .attempts_for_operation(&operation)
        .await
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].status, "outcome_unknown");
    let scopes: Vec<(String, String)> =
        sqlx::query_as("SELECT scope_id,attempt_id FROM host_budget_scopes")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(scopes.len(), 1);
    assert_eq!(scopes[0].1, attempts[0].attempt_id);
    assert!(node
        .journal()
        .host_turn_finalization(&scopes[0].0)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(!fixture.join("runtime-attempts").exists());
    pool.close().await;
}
