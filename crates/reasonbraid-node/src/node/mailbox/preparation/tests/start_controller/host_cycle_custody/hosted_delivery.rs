//! Actual frozen HTTP exchange, retained SQL/commit observation and collection.
use super::*;
use crate::{MailboxHostCycleController, MailboxReportDeliveryProgress};
use std::sync::{atomic::AtomicBool, Mutex};

#[derive(Default)]
pub(crate) struct ReportGate {
    observed: Mutex<Vec<Value>>,
    first: Mutex<Option<Value>>,
    paused: AtomicBool,
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl ReportGate {
    pub(crate) async fn reply(
        &self,
        path: &std::path::Path,
        request: &MailboxWireRequest,
    ) -> Value {
        let crate::MailboxWireOperation::Report { event_id, report } =
            &request.as_parts().operation
        else {
            panic!("only the frozen ordinary report is permitted")
        };
        let reader = Journal::open_readonly(path).await.unwrap();
        let original = reader
            .mailbox_command(report.command_id)
            .await
            .unwrap()
            .unwrap();
        let saved = reader
            .mailbox_report(report.command_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(request.as_parts().node_id, original.claim.context.node_id);
        assert_eq!(saved.event_id, *event_id);
        assert_eq!(saved.report, *report);
        assert_eq!(saved.disposition, crate::MailboxReportDisposition::Ordinary);
        assert!(matches!(
            report.outcome,
            reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
        ));
        let result = {
            let mut first = self.first.lock().unwrap();
            let replayed = first.is_some();
            let receipt = first.get_or_insert_with(|| {
                json!({
                    "kind":"report_accepted","event_id":event_id,"command_id":report.command_id,
                    "channel_version":saved.channel_version,"accepted_lease_epoch":7,
                    "state":"outcome_unknown","accepted_at":server_now(),"replayed":false
                })
            });
            let mut result = receipt.clone();
            result["replayed"] = json!(replayed);
            result
        };
        self.observed
            .lock()
            .unwrap()
            .push(serde_json::to_value(&request.as_parts().operation).unwrap());
        drop(reader);
        if self.paused.load(Ordering::SeqCst) {
            self.started.notify_one();
            self.release.notified().await;
        }
        json!({"channel_version":9,"result":result})
    }
}

pub(super) async fn assert_retired(
    node: &Node,
    host: &crate::MailboxHostAttachment,
    cycle: &mut MailboxHostCycleController,
    writer: &sqlx::SqlitePool,
    outbox: &ReportGate,
    cancel_after_commit: bool,
) {
    let command = host.local_hold().command_id;
    let request = host.original_data().request_id();
    let original_weak = {
        let entries = node.mailbox.entries.lock().unwrap();
        Arc::downgrade(entries.commands.get(&command).unwrap())
    };
    let saved = cycle.result().unwrap().clone();
    let parts = host.original_data().command().as_parts();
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
    assert!(
        cycle.finish().await.unwrap().is_none(),
        "Offline delivery defers"
    );
    assert!(matches!(
        cycle.delivery_result(),
        Some(Ok(MailboxReportDeliveryProgress::Deferred))
    ));
    assert!(cycle.retirement_result().is_none());
    assert!(outbox.observed.lock().unwrap().is_empty());
    *node.state.write().await = NodeState::Schedulable;
    outbox.paused.store(true, Ordering::SeqCst);
    let mut observer = Box::pin(cycle.finish());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=outbox.started.notified()=>{},
            result=&mut observer=>panic!("actual HTTP observation must pause: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert!(cycle.delivery_result().is_none());
    assert!(cycle.retirement_result().is_none());
    sqlx::query("CREATE TRIGGER hosted_receipt_fault BEFORE INSERT ON mailbox_report_acceptances BEGIN SELECT RAISE(ABORT,'controlled hosted receipt failure'); END")
        .execute(writer).await.unwrap();
    outbox.paused.store(false, Ordering::SeqCst);
    outbox.release.notify_one();
    assert!(
        matches!(cycle.finish().await,Err(MailboxHostError::ReportDelivery(error))
        if matches!(**error,crate::MailboxReportDeliveryError::Journal(_)))
    );
    assert_eq!(
        outbox.observed.lock().unwrap().len(),
        1,
        "same retained HTTP future resumed"
    );
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    sqlx::query("DROP TRIGGER hosted_receipt_fault")
        .execute(writer)
        .await
        .unwrap();
    *node.state.write().await = NodeState::Offline;
    assert!(cycle.finish().await.unwrap().is_none());
    assert_eq!(outbox.observed.lock().unwrap().len(), 1);
    sqlx::query("CREATE TRIGGER hosted_retirement_fault BEFORE INSERT ON mailbox_controller_retirements BEGIN SELECT RAISE(ABORT,'controlled hosted retirement failure'); END")
        .execute(writer).await.unwrap();
    *node.state.write().await = NodeState::Schedulable;
    assert!(matches!(
        cycle.finish().await,
        Err(MailboxHostError::Journal(_))
    ));
    let receipt = match cycle.delivery_result().unwrap().unwrap() {
        MailboxReportDeliveryProgress::Recorded(receipt) => receipt.clone(),
        MailboxReportDeliveryProgress::Deferred => panic!("actual acceptance required"),
    };
    assert_eq!(receipt.acceptance.event_id, saved.event_id);
    assert_eq!(receipt.acceptance.command_id, command);
    assert_eq!(receipt.acceptance.accepted_lease_epoch, 7);
    assert_eq!(
        receipt.acceptance.state,
        crate::MailboxReportAcceptanceState::OutcomeUnknown
    );
    assert_eq!(
        serde_json::to_value(receipt.acceptance.accepted_at).unwrap(),
        outbox.first.lock().unwrap().as_ref().unwrap()["accepted_at"]
    );
    assert!(matches!(
        cycle.retirement_result(),
        Some(Err(MailboxHostError::Journal(_)))
    ));
    sqlx::query("DROP TRIGGER hosted_retirement_fault")
        .execute(writer)
        .await
        .unwrap();
    *node.state.write().await = NodeState::Offline;
    let pause =
        cancel_after_commit.then(|| host.pause_controller_retirement_after_commit_for_test());
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(cycle.finish());
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert!(cycle.retirement_result().is_none());
    block.rollback().await.unwrap();
    if let Some((mut arrived, release)) = pause {
        let mut observer = Box::pin(cycle.finish());
        tokio::time::timeout(Duration::from_secs(5),async {
            tokio::select! {
                result=&mut arrived=>result.unwrap(),
                result=&mut observer=>panic!("actual retirement must pause after commit: {result:?}"),
            }
        }).await.unwrap();
        drop(observer);
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM mailbox_controller_retirements WHERE request_id=?",
        )
        .bind(request.to_string())
        .fetch_one(writer)
        .await
        .unwrap();
        assert_eq!(count, 1);
        assert!(original_weak.upgrade().is_some());
        assert!(node
            .mailbox
            .entries
            .lock()
            .unwrap()
            .commands
            .contains_key(&command));
        assert!(cycle.retirement_result().is_none());
        assert!(
            release.send(()).is_ok(),
            "borrowed observer loss retains the original commit future"
        );
    }
    assert_eq!(
        *cycle.finish().await.unwrap().unwrap(),
        crate::MailboxRecorded::New
    );
    let first = cycle.retirement_result().unwrap().unwrap() as *const _ as usize;
    assert!(original_weak.upgrade().is_none());
    assert!(node.pending_mailbox_original(command).is_none());
    assert!(node.pending_mailbox_host(command).await.is_none());
    assert!(node
        .journal()
        .mailbox_controller_claim()
        .await
        .unwrap()
        .is_none());
    let marker: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(writer)
    .await
    .unwrap();
    assert_eq!(marker.0, saved.event_id.to_string());
    assert_eq!(
        cycle.finish().await.unwrap().unwrap() as *const _ as usize,
        first
    );
    assert_eq!(
        cycle.delivery_result().unwrap().unwrap(),
        &MailboxReportDeliveryProgress::Recorded(receipt)
    );
    let again: (String, String) = sqlx::query_as(
        "SELECT event_id,retired_at FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(writer)
    .await
    .unwrap();
    assert_eq!(again, marker);
    {
        let observed = outbox.observed.lock().unwrap();
        assert_eq!(observed.len(), 2);
        assert_eq!(observed[0], observed[1]);
        assert_eq!(
            observed[0]["report"],
            serde_json::to_value(saved.report).unwrap()
        );
    }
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
    let settled: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(writer)
            .await
            .unwrap();
    assert_eq!(settled, 0);
    println!("retained hosted finish witness: actual frozen HTTP canceled observer resumes same request, receipt rollback/Offline deferral/same-id replay, first acceptance, retirement rollback/canceled SQL/postcommit observer loss={cancel_after_commit}, actual weak collection and cached first result/marker/full unknown holds; no producer retry or authority from receipt DATA");
}
