//! Explicit system Worker retains actual Work across HTTP poll cancellation.
use super::*;
use reasonbraid_node::{GuestSystemTaskAdapter, GuestTaskWorkPhase, Worker};
use std::collections::BTreeMap;
use std::sync::Arc;

#[tokio::test]
#[ignore = "actual system Worker/Node admission, held HTTP poll, source metadata recovery and owning joins; synthetic key removed, no provider grant"]
async fn bound_native_system_task_worker_retains_poll_custody_and_original_refusals() {
    for case in ["local-denial", "sql-drop", "canceled-poll"] {
        let (stub, hold) =
            StubControlPlane::start_holding_poll_response(BTreeMap::from([(TENANT.into(), 7)]))
                .await;
        let (fixture, node, seeded_local, operation, _, _) = task_binding::seeded_with_spec(
            &stub,
            case,
            None,
            task_binding::TaskSpec {
                parent: task_work::parent(),
                limits: task_work::limits(),
                objective: "Original system Worker poll custody Ω".into(),
            },
        )
        .await;
        let local = if case == "local-denial" {
            Arc::new(LocalBudget::new(BudgetDimensions {
                calls: Some(0),
                ..task_work::parent()
            }))
        } else {
            seeded_local
        };
        let mut guest = HostGuestConfig::new(
            "target/unopened-system-worker/runtime.json",
            "target/unopened-system-worker/artifacts",
            4312,
            18000,
        )
        .unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        if case == "canceled-poll" {
            host_process::native_inputs(&fixture, None);
            let key = fixture.join("secrets/api-key.json");
            let synthetic: Value = serde_json::from_slice(&std::fs::read(&key).unwrap()).unwrap();
            assert!(synthetic["value"]
                .as_str()
                .unwrap()
                .starts_with("synthetic-node-"));
            std::fs::remove_file(&key).unwrap();
            let profile = fixture.join("provider.json");
            let mut settings: Value =
                serde_json::from_slice(&std::fs::read(&profile).unwrap()).unwrap();
            settings["model"] = json!("reasonbraid-probe-model");
            settings["endpoint"] = json!("https://api.example.com/v1/responses");
            std::fs::write(&profile, serde_json::to_vec(&settings).unwrap()).unwrap();
            guest = native_config(&fixture, listener.local_addr().unwrap().port(), 18000);
        }
        let config = system_task_work::config(&fixture, &guest);
        let unbounded = Worker::<GuestSystemTaskAdapter>::new_guest_system_task(
            node.clone(),
            config.clone(),
            Arc::new(LocalBudget::new(BudgetDimensions::default())),
            Duration::from_millis(10),
        );
        assert!(matches!(
            unbounded,
            Err(error) if error.kind() == std::io::ErrorKind::InvalidInput
        ));
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        let writer = if case == "sql-drop" {
            Some(db.begin_with("BEGIN IMMEDIATE").await.unwrap())
        } else {
            None
        };
        if case == "canceled-poll" {
            sqlx::query("CREATE TRIGGER refuse_system_worker_unused BEFORE INSERT ON host_call_facts WHEN NEW.kind='unused' BEGIN SELECT RAISE(FAIL,'labeled original system Worker metadata failure'); END")
                .execute(&db).await.unwrap();
        }
        let worker = Worker::<GuestSystemTaskAdapter>::new_guest_system_task(
            node.clone(),
            config,
            local.clone(),
            Duration::from_millis(10),
        )
        .unwrap();
        let item = node.journal().work_items().await.unwrap().remove(0);
        let scheduled = worker.process(&item).await;
        let mut sql_snapshot = None;
        let mut poll_snapshot = None;
        let mut refused = None;
        if case == "sql-drop" {
            let preparing = tokio::time::timeout(Duration::from_secs(2), async {
                while worker.guest_system_task_phase(&operation)
                    != Some(GuestTaskWorkPhase::Preparing)
                {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await;
            let before: Result<i64, _> = sqlx::query_scalar("SELECT COUNT(*) FROM attempts")
                .fetch_one(&db)
                .await;
            let released = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let signal = released.clone();
            let release = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                let rolled = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(writer.unwrap().rollback());
                signal.store(true, std::sync::atomic::Ordering::SeqCst);
                rolled
            });
            // Actual current-thread destruction cannot finish before the
            // independent writer release and original owning admission join.
            drop(worker);
            let release_seen = released.load(std::sync::atomic::Ordering::SeqCst);
            let rolled = release.join();
            sql_snapshot = Some((preparing, before, release_seen, rolled));
        } else {
            if case == "canceled-poll" {
                let pending = tokio::time::timeout(Duration::from_secs(25), async {
                    while worker.guest_system_task_recovery_pending(&operation) != Some(true)
                        && worker.guest_system_task_phase(&operation)
                            != Some(GuestTaskWorkPhase::Returned)
                    {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                })
                .await;
                let arrived = {
                    let tick = worker.tick();
                    tokio::pin!(tick);
                    tokio::time::timeout(Duration::from_secs(2), async {
                        tokio::select! {
                            () = hold.arrived() => Ok(()),
                            result = &mut tick => Err(result),
                        }
                    })
                    .await
                    // Scope exit cancels the actual tick/HTTP response future.
                };
                let retained = worker.guest_system_task_recovery_pending(&operation);
                let charge = local.consumed().await;
                let attempts = node.journal().attempts_for_operation(&operation).await;
                // Repair and release before assertions or owning destruction.
                // Subsequent process/tick signals only this frozen metadata.
                let removed = sqlx::query("DROP TRIGGER refuse_system_worker_unused")
                    .execute(&db)
                    .await;
                hold.release();
                let handler = tokio::time::timeout(Duration::from_secs(2), hold.finished()).await;
                poll_snapshot = Some((
                    pending, arrived, retained, charge, attempts, removed, handler,
                ));
            }
            let first = tokio::time::timeout(Duration::from_secs(35), async {
                loop {
                    match worker.process(&item).await {
                        Err(error) => break error,
                        Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
                    }
                }
            })
            .await;
            let repeated = worker.process(&item).await;
            let tick = tokio::time::timeout(Duration::from_secs(2), worker.tick()).await;
            hold.release();
            let phase = worker.guest_system_task_phase(&operation);
            let recovery = worker.guest_system_task_recovery_pending(&operation);
            refused = Some((first, repeated, tick, phase, recovery));
            drop(worker); // Consume actual joins before captured assertions.
        }
        if let Err(error) = scheduled {
            assert_eq!(case, "local-denial");
            assert!(error
                .to_string()
                .contains("local headroom does not cover original host parent"));
        }
        if let Some((preparing, before, released, rolled)) = sql_snapshot {
            preparing.unwrap();
            assert_eq!(before.unwrap(), 0);
            assert!(released);
            rolled.unwrap().unwrap();
        }
        if let Some((pending, arrived, retained, charge, attempts, removed, handler)) =
            poll_snapshot
        {
            pending.unwrap();
            assert!(
                matches!(arrived, Ok(Ok(()))),
                "actual held HTTP poll required: {arrived:?}"
            );
            assert_eq!(retained, Some(true));
            assert_eq!(charge, task_work::parent());
            let attempts = attempts.unwrap();
            assert_eq!(attempts.len(), 1);
            assert_eq!(attempts[0].status, "outcome_unknown");
            removed.unwrap();
            handler.unwrap();
        }
        if let Some((first, repeated, tick, phase, recovery)) = refused {
            let first = first.unwrap().to_string();
            assert_eq!(repeated.unwrap_err().to_string(), first);
            assert_eq!(tick.unwrap().unwrap_err().to_string(), first);
            assert_eq!(phase, Some(GuestTaskWorkPhase::Returned));
            assert_eq!(recovery, Some(false));
            assert!(first.chars().count() <= 1100 && !first.contains('\0'));
            if case == "local-denial" {
                assert!(first.contains("local headroom does not cover original host parent"));
            } else {
                assert!(first.contains("original system task completion unverified"));
                assert!(first.contains("labeled original system Worker metadata failure"));
            }
        }
        let attempts = node
            .journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap();
        if case == "local-denial" {
            assert!(attempts.is_empty());
            assert_eq!(local.consumed().await, BudgetDimensions::default());
            assert!(!fixture.join("runtime-attempts").exists());
        } else {
            assert_eq!(attempts.len(), 1);
            assert_eq!(
                attempts[0].status,
                if case == "sql-drop" {
                    "prepared"
                } else {
                    "outcome_unknown"
                }
            );
            assert_eq!(local.consumed().await, task_work::parent());
            let scope: String = sqlx::query_scalar("SELECT scope_id FROM host_budget_scopes")
                .fetch_one(&db)
                .await
                .unwrap();
            let original = node.journal().host_budget_scope(&scope).await.unwrap();
            assert_eq!(original.attempt_id, attempts[0].attempt_id);
            assert_eq!(original.binding["operation_id"], operation);
            assert_eq!(original.limits, task_work::limits());
            assert!(node
                .journal()
                .host_turn_finalization(&scope)
                .await
                .unwrap()
                .is_none());
        }
        let dispatch: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='dispatch'")
                .fetch_one(&db)
                .await
                .unwrap();
        let unused: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='unused'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(dispatch, 0);
        assert_eq!(unused, i64::from(case == "canceled-poll"));
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!fixture.join("secrets/api-key.json").exists());
        db.close().await;
        println!("original system Worker {case}: explicit mode, canceled-poll/refusal/recovery custody and actual joins retained; no provider grant/report/terminal");
    }
}
