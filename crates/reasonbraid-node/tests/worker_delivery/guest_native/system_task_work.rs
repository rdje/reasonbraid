//! Original system work owns Node admission, SDK/native joins and recovery.
use super::*;
use reasonbraid_node::{
    GuestSystemTaskFinishError, GuestSystemTaskWorkCustody, GuestSystemTaskWorkExecution,
    GuestSystemTaskWorkerConfig, GuestTaskRun, GuestTaskWorkError, GuestTaskWorkPhase,
};

pub(super) fn config(fixture: &Fixture, guest: &HostGuestConfig) -> GuestSystemTaskWorkerConfig {
    let root = reasonbraid_core::repository_root().unwrap();
    GuestSystemTaskWorkerConfig::parse(&serde_json::to_vec(&json!({
        "version":3,
        "turn":{"lifetime_ms":25000,"limits":{"calls":2,"input_tokens":4096,"output_tokens":4096,"wall_clock_seconds":30,"request_bytes":262144,"response_bytes":262144}},
        "guest":{"runtime_profile":guest.runtime_profile(),"artifacts":guest.artifacts(),"host_control_port":guest.host_control_port(),"lifetime_ms":guest.lifetime_ms()},
        "call":{"provider_profile":relative(&root,&fixture.join("provider.json")),"lifetime_ms":5000,"limits":{"calls":1,"input_tokens":2048,"output_tokens":2048,"wall_clock_seconds":10,"request_bytes":131072,"response_bytes":131072}},
    })).unwrap()).unwrap()
}

#[tokio::test]
#[ignore = "actual original system work/Node admission/SQL stop/SDK/source recovery and joins; synthetic key removed, no provider grant"]
async fn bound_native_system_task_work_retains_admission_refusals_and_original_recovery() {
    for case in [
        "queued-stop",
        "local-denial",
        "sql-stop",
        "metadata-pending",
    ] {
        let stub = StubControlPlane::start().await;
        let parent = task_work::parent();
        let limits = task_work::limits();
        let (fixture, node, seeded_local, operation, work, _) = task_binding::seeded_with_spec(
            &stub,
            case,
            None,
            task_binding::TaskSpec {
                parent,
                limits,
                objective: "Original bounded system owning work Ω".into(),
            },
        )
        .await;
        let local = if case == "local-denial" {
            std::sync::Arc::new(LocalBudget::new(BudgetDimensions {
                calls: Some(0),
                ..parent
            }))
        } else {
            seeded_local
        };
        let mut guest = HostGuestConfig::new(
            "target/unopened-system-work/runtime.json",
            "target/unopened-system-work/artifacts",
            4312,
            18000,
        )
        .unwrap();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        if case == "metadata-pending" {
            let root = reasonbraid_core::repository_root().unwrap();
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
            assert!(relative(&root, &profile).starts_with("target/"));
        }
        let settings = config(&fixture, &guest);
        let run =
            GuestTaskRun::from_work(&work, (Utc::now() + chrono::Duration::seconds(25)).into())
                .unwrap();
        let db = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
        )
        .await
        .unwrap();
        let writer = if case == "sql-stop" {
            Some(db.begin_with("BEGIN IMMEDIATE").await.unwrap())
        } else {
            None
        };
        if case == "metadata-pending" {
            sqlx::query("CREATE TRIGGER refuse_system_work_unused BEFORE INSERT ON host_call_facts WHEN NEW.kind='unused' BEGIN SELECT RAISE(FAIL,'labeled original system work metadata failure'); END")
                .execute(&db).await.unwrap();
        }
        let execution = GuestSystemTaskWorkExecution::spawn(
            node.clone(),
            &operation,
            run.clone(),
            settings,
            local.clone(),
        )
        .unwrap();
        let control = execution.control().unwrap();
        assert_eq!(control.phase(), GuestTaskWorkPhase::Queued);
        let mut sql_snapshot = None;
        let mut metadata_snapshot = None;
        if case == "queued-stop" {
            control.request_stop();
            assert_eq!(
                control.start().unwrap_err().kind(),
                std::io::ErrorKind::Interrupted
            );
        } else {
            control.start().unwrap();
            if case == "sql-stop" {
                let preparing = tokio::time::timeout(Duration::from_secs(2), async {
                    while control.phase() != GuestTaskWorkPhase::Preparing
                        && control.phase() != GuestTaskWorkPhase::Returned
                    {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                })
                .await;
                let phase = control.phase();
                let body = execution.body_finished();
                let before: Result<i64, _> =
                    sqlx::query_scalar("SELECT COUNT(*) FROM attempts WHERE operation_id=?")
                        .bind(&operation)
                        .fetch_one(&db)
                        .await;
                control.request_stop();
                let rolled = writer.unwrap().rollback().await;
                // No assertion can unwind with the original writer held.
                sql_snapshot = Some((preparing, phase, body, before, rolled));
            } else if case == "metadata-pending" {
                let pending = tokio::time::timeout(Duration::from_secs(25), async {
                    while !control.recovery_pending()
                        && control.phase() != GuestTaskWorkPhase::Returned
                    {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                })
                .await;
                let snapshot = (
                    control.recovery_pending(),
                    execution.body_finished(),
                    execution.joined_result().is_some(),
                    local.consumed().await,
                );
                let status = node.journal().attempts_for_operation(&operation).await;
                let removed = sqlx::query("DROP TRIGGER refuse_system_work_unused")
                    .execute(&db)
                    .await;
                let signaled = control.retry_recovery();
                // Repair and signal before checking any captured failure, so
                // unwinding cannot abandon an intentionally pending original join.
                metadata_snapshot = Some((pending, snapshot, status, removed, signaled));
            }
        }
        let result = tokio::task::spawn_blocking(move || execution.into_result())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(control.phase(), GuestTaskWorkPhase::Returned);
        assert!(!control.recovery_pending());
        assert_eq!(result.operation_id(), operation);
        assert_eq!(result.run(), &run);
        let (custody, errors) = result.into_parts();
        if let Some((preparing, phase, body, before, rolled)) = sql_snapshot {
            preparing.unwrap();
            assert_eq!(phase, GuestTaskWorkPhase::Preparing);
            assert!(!body);
            assert_eq!(before.unwrap(), 0);
            rolled.unwrap();
        }
        if let Some((pending, (retained, body, joined, charge), status, removed, signaled)) =
            metadata_snapshot
        {
            pending.unwrap();
            assert!(retained && !body && !joined);
            assert_eq!(charge, parent);
            let rows = status.unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].status, "outcome_unknown");
            removed.unwrap();
            signaled.unwrap();
        }
        match custody {
            GuestSystemTaskWorkCustody::Unprepared if case == "queued-stop" => {
                assert!(errors.is_empty())
            }
            GuestSystemTaskWorkCustody::Unprepared if case == "local-denial" => {
                assert!(
                    matches!(errors.as_slice(), [GuestTaskWorkError::Admission(error)] if error.to_string().contains("local headroom does not cover original host parent"))
                );
            }
            GuestSystemTaskWorkCustody::Prepared(prepared) if case == "sql-stop" => {
                assert!(errors.is_empty());
                assert_eq!(prepared.scope().binding["operation_id"], operation);
                assert_eq!(
                    UtcTimestamp::from(prepared.scope().deadline),
                    run.deadline()
                );
                assert_eq!(prepared.scope().limits, limits);
            }
            GuestSystemTaskWorkCustody::Completion(error) if case == "metadata-pending" => {
                assert!(errors.is_empty());
                let GuestSystemTaskFinishError::Unverified(original) = *error else {
                    panic!("original unverified system owner required")
                };
                assert_eq!(original.run(), &run);
                assert_eq!(original.known_sources(), 0);
                assert!(original.answer().is_none());
                assert!(
                    matches!(original.custody(), reasonbraid_node::GuestSystemTaskSerialCustody::Uncertain(owner) if owner.recorded())
                );
                assert!(original.errors().iter().any(|error| matches!(error, reasonbraid_node::GuestSystemTaskSerialError::Budget(error) if error.to_string().contains("labeled original system work metadata failure"))));
                assert!(original.errors().iter().any(|error| matches!(
                    error,
                    reasonbraid_node::GuestSystemTaskSerialError::Io(_)
                )));
            }
            other => panic!("original system work {case}: {other:?}, errors={errors:?}"),
        }
        let attempts = node
            .journal()
            .attempts_for_operation(&operation)
            .await
            .unwrap();
        if matches!(case, "queued-stop" | "local-denial") {
            assert!(attempts.is_empty());
            assert_eq!(local.consumed().await, BudgetDimensions::default());
            assert!(!fixture.join("runtime-attempts").exists());
        } else {
            assert_eq!(attempts.len(), 1);
            assert_eq!(
                attempts[0].status,
                if case == "sql-stop" {
                    "prepared"
                } else {
                    "outcome_unknown"
                }
            );
            assert_eq!(local.consumed().await, parent);
            let scopes: Vec<(String, String)> =
                sqlx::query_as("SELECT scope_id,attempt_id FROM host_budget_scopes")
                    .fetch_all(&db)
                    .await
                    .unwrap();
            assert_eq!(scopes.len(), 1);
            assert_eq!(scopes[0].1, attempts[0].attempt_id);
            let scope = node
                .journal()
                .host_budget_scope(&scopes[0].0)
                .await
                .unwrap();
            assert_eq!(scope.scope_id, scopes[0].0);
            assert_eq!(scope.attempt_id, attempts[0].attempt_id);
            assert_eq!(scope.binding["operation_id"], operation);
            assert_eq!(scope.limits, limits);
            assert_eq!(UtcTimestamp::from(scope.deadline), run.deadline());
            assert!(node
                .journal()
                .host_turn_finalization(&scope.scope_id)
                .await
                .unwrap()
                .is_none());
        }
        let dispatches: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='dispatch'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(dispatches, 0);
        let unused: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM host_call_facts WHERE kind='unused'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(unused, i64::from(case == "metadata-pending"));
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        assert!(!fixture.join("secrets/api-key.json").exists());
        db.close().await;
        println!("original system work {case}: admission/parent/root/first errors and actual SDK/source/guest/thread joins retained, no provider grant/report/terminal");
    }
}
