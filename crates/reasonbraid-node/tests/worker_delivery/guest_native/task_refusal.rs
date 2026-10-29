//! Original task refusal/canceled dispatch with actual pending VM/source work.
use super::*;
use reasonbraid_node::GuestSerialEvent;

#[derive(Clone, Copy, Debug)]
enum RefusalCase {
    BeforeReserve,
    BeforeDispatch,
    CanceledDispatch,
}

#[tokio::test]
#[ignore = "actual original task VM/Call/source refusal and canceled Dispatch; qualified task artifacts/native runtime required"]
async fn bound_native_task_refusal_and_canceled_dispatch_keep_original_custody() {
    for case in [
        RefusalCase::BeforeReserve,
        RefusalCase::BeforeDispatch,
        RefusalCase::CanceledDispatch,
    ] {
        native_refusal(case).await;
    }
}

async fn edit_task(node: &Node, scope: &reasonbraid_node::HostBudgetScope, raw: &str) {
    let db = database(node).await;
    let mut changed: Value = serde_json::from_str(raw).unwrap();
    changed["objective"] = json!("changed at original task producer boundary");
    sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
        .bind(changed.to_string())
        .bind(scope.binding["command_id"].as_str().unwrap())
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
}

async fn database(node: &Node) -> sqlx::SqlitePool {
    sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap()
}

async fn native_refusal(case: RefusalCase) {
    let stub = StubControlPlane::start().await;
    let task_input::TaskFixture {
        fixture,
        node,
        local,
        task,
        parent,
        maximum,
        raw,
    } = task_input::original_task(
        &stub,
        "task-refusal-cancel",
        "Original task pending source input Ω\n$(literal)".into(),
    )
    .await;
    let scope = task.scope().clone();
    let expected = task.run().encoded_payload().to_vec();
    let root = reasonbraid_core::repository_root().unwrap();
    host_process::native_inputs(&fixture, None);
    for path in [
        fixture.join("provider.json"),
        fixture.join("attempts/worker/request.json"),
    ] {
        let mut data: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        data["model"] = json!("reasonbraid-probe-model");
        std::fs::write(path, serde_json::to_vec(&data).unwrap()).unwrap();
    }
    let mut tls = host_complete::TlsFixture::start(&relative(&root, fixture.path()), "positive");
    let ready = tls.read();
    assert_eq!(ready["phase"], "ready");
    let port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let prepared = task
        .prepare_guest_control()
        .unwrap()
        .prepare_guest_worker(
            native_config(&fixture, listener.local_addr().unwrap().port(), 18000)
                .prepare_task_broker_sources()
                .unwrap(),
        )
        .unwrap();
    let policy = HostGuestCallPolicy::new(
        &relative(&root, &fixture.join("provider.json")),
        port,
        maximum,
        5000,
    )
    .unwrap();
    let worker = prepared
        .launch_serial_broker(
            policy,
            relative(&root, &fixture.join("attempts/worker/certificate.pem")),
            Instant::now() + Duration::from_secs(5),
        )
        .await
        .unwrap();
    worker.receive_ready().unwrap();
    worker.grant_execution().await.unwrap();
    assert!(matches!(
        worker.receive_serial_event().unwrap(),
        GuestSerialEvent::Call(_)
    ));
    let mut source = worker.prepare_source_call();
    let (call_id, before_finish, first_cause) = if matches!(case, RefusalCase::BeforeReserve) {
        edit_task(&node, &scope, &raw).await;
        let phase = source.reserve().await;
        assert_eq!(phase, GuestSourceCallPhase::ReservationFailed);
        let error = source.reservation_error().unwrap();
        assert!(std::ptr::eq(error.worker(), &worker));
        let first = error as *const _;
        let cause = error.to_string();
        assert_eq!(source.reserve().await, phase);
        assert_eq!(source.reservation_error().unwrap() as *const _, first);
        (None, phase, Some(cause))
    } else {
        assert_eq!(source.reserve().await, GuestSourceCallPhase::InputReady);
        let id = match source.custody() {
            GuestSourceCallCustody::Input(owner) => owner.hold().call_id.clone(),
            _ => unreachable!("actual original pending required"),
        };
        assert_eq!(source.prepare(), GuestSourceCallPhase::Prepared);
        assert_eq!(source.launch_checked().await, GuestSourceCallPhase::Running);
        assert_eq!(source.receive_ready(), GuestSourceCallPhase::Ready);
        if matches!(case, RefusalCase::BeforeDispatch) {
            edit_task(&node, &scope, &raw).await;
            let phase = source.grant().await;
            assert_eq!(phase, GuestSourceCallPhase::GrantFailed);
            let cause = match source.custody() {
                GuestSourceCallCustody::GrantFailed { error, owner } => {
                    assert_eq!(owner.hold().call_id, id);
                    assert!(owner.grant_attempted());
                    error.to_string()
                }
                _ => unreachable!("actual source and first cause retained"),
            };
            assert_eq!(source.grant().await, phase);
            (Some(id), phase, Some(cause))
        } else {
            let original_pointer = match source.custody() {
                GuestSourceCallCustody::Ready(owner) => &**owner as *const _,
                _ => unreachable!("actual original source required"),
            };
            let db = database(&node).await;
            let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
            let mut granting = Box::pin(source.grant());
            assert!(
                tokio::time::timeout(Duration::from_millis(30), &mut granting)
                    .await
                    .is_err()
            );
            drop(granting);
            let GuestSourceCallCustody::Dispatching(owner) = source.custody() else {
                panic!("original source must stay outside canceled grant future")
            };
            assert_eq!(&**owner as *const _, original_pointer);
            assert_eq!(owner.hold().call_id, id);
            assert!(owner.grant_attempted());
            writer.rollback().await.unwrap();
            db.close().await;
            assert_eq!(source.grant().await, GuestSourceCallPhase::Dispatching);
            (Some(id), source.phase(), None)
        }
    };
    worker.cancel_guest();
    let source_finished = source.finish();
    let source_exit = match source.custody() {
        GuestSourceCallCustody::Stopped { owner, prior } => {
            assert!(owner.was_started());
            assert!(owner.grant_attempted());
            assert_eq!(prior.as_ref().map(ToString::to_string), first_cause);
            owner.exit_status().and_then(|status| status.code())
        }
        GuestSourceCallCustody::ReservationFailed(error) => {
            assert_eq!(Some(error.to_string()), first_cause);
            None
        }
        custody => panic!("actual consumed source/error custody required: {custody:?}"),
    };
    drop(source);
    let stopped = worker.finish();
    let finished_tls = tls.finish();

    // Consume source, VM, direct child and TLS scopes before qualification.
    let stopped = stopped.unwrap();
    assert!(stopped.exit_status().is_some());
    assert_eq!(stopped.into_turn().scope().scope_id, scope.scope_id);
    if let Some(cause) = &first_cause {
        assert!(cause.contains("original task command payload changed"));
    }
    if let Some(id) = &call_id {
        assert!(node.journal().host_call_facts(id).await.unwrap().is_empty());
        assert_eq!(source_finished, GuestSourceCallPhase::Stopped);
        assert_eq!(source_exit, Some(0));
    }
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(u64::from(call_id.is_some()))
    );
    assert_eq!(
        node.journal()
            .attempt_history(&scope.attempt_id)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(local.consumed().await, parent);
    assert!(node
        .journal()
        .host_turn_finalization(&scope.scope_id)
        .await
        .unwrap()
        .is_none());
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert!(stub.events().is_empty());
    assert!(finished_tls["state"]["requests"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(finished_tls["state"]["threads_consumed"], true);
    let attempts: Vec<_> = std::fs::read_dir(fixture.join("runtime-attempts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(attempts.len(), 1);
    assert_eq!(
        std::fs::read(attempts[0].join("task-input.json")).unwrap(),
        expected
    );
    let vm: Value =
        serde_json::from_slice(&std::fs::read(attempts[0].join("vm-receipt.json")).unwrap())
            .unwrap();
    assert_eq!(vm["child"]["direct_child_reaped"], true);
    assert_eq!(vm["child"]["group_signals_confirmed"], true);
    assert_eq!(vm["task_input"]["original_file_reverified"], true);
    println!("original task refusal {case:?}: before_finish={before_finish:?}, source_finished={source_finished:?}, source_exit={source_exit:?}, provider/Dispatch0, original prepared task file and all source/VM/child/TLS cleanup retained; full outer and any pending call hold/no terminal");
}
