//! Normal Node startup entry point, with the actual pinned child and cleanup.
use super::*;
mod terminal;
pub(super) use terminal::ReportOutbox;

pub(super) struct Context {
    pub node: Node,
    pub foreign: Node,
    pub intent: crate::MailboxHostLocalIntent,
    pub profile: String,
    pub fixture: reasonbraid_core::fixture::Fixture,
    pub writer: sqlx::SqlitePool,
    pub checks: Arc<AtomicUsize>,
    pub bindings: Option<(
        crate::PreparedMailboxHostCallSource,
        crate::PreparedMailboxHostCallSource,
    )>,
    pub policy_data: Value,
    pub tls: Option<tls::TlsFixture>,
    pub outbox: Arc<ReportOutbox>,
}
impl Context {
    pub(super) async fn run_system(self) {
        let host = self.intent.attachment();
        assert!(matches!(
            self.foreign
                .start_system_mailbox_host(&self.intent, &self.profile)
                .await,
            Err(MailboxHostError::ForeignOriginal)
        ));
        assert_eq!(
            host.local_startup_phase(),
            crate::MailboxHostStartupPhase::Unclaimed
        );

        let started = self
            .node
            .start_system_mailbox_host(&self.intent, &self.profile)
            .await
            .unwrap();
        assert!(started.startup().attachment().is_same_host(&host));
        assert!(started.startup().monotonic_deadline() <= host.monotonic_deadline());
        assert_eq!(
            started.ready().monotonic_deadline(),
            started.publication().monotonic_deadline()
        );
        started.operator_sources().check_local().await.unwrap();
        crate::node::mailbox::host::assert_execution_data_agreement(
            started.publication(),
            host.run().encoded_payload(),
        )
        .await;
        assert!(matches!(
            self.node
                .start_system_mailbox_host(&self.intent, &self.profile)
                .await,
            Err(MailboxHostError::StartupClaimed)
        ));
        assert!(!self.fixture.join("certificate.pem").exists());
        assert!(std::fs::read_dir(self.fixture.join("credentials"))
            .unwrap()
            .next()
            .is_none());

        host.finish_local_startup_cleanup().await.unwrap();
        crate::node::mailbox::host::assert_execution_native_exit(started.ready(), 1);
        assert_eq!(self.checks.load(Ordering::SeqCst), 2);
    }

    pub(super) async fn run_system_call(self, case: ExecutionCase) {
        let host = self.intent.attachment();
        let mut startup = self
            .node
            .system_mailbox_host_startup_controller(self.intent, &self.profile)
            .unwrap();
        assert!(startup.result().is_none());
        assert_eq!(
            host.local_startup_phase(),
            crate::MailboxHostStartupPhase::Unclaimed
        );

        let block = self.writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        {
            let mut observer = Box::pin(startup.start());
            assert!(
                tokio::time::timeout(Duration::from_millis(20), &mut observer)
                    .await
                    .is_err()
            );
        }
        assert!(startup.result().is_none());
        block.rollback().await.unwrap();
        let started = startup.start().await.unwrap();
        assert!(started.startup().attachment().is_same_host(&host));

        let mut next = startup.next_step_controller().unwrap();
        assert_eq!(
            next.receive().await.unwrap().kind(),
            crate::MailboxHostNextKind::Call
        );
        let maximum = HostBudgetLimits::new(
            reasonbraid_core::BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(10),
                output_tokens: Some(2048),
                wall_clock_seconds: Some(40),
            },
            2 * 1024 * 1024,
            2 * 1024 * 1024,
        )
        .unwrap();
        let mut call = startup.call_controller(maximum).unwrap();
        let ready = call.prepare().await.unwrap();
        assert_eq!(ready.received().data().sequence(), 1);
        assert_eq!(ready.source_inputs().certificate_bytes(), 0);
        assert_eq!(
            ready.source_inputs().monotonic_deadline(),
            ready.consumer().monotonic_deadline()
        );
        ready.consumer().assert_no_dispatch_for_test();
        assert_eq!(startup.intent().retained_call_count().await, 1);

        if case == ExecutionCase::SourceDispatchDenied {
            Box::pin(assert_system_denial_accounting(
                &self.node,
                &self.writer,
                &mut startup,
                &mut call,
            ))
            .await;
        } else {
            call.finish_root_cleanup().await.unwrap();
        }
        call.result()
            .unwrap()
            .unwrap()
            .consumer()
            .assert_stopped_native_jobs_for_test(0);
        crate::node::mailbox::host::assert_execution_native_exit(
            startup.result().unwrap().unwrap().ready(),
            1,
        );
        assert_eq!(
            self.checks.load(Ordering::SeqCst),
            if case == ExecutionCase::SourceDispatchDenied {
                4
            } else {
                3
            }
        );
    }

    pub(super) async fn run(self, case: ExecutionCase) {
        if matches!(
            case,
            ExecutionCase::KnownReportOrderedController
                | ExecutionCase::KnownReportOrderedSourceController
                | ExecutionCase::KnownReportOrderedWorkerController
                | ExecutionCase::KnownReportOrderedReportController
                | ExecutionCase::KnownReportOrderedUnknownController
        ) {
            source::ordered_controller::run(self, case).await;
            return;
        }
        if case.ordered_report() {
            source::ordered::run(self, case).await;
            return;
        }
        if case.known_report() {
            terminal::run(self, case).await;
            return;
        }
        let host = self.intent.attachment();
        let hold = host.local_hold().clone();
        let command = hold.command_id;
        let cut = host.monotonic_deadline();
        assert!(matches!(
            self.foreign
                .start_mailbox_host(&self.intent, &self.profile)
                .await,
            Err(MailboxHostError::ForeignOriginal)
        ));
        assert_eq!(
            host.local_startup_phase(),
            crate::MailboxHostStartupPhase::Unclaimed
        );
        match case {
            ExecutionCase::Publish => {
                let (left, right) = tokio::join!(
                    self.node.start_mailbox_host(&self.intent, &self.profile),
                    self.node.start_mailbox_host(&self.intent, &self.profile)
                );
                assert_ne!(left.is_ok(), right.is_ok());
                let (started, refusal) = if let Ok(started) = left {
                    (started, right.unwrap_err())
                } else {
                    (right.unwrap(), left.unwrap_err())
                };
                assert!(matches!(refusal, MailboxHostError::StartupClaimed));
                assert!(started.startup().attachment().is_same_host(&host));
                assert!(started.startup().monotonic_deadline() <= cut);
                assert_eq!(
                    started.ready().monotonic_deadline(),
                    started.publication().monotonic_deadline()
                );
                assert_eq!(
                    started.ready().local_execution_phase(),
                    crate::MailboxHostExecutionPhase::Published
                );
                started.operator_sources().check_local().await.unwrap();
                started.publication().check_local().await.unwrap();
                crate::node::mailbox::host::assert_execution_data_agreement(
                    started.publication(),
                    host.run().encoded_payload(),
                )
                .await;
                let work: Vec<_> = std::fs::read_dir(self.fixture.join("runtime-attempts"))
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
                    .collect();
                assert_eq!(work.len(), 1);
                assert_eq!(
                    std::fs::read(work[0].join("mailbox-input.json")).unwrap(),
                    host.run().encoded_payload()
                );
                *self.node.state.write().await = NodeState::Offline;
                assert!(matches!(
                    started.publication().check_local().await,
                    Err(MailboxHostError::NotSchedulable)
                ));
                *self.node.state.write().await = NodeState::Schedulable;
                self.node
                    .channel()
                    .install_mailbox_lease_for_test("changed-composed-start-token".into(), 7);
                assert!(
                    started.publication().check_local().await.is_err(),
                    "same-epoch token replacement cannot renew publication"
                );
                let saved = self.node.record_mailbox_host_unknown(&host).await.unwrap();
                assert_eq!(
                    self.node.record_mailbox_host_unknown(&host).await.unwrap(),
                    saved
                );
                assert!(matches!(
                    self.node
                        .start_mailbox_host(&self.intent, &self.profile)
                        .await,
                    Err(MailboxHostError::Closing)
                ));
                host.finish_local_startup_cleanup().await.unwrap();
                crate::node::mailbox::host::assert_execution_native_exit(started.ready(), 1);
                assert_eq!(self.checks.load(Ordering::SeqCst), 2);
            }
            ExecutionCase::RevokeAfterCheck => {
                assert!(matches!(
                    self.node
                        .start_mailbox_host(&self.intent, &self.profile)
                        .await,
                    Err(MailboxHostError::Budget(_))
                ));
                assert_eq!(self.checks.load(Ordering::SeqCst), 2);
                assert!(matches!(
                    self.node
                        .start_mailbox_host(&self.intent, &self.profile)
                        .await,
                    Err(MailboxHostError::StartupClaimed)
                ));
                self.node.record_mailbox_host_unknown(&host).await.unwrap();
                // Cleanup recovers original native jobs without a complete
                // StartedMailboxHost, current policy or another owner.
                host.finish_local_startup_cleanup().await.unwrap();
            }
            ExecutionCase::CancelLocalWait => {
                let block = self.writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
                let mut starting =
                    Box::pin(self.node.start_mailbox_host(&self.intent, &self.profile));
                assert!(
                    tokio::time::timeout(Duration::from_millis(20), &mut starting)
                        .await
                        .is_err()
                );
                assert_eq!(
                    host.local_startup_phase(),
                    crate::MailboxHostStartupPhase::Claimed
                );
                let original = self.node.pending_mailbox_original(command).unwrap();
                assert!(original.original.preparation.try_lock().is_err(),
                    "the actual startup must retain the original preparation mutex through its SQL wait");
                let mut terminal = Box::pin(self.node.record_mailbox_host_unknown(&host));
                assert!(
                    tokio::time::timeout(Duration::from_millis(20), &mut terminal)
                        .await
                        .is_err()
                );
                assert_eq!(
                    host.local_phase().await,
                    crate::MailboxHostLocalPhase::IntentRecorded,
                    "terminal cannot claim while the start owns the original mutex"
                );
                drop(starting);
                // Cancellation does not promise immediate SQLite worker release.
                // Terminal history/hold checks may still need that connection.
                block.rollback().await.unwrap();
                let saved = tokio::time::timeout(Duration::from_secs(5), terminal)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    host.local_phase().await,
                    crate::MailboxHostLocalPhase::TerminalRecorded
                );
                assert_eq!(
                    self.node.record_mailbox_host_unknown(&host).await.unwrap(),
                    saved
                );
                assert!(matches!(
                    self.node
                        .start_mailbox_host(&self.intent, &self.profile)
                        .await,
                    Err(MailboxHostError::Closing)
                ));
                assert_eq!(
                    std::fs::read_dir(self.fixture.join("runtime-attempts"))
                        .unwrap()
                        .count(),
                    0
                );
                assert_eq!(self.checks.load(Ordering::SeqCst), 1);
                host.finish_local_startup_cleanup().await.unwrap();
            }
            _ => panic!("selected composed-start case required"),
        }
        assert_eq!(
            host.local_startup_cleanup_phase(),
            crate::MailboxHostStartupCleanupPhase::Joined
        );
        assert_eq!(host.monotonic_deadline(), cut);
        assert_eq!(
            self.node
                .journal()
                .mailbox_local_hold(command)
                .await
                .unwrap()
                .unwrap(),
            hold
        );
        assert_eq!(
            self.node
                .journal()
                .mailbox_attempt(command)
                .await
                .unwrap()
                .unwrap()
                .status,
            ProviderAttemptState::OutcomeUnknown
        );
        println!("mailbox composed Node start witness: case={case:?}, same original mutex/intent/full hold/cut, actual startup/operator/Ready/Execute handoff, foreign/repeat/terminal refusal and original cleanup; no VM acceptance, source/provider use, completion or accounting proof");
    }
}

async fn assert_system_denial_accounting(
    node: &Node,
    writer: &sqlx::SqlitePool,
    startup: &mut crate::MailboxHostStartupController<crate::PreparedSystemMailboxHostStartup>,
    call: &mut crate::MailboxHostCallController,
) {
    let host = startup.host();
    let hold = host.local_hold().clone();
    let command = hold.command_id;
    let failure = call.dispatch_and_complete_source().await.unwrap_err();
    assert!(
        matches!(failure, MailboxHostError::SourceDispatchFailed(first)
        if matches!(first.as_ref(), MailboxHostError::SourceDispatchRefused))
    );
    let first = failure as *const _ as usize;
    assert_eq!(
        call.dispatch_and_complete_source().await.unwrap_err() as *const _ as usize,
        first
    );

    let consumer = call.result().unwrap().unwrap().consumer();
    consumer.assert_no_dispatch_for_test();
    assert!(consumer.source_completion_usage_data().is_none());
    assert!(consumer.worker_completion_answer_data().is_none());

    let mut known = startup.known_report_controller(&[call]).unwrap();
    assert!(matches!(
        known.persist().await,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    assert!(node
        .journal()
        .mailbox_report(command)
        .await
        .unwrap()
        .is_none());

    assert!(matches!(call.finish_root_cleanup().await,
        Err(MailboxHostError::Source(error)) if error.kind() == std::io::ErrorKind::PermissionDenied));
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    let mut report = startup.unknown_report_controller();
    let saved = report.persist().await.unwrap().clone();
    assert_eq!(report.retry().await.unwrap(), &saved);
    assert!(matches!(
        saved.report.outcome,
        reasonbraid_core::MailboxOutcome::OutcomeUnknown {
            reason: reasonbraid_core::MailboxUnknownReason::CompletionUnavailable
        }
    ));
    assert_eq!(saved.report.usage, None);
    assert_eq!(
        node.journal().mailbox_report(command).await.unwrap(),
        Some(saved)
    );
    assert_eq!(
        node.journal().mailbox_local_hold(command).await.unwrap(),
        Some(hold)
    );
    let calls: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_host_call_holds WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(writer)
            .await
            .unwrap();
    let settlements: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(writer)
            .await
            .unwrap();
    assert_eq!((calls, settlements), (1, 0));
}
