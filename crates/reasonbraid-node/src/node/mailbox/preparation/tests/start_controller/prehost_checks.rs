//! Actual Original/SQL preparation custody; no guest producer is started.
use super::*;

pub(super) async fn assert_setup(
    node: &Node,
    original: crate::RetainedMailboxOriginal,
    fixture: &reasonbraid_core::fixture::Fixture,
    policy: &str,
    profile: &str,
    stop: bool,
    replace: bool,
) {
    use std::os::unix::fs::PermissionsExt;
    let file = fixture.join("prehost-settings.json");
    let bytes = serde_json::to_vec(&json!({"version":1,"policy":policy,
        "startup_profile":profile,"max_calls":2,"call_maximum":{"calls":1,
        "input_tokens":1,"output_tokens":1,"wall_clock_seconds":1,
        "request_bytes":1024,"response_bytes":1024}}))
    .unwrap();
    std::fs::write(&file, &bytes).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let relative = file
        .strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap();
    let command = original.command_id();
    let request = original.request_id();
    let weak = Arc::downgrade(&original.original);
    let foreign = open(
        &fixture.join("foreign.db"),
        "http://127.0.0.1:1",
        node.node_id().parse().unwrap(),
    )
    .await;
    let alias = node.pending_mailbox_original(command).unwrap();
    let settings = crate::MailboxWorkerConfig::hold_file(relative).unwrap();
    let error = foreign
        .mailbox_cycle_controller(alias, settings)
        .unwrap_err();
    assert!(matches!(error.error(), MailboxHostError::ForeignOriginal));
    let (_, alias, settings) = error.into_parts();
    assert!(Arc::ptr_eq(&alias.original, &original.original));
    settings.check_source().unwrap();
    drop(alias);
    drop(settings);
    drop(foreign);

    let mut cycle = node
        .mailbox_cycle_controller(
            original,
            crate::MailboxWorkerConfig::hold_file(relative).unwrap(),
        )
        .unwrap();
    assert_eq!(cycle.phase(), crate::MailboxCyclePhase::Preparing);
    assert_eq!(cycle.command_id(), command);
    assert_eq!(cycle.request_id(), request);
    assert!(cycle.hosted().is_none() && cycle.setup_failure().is_none());
    let alias = node.pending_mailbox_original(command).unwrap();
    let error = node
        .mailbox_cycle_controller(
            alias,
            crate::MailboxWorkerConfig::hold_file(relative).unwrap(),
        )
        .unwrap_err();
    assert!(matches!(
        error.error(),
        MailboxHostError::CycleControllerClaimed
    ));
    let (_, alias, settings) = error.into_parts();
    assert!(alias.is_retained_by(node));
    settings.check_source().unwrap();
    drop(alias);
    drop(settings);
    let writer = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(fixture.join("node.db"))
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(cycle.prepare());
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert_eq!(cycle.phase(), crate::MailboxCyclePhase::Preparing);
    assert!(cycle.setup_failure().is_none());
    if replace {
        let replacement = fixture.join("replacement-settings.json");
        std::fs::write(&replacement, &bytes).unwrap();
        std::fs::set_permissions(&replacement, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::rename(replacement, &file).unwrap();
    }
    if stop {
        assert!(cycle.stop_preparation());
        assert!(!cycle.stop_preparation());
    }
    block.rollback().await.unwrap();
    if stop || replace {
        let first = cycle.prepare().await.unwrap_err() as *const _ as usize;
        if stop {
            assert!(matches!(
                cycle.setup_failure(),
                Some(MailboxHostError::Closing)
            ));
        } else {
            assert!(matches!(
                cycle.setup_failure(),
                Some(MailboxHostError::Source(_))
            ));
        }
        assert_eq!(cycle.phase(), crate::MailboxCyclePhase::Refused);
        assert!(cycle.hosted().is_none());
        assert!(!cycle.stop_preparation());
        assert_eq!(
            cycle.prepare().await.unwrap_err() as *const _ as usize,
            first
        );
        assert!(node.pending_mailbox_host(command).await.is_none());
        let actual = node.pending_mailbox_original(command).unwrap();
        let closed = node
            .close_mailbox_original_before_dispatch(
                &actual,
                MailboxBeforeDispatchReason::LocalAdmissionRefused,
            )
            .await
            .unwrap();
        assert!(matches!(
            closed.saved_report().report.outcome,
            reasonbraid_core::MailboxOutcome::KnownFailure { .. }
        ));
        assert_eq!(
            closed.saved_report().report.usage.as_ref().unwrap().calls,
            Some(0)
        );
        assert_eq!(
            cycle.prepare().await.unwrap_err() as *const _ as usize,
            first
        );
        assert!(
            weak.upgrade().is_some(),
            "refused setup retains actual input for guarded closure"
        );
    } else {
        let hosted = cycle.prepare().await.unwrap();
        assert_eq!(hosted.phase(), crate::MailboxHostCyclePhase::Startup);
        assert_eq!(hosted.call_count(), 0);
        assert!(hosted.result().is_none());
        let host = hosted.host();
        let hold = host.local_hold().clone();
        let cut = host.monotonic_deadline();
        assert_eq!(
            host.local_startup_phase(),
            crate::MailboxHostStartupPhase::Unclaimed
        );
        hosted.finish_root_cleanup().await.unwrap();
        assert_eq!(
            host.local_startup_cleanup_phase(),
            crate::MailboxHostStartupCleanupPhase::Joined
        );
        hosted.assert_late_startup_refused_for_test(profile).await;
        let saved = hosted.progress().await.unwrap().clone();
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
        ));
        assert_eq!(saved.report.usage, None);
        // Controlled acceptance DATA isolates setup alias release; strict actual
        // HTTP/receipt composition belongs the separately passing finish control.
        node.journal()
            .record_mailbox_report_acceptance(
                &crate::MailboxReportAcceptance {
                    event_id: saved.event_id,
                    command_id: command,
                    channel_version: 9,
                    accepted_lease_epoch: 7,
                    state: crate::MailboxReportAcceptanceState::OutcomeUnknown,
                    accepted_at: server_now().into(),
                },
                server_now().into(),
            )
            .await
            .unwrap();
        assert_eq!(
            node.retire_mailbox_controller(&host).await.unwrap(),
            crate::MailboxRecorded::New
        );
        assert!(
            weak.upgrade().is_none(),
            "hosted handoff releases setup Original alias before retirement"
        );
        assert_eq!(cycle.phase(), crate::MailboxCyclePhase::Hosted);
        assert!(cycle.setup_failure().is_none());
        assert!(!cycle.stop_preparation());
        assert!(cycle.prepare().await.unwrap().host().is_same_host(&host));
        assert_eq!(host.local_hold(), &hold);
        assert_eq!(host.monotonic_deadline(), cut);
    }
    assert!(!fixture.join("missing-startup.json").exists());
    println!("retained prehost witness: stop={stop}, equal-byte source replacement={replace}, actual Original/once constructor with rejected input recovery, canceled SQL setup remains same future/attempt/CheckStart, first refusal/actual owner or hosted handoff with setup alias released; setup starts no producer and stop is no unused proof");
    drop(cycle);
    writer.close().await;
}
