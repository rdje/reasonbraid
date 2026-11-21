//! Actual SQLite fault/cancellation proof, called only by the Native fixture.
use super::*;
use std::time::Duration;

impl MailboxHostReportController {
    pub(in crate::node::mailbox) async fn assert_storage_retry_for_test(
        &mut self,
        host: &crate::MailboxHostAttachment,
        writer: &sqlx::SqlitePool,
    ) -> MailboxSavedReport {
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
        sqlx::query("CREATE TRIGGER controller_settlement_fault BEFORE INSERT ON mailbox_local_settlements BEGIN SELECT RAISE(ABORT, 'controlled report controller storage failure'); END")
            .execute(writer).await.unwrap();
        let error = self.persist().await.unwrap_err();
        assert!(matches!(error, MailboxHostError::Journal(error)
            if matches!(**error, crate::MailboxJournalError::Storage(_))));
        let first_error = error as *const _ as usize;
        assert_eq!(
            self.persist().await.unwrap_err() as *const _ as usize,
            first_error
        );
        assert_eq!(
            self.result().unwrap().unwrap_err() as *const _ as usize,
            first_error
        );
        sqlx::query("DROP TRIGGER controller_settlement_fault")
            .execute(writer)
            .await
            .unwrap();
        assert_eq!(
            host.local_startup_cleanup_phase(),
            crate::MailboxHostStartupCleanupPhase::Joined
        );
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
        assert!(!first.is_recorded() && !first.is_unknown());
        assert!(self
            .node
            .journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .is_none());
        let attempt = self
            .node
            .journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            attempt.status,
            reasonbraid_core::ProviderAttemptState::Dispatched
        );
        assert_eq!(attempt.transitions.len(), 2);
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

        *self.node.state.write().await = crate::NodeState::Offline;
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut observer = Box::pin(self.retry());
        assert!(
            tokio::time::timeout(Duration::from_millis(30), &mut observer)
                .await
                .is_err()
        );
        drop(observer);
        assert!(self.result().is_none());
        assert_eq!(
            host.local_phase().await,
            crate::MailboxHostLocalPhase::TerminalClaimed
        );
        block.rollback().await.unwrap();
        // Retry while pending observes that very future; it does not create a
        // second writer or reset the first choice after lost observation.
        let saved = self.retry().await.unwrap().clone();
        assert!(first.matches_saved(&saved));
        let first_success = self.persist().await.unwrap() as *const _ as usize;
        assert_eq!(
            self.retry().await.unwrap() as *const _ as usize,
            first_success
        );
        assert_eq!(
            self.result().unwrap().unwrap() as *const _ as usize,
            first_success
        );
        assert_eq!(
            self.node.record_mailbox_host_unknown(host).await.unwrap(),
            saved
        );
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
                .bind(command.to_string())
                .fetch_one(writer)
                .await
                .unwrap();
        assert_eq!(count, 1);
        println!("retained report controller witness: actual known first event/report/time precedes storage abort; rollback preserves original root and Dispatched attempt; failed attempt identity until explicit retry; canceled SQLite-blocked retry resumes same writer Offline, exact first choice/once settlement/cached success and original unknown-entry replay; no producer restart");
        saved
    }
}
