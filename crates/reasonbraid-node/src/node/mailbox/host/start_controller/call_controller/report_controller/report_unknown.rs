//! Actual unknown storage failure, canceled retry and original cleanup control.
use super::*;
use std::time::Duration;

impl MailboxHostReportController {
    pub(in crate::node::mailbox) async fn assert_unknown_retry_for_test(
        &mut self,
        writer: &sqlx::SqlitePool,
    ) -> MailboxSavedReport {
        let host = self.intent.attachment();
        let command = host.local_hold().command_id;
        let parts = host.original_data().command().as_parts();
        let input = parts.input.as_parts();
        let root = self
            .node
            .journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &parts.root.root_message_id,
            )
            .await
            .unwrap()
            .unwrap();
        *self.node.state.write().await = crate::NodeState::Offline;
        sqlx::query("CREATE TRIGGER unknown_controller_fault BEFORE INSERT ON mailbox_outgoing_reports BEGIN SELECT RAISE(ABORT, 'controlled unknown controller storage failure'); END")
            .execute(writer).await.unwrap();
        let error = self.persist().await.unwrap_err();
        assert!(matches!(error, MailboxHostError::Journal(error)
            if matches!(**error, crate::MailboxJournalError::Storage(_))));
        let first_error = error as *const _ as usize;
        assert_eq!(
            self.persist().await.unwrap_err() as *const _ as usize,
            first_error
        );
        sqlx::query("DROP TRIGGER unknown_controller_fault")
            .execute(writer)
            .await
            .unwrap();
        assert_eq!(
            host.local_phase().await,
            crate::MailboxHostLocalPhase::TerminalClaimed
        );
        let original = host.host.context.original.upgrade().unwrap();
        let first = original
            .preparation
            .lock()
            .await
            .host_terminal
            .as_ref()
            .unwrap()
            .clone();
        assert!(!first.is_recorded() && first.is_unknown());
        assert!(self
            .node
            .journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            self.node
                .journal()
                .mailbox_attempt(command)
                .await
                .unwrap()
                .unwrap()
                .status,
            reasonbraid_core::ProviderAttemptState::Dispatched
        );

        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut observer = Box::pin(self.retry());
        assert!(
            tokio::time::timeout(Duration::from_millis(30), &mut observer)
                .await
                .is_err()
        );
        drop(observer);
        assert!(self.result().is_none());
        block.rollback().await.unwrap();
        // The retained writer still holds the original mutex after observer
        // loss. Explicit cleanup must drop it before joining the same root.
        self.finish_root_cleanup().await.unwrap();
        assert!(matches!(
            self.result(),
            Some(Err(MailboxHostError::Closing))
        ));
        assert_eq!(
            host.local_startup_cleanup_phase(),
            crate::MailboxHostStartupCleanupPhase::Joined
        );
        let saved = self.retry().await.unwrap().clone();
        assert!(first.matches_saved(&saved));
        assert!(matches!(
            saved.report.outcome,
            reasonbraid_core::MailboxOutcome::OutcomeUnknown {
                reason: reasonbraid_core::MailboxUnknownReason::CompletionUnavailable
            }
        ));
        assert_eq!(saved.report.usage, None);
        let cached = self.persist().await.unwrap() as *const _ as usize;
        self.finish_root_cleanup().await.unwrap();
        assert_eq!(self.retry().await.unwrap() as *const _ as usize, cached);
        assert_eq!(
            self.node
                .journal()
                .mailbox_local_root(
                    input.tenant_id,
                    input.recipient_role,
                    &parts.root.root_message_id,
                )
                .await
                .unwrap()
                .unwrap(),
            root
        );
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
                .bind(command.to_string())
                .fetch_one(writer)
                .await
                .unwrap();
        assert_eq!(count, 0);
        let attempt = self
            .node
            .journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            attempt.status,
            reasonbraid_core::ProviderAttemptState::OutcomeUnknown
        );
        assert_eq!(attempt.transitions.len(), 3);
        println!("retained unknown report witness: actual original first unknown survives INSERT abort, canceled SQLite retry and explicit pending-report/root cleanup; Offline retry preserves exact event/report/time, unknown usage/full root holds/no settlement, cached result stable after repeated original cleanup; no producer restart or DATA-derived credit");
        saved
    }
}
