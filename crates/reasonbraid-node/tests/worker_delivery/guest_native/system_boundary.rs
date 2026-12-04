//! Actual Node/SQLite boundary inspection; no source, VM or provider starts.
use super::*;
use reasonbraid_node::HostCallUsage;

#[tokio::test]
async fn original_dispatched_current_boundary_checks_task_marker_and_root_budget() {
    for case in ["current", "edited-task", "resolved", "overrun"] {
        let stub = StubControlPlane::start().await;
        let task_input::TaskFixture {
            fixture: _fixture,
            node,
            local,
            task,
            parent,
            maximum,
            raw,
        } = task_input::original_task(
            &stub,
            case,
            "Inspect the original locked marker boundary.".into(),
        )
        .await;
        let scope = task.scope().clone();
        let call = task
            .turn()
            .reserve_call(maximum)
            .await
            .unwrap()
            .record_dispatch()
            .await
            .unwrap();
        let id = call.hold().call_id.clone();
        let fact = call.dispatch_fact().clone();
        call.check_current().await.unwrap();
        call.check_current().await.unwrap();
        if case == "edited-task" {
            let db = sqlx::SqlitePool::connect_with(
                sqlx::sqlite::SqliteConnectOptions::new().filename(node.journal().path()),
            )
            .await
            .unwrap();
            let mut changed: Value = serde_json::from_str(&raw).unwrap();
            changed["objective"] = json!("changed after marker");
            sqlx::query("UPDATE commands SET payload=? WHERE command_id=?")
                .bind(changed.to_string())
                .bind(scope.binding["command_id"].as_str().unwrap())
                .execute(&db)
                .await
                .unwrap();
            db.close().await;
        } else if case == "resolved" {
            node.journal()
                .record_host_call_event(
                    &id,
                    &HostCallEvent::OutcomeUnknown {
                        reason: "controlled current-boundary unknown".into(),
                    },
                    UtcTimestamp::now(),
                )
                .await
                .unwrap();
        } else if case == "overrun" {
            let other = task
                .turn()
                .reserve_call(maximum)
                .await
                .unwrap()
                .record_dispatch()
                .await
                .unwrap();
            node.journal()
                .record_host_call_event(
                    &other.hold().call_id,
                    &HostCallEvent::Completed {
                        usage: HostCallUsage {
                            input_tokens: Some(4097),
                            ..HostCallUsage::default()
                        },
                    },
                    UtcTimestamp::now(),
                )
                .await
                .unwrap();
            drop(other);
        }
        let before = node.journal().host_call_facts(&id).await.unwrap();
        let held = node
            .journal()
            .host_budget_held(&scope.scope_id)
            .await
            .unwrap();
        let charged = node
            .journal()
            .host_budget_charged(&scope.scope_id)
            .await
            .unwrap();
        let checked = call.check_current().await;
        if case == "current" {
            checked.unwrap();
            assert_eq!(before, vec![fact.clone()]);
        } else {
            let error = checked.unwrap_err().to_string();
            let expected = match case {
                "edited-task" => "original task command payload changed",
                "resolved" => "original dispatch marker is not current",
                _ => "host overrun prevents grant publication",
            };
            assert!(error.contains(expected), "{case}: {error}");
        }
        assert_eq!(node.journal().host_call_facts(&id).await.unwrap(), before);
        assert_eq!(
            node.journal()
                .host_budget_held(&scope.scope_id)
                .await
                .unwrap(),
            held
        );
        assert_eq!(
            node.journal()
                .host_budget_charged(&scope.scope_id)
                .await
                .unwrap(),
            charged
        );
        assert_eq!(call.dispatch_fact(), &fact);
        assert_eq!(local.consumed().await, parent);
        assert!(node
            .journal()
            .host_turn_finalization(&scope.scope_id)
            .await
            .unwrap()
            .is_none());
        assert!(node.journal().pending_events().await.unwrap().is_empty());
        assert!(stub.events().is_empty());
        println!("original current boundary {case}: actual marker/root held, no new fact/charge/producer/terminal");
    }
}
