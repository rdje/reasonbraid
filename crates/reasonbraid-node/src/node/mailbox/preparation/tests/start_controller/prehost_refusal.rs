//! Actual never-hosted/Prepared/Dispatched closure; no VM or receipt is used.
use super::*;

pub(super) async fn assert_refusal(
    node: &Node,
    original: crate::RetainedMailboxOriginal,
    fixture: &reasonbraid_core::fixture::Fixture,
    policy: &str,
    profile: &str,
    case: ControllerCase,
    outbox: Option<&super::refusal_finish::ReportGate>,
) {
    use std::os::unix::fs::PermissionsExt;
    let file = fixture.join("refusal-settings.json");
    std::fs::write(
        &file,
        serde_json::to_vec(&json!({"version":1,"policy":policy,
            "startup_profile":profile,"max_calls":2,"call_maximum":{"calls":1,
            "input_tokens":1,"output_tokens":1,"wall_clock_seconds":1,
            "request_bytes":1024,"response_bytes":1024}}))
        .unwrap(),
    )
    .unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let relative = file
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    let command = original.command_id();
    let alias = node.pending_mailbox_original(command).unwrap();
    let prepared = node
        .prepare_mailbox_original(&original, policy)
        .await
        .unwrap();
    let hold = prepared.local_hold().clone();
    let host = if case == ControllerCase::RefusalNeverHosted {
        drop(prepared);
        None
    } else {
        let host = node.attach_mailbox_host(prepared, policy).await.unwrap();
        if case == ControllerCase::RefusalDispatched {
            // Actual returned intent is lost before this driver sees it. Empty
            // registrations still cannot erase the real possible-Dispatch mark.
            drop(host.record_local_start_intent().await.unwrap());
        }
        Some(host)
    };
    let parts = original.data().command().as_parts();
    let input = parts.input.as_parts();
    let (tenant, role, root_id) = (
        input.tenant_id,
        input.recipient_role,
        parts.root.root_message_id.clone(),
    );
    let baseline = node
        .journal()
        .mailbox_local_root(tenant, role, &root_id)
        .await
        .unwrap()
        .unwrap();
    let mut cycle = node
        .mailbox_cycle_controller(
            original,
            crate::MailboxWorkerConfig::hold_file(relative).unwrap(),
        )
        .unwrap();
    if host.is_none() {
        assert!(cycle.stop_preparation());
    }
    let first_cause = cycle.prepare().await.unwrap_err() as *const _ as usize;
    assert_eq!(cycle.phase(), crate::MailboxCyclePhase::Refused);
    assert!(cycle.result().is_none() && cycle.hosted().is_none());
    *node.state.write().await = NodeState::Offline;
    let writer = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(fixture.join("node.db"))
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("CREATE TRIGGER prehost_refusal_fault BEFORE INSERT ON mailbox_outgoing_reports BEGIN SELECT RAISE(ABORT,'controlled prehost refusal fault'); END")
        .execute(&writer).await.unwrap();
    let error = cycle.progress().await.unwrap_err();
    match error {
        MailboxHostError::Closure(error) => {
            assert!(matches!(**error, crate::MailboxCloseError::Journal(_)))
        }
        MailboxHostError::Journal(_) => {}
        _ => panic!("native closure/report storage cause required: {error}"),
    }
    assert!(std::error::Error::source(error).is_some());
    assert_eq!(
        cycle.setup_failure().unwrap() as *const _ as usize,
        first_cause
    );
    assert!(cycle.result().is_none());
    assert!(node
        .journal()
        .mailbox_report(command)
        .await
        .unwrap()
        .is_none());
    let (closed_first, hosted_first) = {
        let state = alias.original.preparation.lock().await;
        (state.closure.clone(), state.host_terminal.clone())
    };
    assert_eq!(closed_first.is_some(), host.is_none());
    assert_eq!(hosted_first.is_some(), host.is_some());
    sqlx::query("DROP TRIGGER prehost_refusal_fault")
        .execute(&writer)
        .await
        .unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(cycle.progress());
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert!(cycle.result().is_none());
    block.rollback().await.unwrap();
    let first_result = cycle.progress().await.unwrap() as *const _ as usize;
    let saved = cycle.result().unwrap().clone();
    assert_eq!(cycle.phase(), crate::MailboxCyclePhase::Reported);
    if let Some(first) = closed_first {
        assert!(first.matches_saved(&saved));
        assert_eq!(cycle.closed_original().unwrap().saved_report(), &saved);
        assert!(cycle.refusal_host().is_none());
    }
    if let Some(first) = hosted_first {
        assert!(first.matches_saved(&saved));
        assert!(cycle.closed_original().is_none());
        let retained = cycle.refusal_host().unwrap();
        assert!(retained.is_same_host(host.as_ref().unwrap()));
        assert_eq!(
            retained.local_startup_cleanup_phase(),
            crate::MailboxHostStartupCleanupPhase::Joined
        );
    }
    assert_eq!(
        cycle.progress().await.unwrap() as *const _ as usize,
        first_result
    );
    assert_eq!(
        cycle.prepare().await.unwrap_err() as *const _ as usize,
        first_cause
    );
    assert!(!cycle.stop_preparation());
    let root = node
        .journal()
        .mailbox_local_root(tenant, role, &root_id)
        .await
        .unwrap()
        .unwrap();
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(&writer)
            .await
            .unwrap();
    if case == ControllerCase::RefusalDispatched {
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
        ));
        assert_eq!(saved.report.usage, None);
        assert_eq!(root, baseline);
        assert_eq!(count, 0);
    } else {
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::KnownFailure {
                reason: reasonbraid_core::MailboxFailureReason::LocalAdmissionRefused
            }
        ));
        assert_eq!(saved.report.usage.as_ref().unwrap().calls, Some(0));
        let zero = reasonbraid_core::MailboxResources {
            calls: 0,
            input_tokens: 0,
            output_tokens: 0,
            wall_clock_seconds: 0,
        };
        assert_eq!(root.held, zero);
        assert_eq!(root.charged, zero);
        assert_eq!(root.slots, 0);
        assert_eq!(root.admissions, baseline.admissions);
        assert_eq!(count, 1);
    }
    assert_eq!(
        node.journal()
            .mailbox_local_hold(command)
            .await
            .unwrap()
            .as_ref(),
        Some(&hold)
    );
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    assert!(!fixture.join("missing-startup.json").exists());
    println!("retained refusal witness: never-hosted={}, possible-Dispatched={}, native report INSERT rollback/canceled same SQL observer/Offline retry/first event-cause-result, original zero settlement once or unknown full holds, actual owner retained and host root joined after saved report; no producer, receipt or retirement", host.is_none(),case==ControllerCase::RefusalDispatched);
    drop(alias);
    if let Some(outbox) = outbox {
        super::refusal_finish::assert_retired(node, &mut cycle, &writer, outbox).await;
    }
    writer.close().await;
}
