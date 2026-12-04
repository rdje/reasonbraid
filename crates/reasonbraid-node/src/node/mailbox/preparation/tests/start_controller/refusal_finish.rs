//! Actual strict report HTTP, durable receipt and joined/closed owner retirement.
use super::*;
use crate::{MailboxCycleController, MailboxReportDeliveryProgress};
use std::sync::{atomic::AtomicBool, Mutex};

pub(super) struct ReportGate {
    unknown: bool,
    observed: Mutex<Vec<Value>>,
    first: Mutex<Option<Value>>,
    paused: AtomicBool,
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl ReportGate {
    pub(super) fn new(unknown: bool) -> Self {
        Self {
            unknown,
            observed: Mutex::new(Vec::new()),
            first: Mutex::new(None),
            paused: AtomicBool::new(false),
            started: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
        }
    }
    pub(super) async fn reply(
        &self,
        path: &std::path::Path,
        request: &MailboxWireRequest,
    ) -> Value {
        let crate::MailboxWireOperation::Report { event_id, report } =
            &request.as_parts().operation
        else {
            panic!("only original frozen report permitted")
        };
        assert_eq!(request.as_parts().fencing_token, TOKEN);
        assert_eq!(request.as_parts().lease_epoch, 7);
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
        if self.unknown {
            assert!(matches!(
                report.outcome,
                reasonbraid_core::MailboxOutcome::OutcomeUnknown { .. }
            ));
        } else {
            assert!(matches!(
                report.outcome,
                reasonbraid_core::MailboxOutcome::KnownFailure {
                    reason: reasonbraid_core::MailboxFailureReason::LocalAdmissionRefused
                }
            ));
        }
        let result = {
            let mut first = self.first.lock().unwrap();
            let replayed = first.is_some();
            let receipt = first.get_or_insert_with(|| {
                json!({
                    "kind":"report_accepted", "event_id":event_id,
                    "command_id":report.command_id, "channel_version":saved.channel_version,
                    "accepted_lease_epoch":7,
                    "state":if self.unknown {"outcome_unknown"} else {"closed_no_reply"},
                    "accepted_at":server_now(), "replayed":false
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
    cycle: &mut MailboxCycleController,
    writer: &sqlx::SqlitePool,
    outbox: &ReportGate,
) {
    let saved = cycle.result().unwrap().clone();
    let command = cycle.command_id();
    let request = cycle.request_id();
    let first_report = cycle.result().unwrap() as *const _ as usize;
    let first_cause = cycle.setup_failure().unwrap() as *const _ as usize;
    let weak = {
        let actual = node.pending_mailbox_original(command).unwrap();
        Arc::downgrade(&actual.original)
    };
    let source = node
        .journal()
        .mailbox_command(command)
        .await
        .unwrap()
        .unwrap();
    let parts = source.command.as_parts();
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
    assert!(cycle.finish().await.unwrap().is_none());
    assert!(matches!(
        cycle.delivery_result(),
        Some(Ok(MailboxReportDeliveryProgress::Deferred))
    ));
    assert!(cycle.retirement_result().is_none());
    *node.state.write().await = NodeState::Schedulable;
    outbox.paused.store(true, Ordering::SeqCst);
    let mut observer = Box::pin(cycle.finish());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _=outbox.started.notified()=>{},
            result=&mut observer=>panic!("original HTTP must pause: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert!(cycle.delivery_result().is_none());
    sqlx::query("CREATE TRIGGER refusal_receipt_fault BEFORE INSERT ON mailbox_report_acceptances BEGIN SELECT RAISE(ABORT,'controlled refusal receipt fault'); END").execute(writer).await.unwrap();
    outbox.paused.store(false, Ordering::SeqCst);
    outbox.release.notify_one();
    assert!(
        matches!(cycle.finish().await,Err(MailboxHostError::ReportDelivery(error)) if matches!(**error,crate::MailboxReportDeliveryError::Journal(_)))
    );
    assert_eq!(outbox.observed.lock().unwrap().len(), 1);
    assert!(node
        .journal()
        .mailbox_report_acceptance(command)
        .await
        .unwrap()
        .is_none());
    sqlx::query("DROP TRIGGER refusal_receipt_fault")
        .execute(writer)
        .await
        .unwrap();
    *node.state.write().await = NodeState::Offline;
    assert!(cycle.finish().await.unwrap().is_none());
    assert_eq!(outbox.observed.lock().unwrap().len(), 1);
    sqlx::query("CREATE TRIGGER refusal_retirement_fault BEFORE INSERT ON mailbox_controller_retirements BEGIN SELECT RAISE(ABORT,'controlled refusal retirement fault'); END").execute(writer).await.unwrap();
    *node.state.write().await = NodeState::Schedulable;
    assert!(matches!(
        cycle.finish().await,
        Err(MailboxHostError::Journal(_))
    ));
    let receipt = match cycle.delivery_result().unwrap().unwrap() {
        MailboxReportDeliveryProgress::Recorded(receipt) => receipt.clone(),
        _ => panic!("actual receipt required"),
    };
    assert_eq!(receipt.acceptance.event_id, saved.event_id);
    assert_eq!(receipt.acceptance.accepted_lease_epoch, 7);
    assert_eq!(
        receipt.acceptance.state,
        if outbox.unknown {
            crate::MailboxReportAcceptanceState::OutcomeUnknown
        } else {
            crate::MailboxReportAcceptanceState::ClosedNoReply
        }
    );
    assert_eq!(
        serde_json::to_value(receipt.acceptance.accepted_at).unwrap(),
        outbox.first.lock().unwrap().as_ref().unwrap()["accepted_at"]
    );
    sqlx::query("DROP TRIGGER refusal_retirement_fault")
        .execute(writer)
        .await
        .unwrap();
    *node.state.write().await = NodeState::Offline;
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut observer = Box::pin(cycle.finish());
    assert!(
        tokio::time::timeout(Duration::from_millis(30), &mut observer)
            .await
            .is_err()
    );
    drop(observer);
    assert!(cycle.retirement_result().is_none());
    cycle.close_finishing_observers();
    assert!(matches!(
        cycle.retirement_result(),
        Some(Err(MailboxHostError::Closing))
    ));
    block.rollback().await.unwrap();
    let (mut arrived, release) = {
        let actual = node.pending_mailbox_original(command).unwrap();
        actual.original.pause_controller_retirement_for_test()
    };
    let mut observer = Box::pin(cycle.finish());
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            result=&mut arrived=>result.unwrap(),
            result=&mut observer=>panic!("native retirement must pause after commit: {result:?}"),
        }
    })
    .await
    .unwrap();
    drop(observer);
    assert!(cycle.retirement_result().is_none());
    assert!(weak.upgrade().is_some());
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mailbox_controller_retirements WHERE request_id=?",
    )
    .bind(request.to_string())
    .fetch_one(writer)
    .await
    .unwrap();
    assert_eq!(count, 1);
    assert!(
        release.send(()).is_ok(),
        "borrowed observer loss preserves original native commit future"
    );
    assert_eq!(
        *cycle.finish().await.unwrap().unwrap(),
        crate::MailboxRecorded::New
    );
    let first = cycle.retirement_result().unwrap().unwrap() as *const _ as usize;
    assert!(
        weak.upgrade().is_none(),
        "completed actual closure/setup aliases must be released while cycle stays alive"
    );
    assert!(cycle.closed_original().is_none() && cycle.refusal_host().is_none());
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
    cycle.close_finishing_observers();
    assert_eq!(
        cycle.finish().await.unwrap().unwrap() as *const _ as usize,
        first
    );
    assert_eq!(
        cycle.progress().await.unwrap() as *const _ as usize,
        first_report
    );
    assert_eq!(
        cycle.setup_failure().unwrap() as *const _ as usize,
        first_cause
    );
    assert_eq!(cycle.result().unwrap(), &saved);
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
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mailbox_local_settlements WHERE command_id=?")
            .bind(command.to_string())
            .fetch_one(writer)
            .await
            .unwrap();
    assert_eq!(count, if outbox.unknown { 0 } else { 1 });
    println!("retained refusal finish witness: strict same-event HTTP observer resumes once, receipt rollback/Offline deferral/first acceptance, retirement rollback/canceled SQL/explicit finishing stop/retained postcommit observer, actual closed-host registry eviction and weak collection while cycle alive, exact cached report/cause/marker/result and zero-once or full unknown holds");
}
