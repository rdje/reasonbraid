//! Original task freshness before source child/credential preparation.
use super::*;
use reasonbraid_node::GuestSerialEvent;

#[tokio::test]
#[ignore = "actual original task VM/Call/source preparation freshness; explicit qualified task artifacts and native runtime required"]
async fn bound_native_task_edit_after_reservation_refuses_source_child() {
    for case in [
        LaunchCase::SyncBypass,
        LaunchCase::EditedTask,
        LaunchCase::CanceledWait,
    ] {
        source_case(case).await;
    }
}

#[tokio::test]
#[ignore = "actual original task request descriptor/SQL/cancel gate; qualified task artifacts/native runtime required"]
async fn bound_native_task_request_changes_refuse_before_source_child() {
    for case in [
        LaunchCase::RequestEdited,
        LaunchCase::RequestReplaced,
        LaunchCase::RequestEditedDuringWait,
        LaunchCase::CanceledWait,
    ] {
        source_case(case).await;
    }
}

#[derive(Clone, Copy, Debug)]
enum LaunchCase {
    SyncBypass,
    EditedTask,
    CanceledWait,
    RequestEdited,
    RequestReplaced,
    RequestEditedDuringWait,
}

async fn source_case(case: LaunchCase) {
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
        "task-source-edit",
        "Original task source preparation".into(),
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
        let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["model"] = json!("reasonbraid-probe-model");
        std::fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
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
    let request = root
        .join(worker.received_broker_call().unwrap().work())
        .join("request.json");
    let mut source = worker.prepare_source_call();
    assert_eq!(source.reserve().await, GuestSourceCallPhase::InputReady);
    let call_id = match source.custody() {
        GuestSourceCallCustody::Input(input) => input.hold().call_id.clone(),
        _ => unreachable!("actual original pending required"),
    };
    assert_eq!(source.prepare(), GuestSourceCallPhase::Prepared);
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    let (launched, expected_phase) = if matches!(case, LaunchCase::RequestEditedDuringWait) {
        let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut launching = Box::pin(source.launch_checked());
        assert!(
            tokio::time::timeout(Duration::from_millis(30), &mut launching)
                .await
                .is_err()
        );
        let mut bytes = std::fs::read(&request).unwrap();
        bytes.push(b' ');
        std::fs::write(&request, bytes).unwrap();
        writer.rollback().await.unwrap();
        db.close().await;
        (launching.await, GuestSourceCallPhase::LaunchFailed)
    } else if matches!(case, LaunchCase::CanceledWait) {
        let original_pointer = match source.custody() {
            GuestSourceCallCustody::Prepared(owner) => &**owner as *const _,
            _ => unreachable!("actual original preparation required"),
        };
        let writer = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut launching = Box::pin(source.launch_checked());
        assert!(
            tokio::time::timeout(Duration::from_millis(30), &mut launching)
                .await
                .is_err()
        );
        drop(launching);
        let GuestSourceCallCustody::Launching(owner) = source.custody() else {
            panic!("actual preparation retained outside canceled future")
        };
        assert_eq!(&**owner as *const _, original_pointer);
        assert_eq!(owner.hold().call_id, call_id);
        writer.rollback().await.unwrap();
        db.close().await;
        assert_eq!(
            source.launch_checked().await,
            GuestSourceCallPhase::Launching
        );
        assert_eq!(source.launch(), GuestSourceCallPhase::Launching);
        (source.phase(), GuestSourceCallPhase::Launching)
    } else {
        if matches!(
            case,
            LaunchCase::RequestEdited | LaunchCase::RequestReplaced
        ) {
            let mut bytes = std::fs::read(&request).unwrap();
            if matches!(case, LaunchCase::RequestReplaced) {
                std::fs::rename(&request, request.with_file_name("original-request.json")).unwrap();
            } else {
                bytes.push(b' ');
            }
            std::fs::write(&request, bytes).unwrap();
            std::fs::set_permissions(&request, std::fs::Permissions::from_mode(0o600)).unwrap();
        } else {
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("changed after original source reservation");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
        }
        db.close().await;
        let phase = if matches!(case, LaunchCase::SyncBypass) {
            source.launch()
        } else {
            source.launch_checked().await
        };
        (phase, GuestSourceCallPhase::LaunchFailed)
    };
    let readiness = source.receive_ready();
    worker.cancel_guest();
    let finished_source = source.finish();
    let started = match source.custody() {
        GuestSourceCallCustody::Stopped { owner, .. } => owner.was_started(),
        GuestSourceCallCustody::LaunchFailed(error) => {
            let reasonbraid_node::GuestSourceLaunchError::BeforeLaunch(error, owner) =
                error.as_ref()
            else {
                panic!("original preparation retained before native launch")
            };
            assert_eq!(owner.hold().call_id, call_id);
            let expected = if matches!(case, LaunchCase::SyncBypass) {
                "original task source requires checked launch"
            } else if matches!(case, LaunchCase::EditedTask) {
                "original task command payload changed"
            } else {
                "original task request identity"
            };
            assert!(error.to_string().contains(expected));
            false
        }
        GuestSourceCallCustody::Launching(owner) => {
            assert!(matches!(case, LaunchCase::CanceledWait));
            assert_eq!(owner.hold().call_id, call_id);
            false
        }
        custody => panic!("actual cleanup custody required: {custody:?}"),
    };
    drop(source);
    let stopped = worker.finish();
    let finished_tls = tls.finish();
    let stopped = stopped.unwrap();
    assert!(stopped.exit_status().is_some());
    assert_eq!(stopped.into_turn().scope().scope_id, scope.scope_id);
    assert!(node
        .journal()
        .host_call_facts(&call_id)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        node.journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap()
            .dimensions()
            .calls,
        Some(1)
    );
    assert_eq!(local.consumed().await, parent);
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
    println!("original source freshness {case:?}: launched={launched:?}, readiness={readiness:?}, source_started={started}, finished_source={finished_source:?}; original source/VM/child/TLS cleanup consumed; no provider/Dispatch, full outer and pending hold retained");
    assert!(
        !started,
        "changed original task must refuse before source child/key preparation"
    );
    assert_eq!(launched, expected_phase);
}
