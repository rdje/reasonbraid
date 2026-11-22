//! Actual strict report exchange with real canceled observation/receipt rollback.
use super::*;

impl ReportOutbox {
    pub(crate) async fn accept_for_retirement(
        &self,
        node: &Node,
        writer: &sqlx::SqlitePool,
        saved: &crate::MailboxSavedReport,
        unknown: bool,
    ) -> crate::MailboxReportDeliveryReceipt {
        let command = saved.report.command_id;
        *node.state.write().await = NodeState::Schedulable;
        self.paused.store(true, Ordering::SeqCst);
        let alias = node.clone();
        let pending = tokio::spawn(async move { alias.deliver_mailbox_report(command).await });
        tokio::time::timeout(Duration::from_secs(5), self.started.notified())
            .await
            .unwrap();
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        self.paused.store(false, Ordering::SeqCst);
        self.release.notify_one();
        assert!(node
            .journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .is_none());
        sqlx::query("CREATE TRIGGER native_retirement_receipt_fault BEFORE INSERT ON mailbox_report_acceptances BEGIN SELECT RAISE(ABORT,'controlled Native retirement receipt failure'); END")
            .execute(writer).await.unwrap();
        assert!(matches!(
            node.deliver_mailbox_report(command).await,
            Err(MailboxReportDeliveryError::Journal(_))
        ));
        assert!(node
            .journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .is_none());
        sqlx::query("DROP TRIGGER native_retirement_receipt_fault")
            .execute(writer)
            .await
            .unwrap();
        *node.state.write().await = NodeState::Offline;
        let deferred = node
            .deliver_pending_mailbox_reports(None, 16)
            .await
            .unwrap();
        assert!(deferred.recorded.is_empty());
        assert_eq!(deferred.deferred, vec![command]);
        *node.state.write().await = NodeState::Schedulable;
        let delivered = node
            .deliver_pending_mailbox_reports(None, 16)
            .await
            .unwrap();
        assert_eq!(delivered.recorded.len(), 1);
        assert!(delivered.deferred.is_empty());
        assert_eq!(delivered.next_after, None);
        let receipt = delivered.recorded.into_iter().next().unwrap();
        assert_eq!(receipt.acceptance.event_id, saved.event_id);
        assert_eq!(receipt.acceptance.command_id, command);
        assert_eq!(receipt.acceptance.accepted_lease_epoch, 7);
        assert_eq!(
            receipt.acceptance.state,
            if unknown {
                MailboxReportAcceptanceState::OutcomeUnknown
            } else {
                MailboxReportAcceptanceState::Answered
            }
        );
        assert_eq!(
            serde_json::to_value(receipt.acceptance.accepted_at).unwrap(),
            self.first.lock().unwrap().as_ref().unwrap()["accepted_at"]
        );
        *node.state.write().await = NodeState::Offline;
        assert_eq!(
            node.deliver_mailbox_report(command).await.unwrap(),
            MailboxReportDeliveryProgress::Recorded(receipt.clone())
        );
        let observed = self.observed.lock().unwrap();
        assert_eq!(observed.len(), 3);
        assert!(observed.iter().all(|item| item == &observed[0]));
        assert_eq!(
            observed[0]["report"],
            serde_json::to_value(&saved.report).unwrap()
        );
        receipt
    }
}
