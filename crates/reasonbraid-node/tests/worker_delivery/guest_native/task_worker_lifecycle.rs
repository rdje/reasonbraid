//! Actual Worker observation cancellation/recovery and original refusal boundaries.
use super::task_work::{config, limits, parent};
use super::*;
use reasonbraid_node::{GuestTaskAdapter, Worker};
use std::collections::BTreeMap;
use std::sync::Arc;

type NativeWorker = (
    Fixture,
    Node,
    Arc<LocalBudget>,
    String,
    Worker<GuestTaskAdapter>,
    host_complete::TlsFixture,
    std::net::TcpListener,
);

async fn native_worker(stub: &StubControlPlane, tag: &str) -> NativeWorker {
    let (fixture, node, local, operation, _, _) = task_binding::seeded_with_spec(
        stub,
        tag,
        None,
        task_binding::TaskSpec {
            parent: parent(),
            limits: limits(),
            objective: format!("Original Worker lifecycle {tag} Ω"),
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
    let worker = Worker::<GuestTaskAdapter>::new_guest_task(
        node.clone(),
        config,
        local.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    (fixture, node, local, operation, worker, tls, listener)
}

#[tokio::test]
#[ignore = "actual Worker task/VM/source and canceled HTTP receipt after peer arrival; qualified task image required"]
async fn canceled_delivery_retains_original_owner_event_and_once_settlement() {
    let (stub, hold) =
        StubControlPlane::start_holding_event_response(BTreeMap::from([(TENANT.into(), 7)])).await;
    let (_fixture, node, local, operation, worker, mut tls, listener) =
        native_worker(&stub, "worker-canceled-delivery").await;
    let item = node.journal().work_items().await.unwrap().remove(0);
    {
        let observing = async {
            loop {
                worker.process(&item).await.unwrap();
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::pin!(observing);
        tokio::time::timeout(Duration::from_secs(25), async {
            tokio::select! {
                ()=hold.arrived()=>(),
                ()=&mut observing=>panic!("original delivery observation ended"),
            }
        })
        .await
        .unwrap();
        // Leaving this scope drops the actual in-flight process/HTTP future.
        // The Worker registry must still hold its original joined result.
    }
    let pending = node.journal().pending_events().await.unwrap();
    assert_eq!(pending.len(), 1);
    let original = pending[0].clone();
    let charged = local.consumed().await;
    hold.release();
    tokio::time::timeout(Duration::from_secs(2), hold.finished())
        .await
        .unwrap();
    worker.process(&item).await.unwrap();
    worker.process(&item).await.unwrap();
    drop(worker);
    let finished = tls.finish();
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["requests"].as_array().unwrap().len(), 1);
    let events = stub.events();
    assert_eq!(events.len(), 2, "two HTTP attempts, one original event");
    assert!(events
        .iter()
        .all(|event| event.event_id == original.event_id
            && event.operation_id == operation
            && event.channel_version == 8));
    assert_eq!(events[0].payload, events[1].payload);
    assert_eq!(
        events[0].payload["content"],
        "reasonbraid synthetic startup response"
    );
    assert_eq!(local.consumed().await, charged);
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        1
    );
    drop(listener);
}

#[tokio::test]
#[ignore = "actual Worker tick progresses original frozen task terminal recovery; qualified task image required"]
async fn ticks_retry_original_frozen_terminal_without_second_work() {
    let stub = StubControlPlane::start_with_epochs(BTreeMap::from([(TENANT.into(), 7)])).await;
    let (_fixture, node, local, operation, worker, mut tls, listener) =
        native_worker(&stub, "worker-terminal-tick").await;
    let pool = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TRIGGER refuse_worker_terminal BEFORE INSERT ON host_turn_finalizations BEGIN SELECT RAISE(FAIL,'original Worker terminal storage failure'); END").execute(&pool).await.unwrap();
    let item = node.journal().work_items().await.unwrap().remove(0);
    worker.process(&item).await.unwrap();
    tokio::time::timeout(Duration::from_secs(25), async {
        while worker.guest_task_recovery_pending(&operation) != Some(true) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let (scope, frozen): (String, String) =
        sqlx::query_as("SELECT scope_id,closed_at FROM host_budget_closures")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(local.consumed().await, parent());
    assert!(stub.events().is_empty());
    sqlx::query("DROP TRIGGER refuse_worker_terminal")
        .execute(&pool)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while stub.events().is_empty() {
            worker.tick().await.unwrap();
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    drop(worker);
    let finished = tls.finish();
    assert_eq!(finished["state"]["threads_consumed"], true);
    assert_eq!(finished["state"]["requests"].as_array().unwrap().len(), 1);
    let receipt = node
        .journal()
        .host_turn_finalization(&scope)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(receipt.recorded_at().to_rfc3339(), frozen);
    assert_eq!(local.consumed().await, receipt.charge());
    assert_eq!(stub.events().len(), 1);
    assert_eq!(stub.events()[0].payload, receipt.event().payload);
    assert_eq!(
        node.journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(node.journal().pending_events().await.unwrap().is_empty());
    pool.close().await;
    drop(listener);
}

#[tokio::test]
#[ignore = "actual Worker central refusal and unsupported revision/target context on supported Darwin arm64; no task VM/provider"]
async fn central_and_unsupported_context_refuse_before_task_children() {
    for case in ["central", "revise", "target"] {
        let stub = StubControlPlane::start().await;
        let (fixture, node, _, operation, _, _) = task_binding::seeded_with_spec(
            &stub,
            &format!("worker-refuse-{case}"),
            None,
            task_binding::TaskSpec {
                parent: if case == "central" {
                    BudgetDimensions {
                        calls: Some(1),
                        ..parent()
                    }
                } else {
                    parent()
                },
                limits: limits(),
                objective: "Original refused Worker context".into(),
            },
        )
        .await;
        let pool = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        if case != "central" {
            let original: String = sqlx::query_scalar("SELECT payload FROM commands")
                .fetch_one(&pool)
                .await
                .unwrap();
            let mut value: Value = serde_json::from_str(&original).unwrap();
            if case == "revise" {
                value["kind"] = json!("revise");
            }
            value["target_event_id"] = json!(reasonbraid_core::EventId::new().to_string());
            sqlx::query("UPDATE commands SET payload=?")
                .bind(value.to_string())
                .execute(&pool)
                .await
                .unwrap();
        }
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
        let local = Arc::new(LocalBudget::new(parent()));
        let worker = Worker::<GuestTaskAdapter>::new_guest_task(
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
        if case == "central" {
            assert!(matches!(error, WorkerError::GuestTask(_)));
            assert!(error
                .to_string()
                .contains("host limits exceed metered parent dimensions"));
        } else {
            assert!(matches!(error, WorkerError::MalformedPayload(_)));
        }
        drop(worker);
        assert_eq!(local.consumed().await, BudgetDimensions::default());
        assert!(node
            .journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap()
            .is_empty());
        let scopes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM host_budget_scopes")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(scopes, 0);
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!fixture.join("runtime-attempts").exists());
        pool.close().await;
    }
}
