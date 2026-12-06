//! Actual failed startup, retained cycle observer and original storage retry.
use super::*;
mod hosted_delivery;
pub(super) use hosted_delivery::ReportGate;

pub(super) async fn assert_cycle(
    node: &Node,
    original: crate::RetainedMailboxOriginal,
    host: &crate::MailboxHostAttachment,
    intent: crate::MailboxHostLocalIntent,
    fixture: &reasonbraid_core::fixture::Fixture,
    stop: bool,
    report_gate: Option<&ReportGate>,
) {
    use std::os::unix::fs::PermissionsExt;
    let path = fixture.join("node.db");
    let root = reasonbraid_core::repository_root().unwrap();
    let relative = fixture
        .path()
        .strip_prefix(&root)
        .unwrap()
        .to_str()
        .unwrap();
    let policy_name = format!("{relative}/policy.json");
    let profile_name = format!("{relative}/missing-startup.json");
    let file = fixture.join("cycle-settings.json");
    std::fs::write(
        &file,
        serde_json::to_vec(&json!({
            "version":1,"policy":policy_name,"startup_profile":profile_name,"max_calls":2,
            "call_maximum":{"calls":1,"input_tokens":1,"output_tokens":1,
                "wall_clock_seconds":1,"request_bytes":1024,"response_bytes":1024}
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let relative = file
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    let settings = crate::MailboxWorkerConfig::hold_file(relative).unwrap();
    let mut cycle = node
        .mailbox_host_cycle_controller(intent, settings)
        .unwrap();
    assert!(cycle.host().is_same_host(host));
    assert_eq!(cycle.phase(), crate::MailboxHostCyclePhase::Startup);
    assert!(cycle.result().is_none() && cycle.failure().is_none());
    let writer = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let parts = original.data().command().as_parts();
    let input = parts.input.as_parts();
    let root = node
        .journal()
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &parts.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    // Install the fault before the retained startup can acquire the writer.
    let mut fault = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("CREATE TRIGGER hosted_cycle_fault BEFORE INSERT ON mailbox_outgoing_reports BEGIN SELECT RAISE(ABORT, 'controlled hosted cycle persistence failure'); END")
        .execute(&mut *fault).await.unwrap();
    fault.commit().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(cycle.progress());
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert_eq!(cycle.phase(), crate::MailboxHostCyclePhase::Startup);
    assert_eq!(
        host.local_startup_phase(),
        crate::MailboxHostStartupPhase::Claimed
    );
    assert!(cycle.result().is_none());
    block.rollback().await.unwrap();
    if stop {
        cycle.finish_root_cleanup().await.unwrap();
        assert_eq!(cycle.phase(), crate::MailboxHostCyclePhase::Cleanup);
    }
    let MailboxHostError::Journal(error) = cycle.progress().await.unwrap_err() else {
        panic!("host cycle must reach the deliberate report write fault");
    };
    let crate::MailboxJournalError::Storage(sqlx::Error::Database(fault)) = error.as_ref() else {
        panic!("expected the SQLite trigger error, observed {error:?}");
    };
    assert_eq!(
        fault.message(),
        "controlled hosted cycle persistence failure"
    );
    assert_eq!(
        cycle.phase(),
        crate::MailboxHostCyclePhase::ConservativeReport
    );
    assert_eq!(cycle.call_count(), 0);
    assert!(cycle.result().is_none());
    if stop {
        assert!(matches!(cycle.failure(), Some(MailboxHostError::Closing)));
    } else {
        assert!(
            matches!(cycle.failure(),Some(MailboxHostError::Source(error)) if error.kind()==std::io::ErrorKind::NotFound)
        );
    }
    let failure = cycle.failure().unwrap() as *const _ as usize;
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    let first = original
        .original
        .preparation
        .lock()
        .await
        .host_terminal
        .as_ref()
        .unwrap()
        .clone();
    assert!(!first.is_recorded() && first.is_unknown());
    assert!(node
        .journal()
        .mailbox_report(original.command_id())
        .await
        .unwrap()
        .is_none());
    let mut restore = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    sqlx::query("DROP TRIGGER hosted_cycle_fault")
        .execute(&mut *restore)
        .await
        .unwrap();
    restore.commit().await.unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(cycle.progress());
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert_eq!(
        cycle.phase(),
        crate::MailboxHostCyclePhase::ConservativeReport
    );
    assert!(cycle.result().is_none());
    block.rollback().await.unwrap();
    *node.state.write().await = crate::NodeState::Offline;
    let saved = cycle.progress().await.unwrap().clone();
    assert!(first.matches_saved(&saved));
    assert!(matches!(
        saved.report.outcome,
        reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
    ));
    assert_eq!(saved.report.usage, None);
    let first_result = cycle.result().unwrap() as *const _ as usize;
    assert_eq!(
        cycle.progress().await.unwrap() as *const _ as usize,
        first_result
    );
    cycle.finish_root_cleanup().await.unwrap();
    assert_eq!(
        cycle.progress().await.unwrap() as *const _ as usize,
        first_result
    );
    assert_eq!(cycle.failure().unwrap() as *const _ as usize, failure);
    assert_eq!(cycle.phase(), crate::MailboxHostCyclePhase::Reported);
    assert_eq!(
        node.journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &parts.root.root_message_id
            )
            .await
            .unwrap()
            .unwrap(),
        root
    );
    assert_eq!(
        node.journal()
            .mailbox_attempt(original.command_id())
            .await
            .unwrap()
            .unwrap()
            .status,
        reasonbraid_core::ProviderAttemptState::OutcomeUnknown
    );
    let settled: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(original.command_id().to_string())
            .fetch_one(&writer)
            .await
            .unwrap();
    assert_eq!(settled, 0);
    assert!(!fixture.join("missing-startup.json").exists());
    println!("retained hosted cycle witness: stop={stop}, actual canceled SQL startup observer/first native failure, all-observer stop before original root joins, frozen unknown report after INSERT abort and canceled same SQLite retry, exact first result/cause/Offline replay/full holds/no settlement; no runtime/profile/producer opened, Reported is local only");
    if let Some(outbox) = report_gate {
        drop(original);
        hosted_delivery::assert_retired(node, host, &mut cycle, &writer, outbox, stop).await;
        assert_eq!(cycle.failure().unwrap() as *const _ as usize, failure);
        assert_eq!(cycle.result().unwrap() as *const _ as usize, first_result);
    }
    drop(cycle);
    writer.close().await;
}
