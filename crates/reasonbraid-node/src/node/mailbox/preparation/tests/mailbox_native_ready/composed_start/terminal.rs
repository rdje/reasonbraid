//! Actual composed startup/completion/outbox controls; the service is loopback.
use super::*;
mod retirement_outbox;
use crate::{
    MailboxReportAcceptanceState, MailboxReportDeliveryError, MailboxReportDeliveryProgress,
    MailboxReportDisposition,
};
use reasonbraid_core::MailboxOutcome;
use std::sync::{atomic::AtomicBool, Mutex};

#[derive(Default)]
pub(crate) struct ReportOutbox {
    observed: Mutex<Vec<Value>>,
    first: Mutex<Option<Value>>,
    paused: AtomicBool,
    started: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
impl ReportOutbox {
    pub(crate) async fn reply(&self, reader: &Journal, request: &MailboxWireRequest) -> Value {
        let (event, report, disposition) = match &request.as_parts().operation {
            MailboxWireOperation::Report { event_id, report } => {
                (*event_id, report, MailboxReportDisposition::Ordinary)
            }
            MailboxWireOperation::ReportUncertain { event_id, report } => (
                *event_id,
                report,
                MailboxReportDisposition::CompletionUncertain,
            ),
            _ => panic!("fixed report required"),
        };
        let original = reader
            .mailbox_command(report.command_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            request.as_parts().node_id,
            original.claim.context.node_id.to_string()
        );
        let saved = reader
            .mailbox_report(report.command_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.event_id, event);
        assert_eq!(saved.report, *report);
        assert_eq!(saved.disposition, disposition);
        let result = {
            let mut first = self.first.lock().unwrap();
            let replayed = first.is_some();
            let receipt = first.get_or_insert_with(|| {
                json!({
                    "kind":"report_accepted","event_id":event,"command_id":report.command_id,
                    "channel_version":saved.channel_version,"accepted_lease_epoch":7,
                    "state":if matches!(report.outcome, MailboxOutcome::OutcomeUnknown { .. }) {
                        "outcome_unknown"
                    } else { "answered" },
                    "accepted_at":server_now(),"replayed":false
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
        if self.paused.load(Ordering::SeqCst) {
            self.started.notify_one();
            self.release.notified().await;
        }
        json!({"channel_version":9,"result":result})
    }
}

#[tokio::test]
#[ignore = "optimized Rust/pinned assets/RAM; actual composed Node startup, completion, cleanup and report delivery"]
async fn original_mailbox_node_controller_delivers_its_frozen_original_report() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::KnownReport,
        ExecutionCase::KnownReportPriorUnknown,
    ] {
        run_case_with_start(&assets, &artifacts, false, Some(case), true).await;
    }
}

pub(super) async fn run(mut control: Context, case: ExecutionCase) {
    let host = control.intent.attachment();
    let hold = host.local_hold().clone();
    let command = hold.command_id;
    let cut = host.monotonic_deadline();
    assert!(matches!(
        control
            .foreign
            .start_mailbox_host(&control.intent, &control.profile)
            .await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    let mut startup_controller = control
        .node
        .mailbox_host_startup_controller(control.intent, &control.profile)
        .unwrap();
    assert!(startup_controller.result().is_none());
    let first = startup_controller.start().await.unwrap() as *const _ as usize;
    assert!(matches!(
        control
            .node
            .start_mailbox_host(startup_controller.intent(), &control.profile)
            .await,
        Err(MailboxHostError::StartupClaimed)
    ));
    let started = startup_controller.start().await.unwrap();
    assert_eq!(started as *const _ as usize, first);
    assert!(started.startup().attachment().is_same_host(&host));
    let expected = host.run().encoded_payload().to_vec();
    let policy_path = control.fixture.join("policy.json");
    let (binding, foreign_binding) = control.bindings.take().unwrap();
    let (call, request) = receive_request(
        started.ready(),
        started.operator_sources(),
        &control.writer,
        &policy_path,
        &control.policy_data,
        &expected,
        false,
    )
    .await;
    let raw = std::fs::read(
        reasonbraid_core::repository_root()
            .unwrap()
            .join(call.data().work())
            .join("request.json"),
    )
    .unwrap();
    assert_eq!(raw.len(), request.request_bytes());
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(&raw)),
        call.data().request_sha256()
    );
    control.tls.as_ref().unwrap().expect_request(&raw);
    let observer = source::run(
        &request,
        &binding,
        &foreign_binding,
        &control.writer,
        case,
        &mut source::Context {
            cleanup_host: Some(&host),
            writer: &control.writer,
            node: &control.node,
            foreign: &control.foreign,
            policy_path: &policy_path,
            policy_data: &control.policy_data,
            tls: control.tls.as_mut(),
            input_probe: None,
        },
    )
    .await;
    assert_eq!(
        host.local_startup_cleanup_phase(),
        crate::MailboxHostStartupCleanupPhase::Joined
    );
    source::assert_root_closed(&observer, case, None, control.tls.as_ref()).await;
    crate::node::mailbox::host::assert_execution_native_exit(started.ready(), 0);
    let saved = control
        .node
        .journal()
        .mailbox_report(command)
        .await
        .unwrap()
        .unwrap();
    let original = host.original_data().command().as_parts();
    let input = original.input.as_parts();
    let root = control
        .node
        .journal()
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &original.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    let attempt = control
        .node
        .journal()
        .mailbox_attempt(command)
        .await
        .unwrap()
        .unwrap();
    let live = control
        .node
        .inspect_mailbox_original(command)
        .await
        .unwrap()
        .live;
    assert_eq!(saved.disposition, MailboxReportDisposition::Ordinary);
    if case == ExecutionCase::KnownReport {
        let MailboxOutcome::Answer { body } = &saved.report.outcome else {
            panic!("full original answer required")
        };
        assert_eq!(body.as_str().len(), 65536);
        assert_eq!(root.charged.calls, 1);
        assert_eq!(root.slots, 0);
        // Cancel an actual exchange only after the loopback service has checked
        // the real frozen original. Original native owners are already joined.
        control.outbox.paused.store(true, Ordering::SeqCst);
        let alias = control.node.clone();
        let pending = tokio::spawn(async move { alias.deliver_mailbox_report(command).await });
        tokio::time::timeout(Duration::from_secs(5), control.outbox.started.notified())
            .await
            .unwrap();
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        control.outbox.paused.store(false, Ordering::SeqCst);
        control.outbox.release.notify_one();
        assert!(control
            .node
            .journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .is_none());
        sqlx::query("CREATE TRIGGER controller_receipt_fault BEFORE INSERT ON mailbox_report_acceptances BEGIN SELECT RAISE(ABORT,'controlled controller receipt fault'); END")
            .execute(&control.writer).await.unwrap();
        assert!(matches!(
            control.node.deliver_mailbox_report(command).await,
            Err(MailboxReportDeliveryError::Journal(_))
        ));
        assert!(control
            .node
            .journal()
            .mailbox_report_acceptance(command)
            .await
            .unwrap()
            .is_none());
        sqlx::query("DROP TRIGGER controller_receipt_fault")
            .execute(&control.writer)
            .await
            .unwrap();
    } else {
        assert!(matches!(
            saved.report.outcome,
            MailboxOutcome::OutcomeUnknown { .. }
        ));
        assert_eq!(saved.report.usage, None);
        assert_eq!(root.charged.calls, 0);
        assert_eq!(root.held, hold.held);
        assert_eq!(root.slots, 1);
    }
    *control.node.state.write().await = NodeState::Offline;
    let deferred = control
        .node
        .deliver_pending_mailbox_reports(None, 16)
        .await
        .unwrap();
    assert!(deferred.recorded.is_empty());
    assert_eq!(deferred.deferred, vec![command]);
    *control.node.state.write().await = NodeState::Schedulable;
    let delivered = control
        .node
        .deliver_pending_mailbox_reports(None, 16)
        .await
        .unwrap();
    assert_eq!(delivered.recorded.len(), 1);
    assert!(delivered.deferred.is_empty());
    assert_eq!(delivered.next_after, None);
    let receipt = &delivered.recorded[0];
    assert_eq!(receipt.acceptance.event_id, saved.event_id);
    assert_eq!(receipt.acceptance.command_id, command);
    assert_eq!(receipt.acceptance.accepted_lease_epoch, 7);
    assert_eq!(
        receipt.acceptance.state,
        if case == ExecutionCase::KnownReport {
            MailboxReportAcceptanceState::Answered
        } else {
            MailboxReportAcceptanceState::OutcomeUnknown
        }
    );
    assert_eq!(
        serde_json::to_value(receipt.acceptance.accepted_at).unwrap(),
        control.outbox.first.lock().unwrap().as_ref().unwrap()["accepted_at"]
    );
    *control.node.state.write().await = NodeState::Offline;
    assert_eq!(
        control.node.deliver_mailbox_report(command).await.unwrap(),
        MailboxReportDeliveryProgress::Recorded(receipt.clone())
    );
    {
        let observed = control.outbox.observed.lock().unwrap();
        assert_eq!(
            observed.len(),
            if case == ExecutionCase::KnownReport {
                3
            } else {
                1
            }
        );
        assert!(observed.iter().all(|item| item == &observed[0]));
        assert_eq!(
            observed[0]["report"],
            serde_json::to_value(&saved.report).unwrap()
        );
    }
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_report(command)
            .await
            .unwrap()
            .unwrap(),
        saved
    );
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_attempt(command)
            .await
            .unwrap()
            .unwrap(),
        attempt
    );
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_local_hold(command)
            .await
            .unwrap()
            .unwrap(),
        hold
    );
    assert_eq!(
        control
            .node
            .journal()
            .mailbox_local_root(
                input.tenant_id,
                input.recipient_role,
                &original.root.root_message_id
            )
            .await
            .unwrap()
            .unwrap(),
        root
    );
    assert_eq!(
        control
            .node
            .inspect_mailbox_original(command)
            .await
            .unwrap()
            .live,
        live
    );
    assert_eq!(host.monotonic_deadline(), cut);
    let empty = control
        .node
        .deliver_pending_mailbox_reports(None, 16)
        .await
        .unwrap();
    assert!(empty.recorded.is_empty() && empty.deferred.is_empty());
    assert_eq!(
        std::fs::read_dir(control.fixture.join("runtime-attempts"))
            .unwrap()
            .count(),
        1
    );
    // completed::positive already consumed and verified the actual TLS stop
    // and direct child wait. Its once-only finish must not run a second time.
    drop(control.tls.take());
    control.writer.close().await;
    println!("mailbox composed controller witness: case={case:?}; actual Node start/Call/source0/worker0/root joins/frozen original/outbox; full answer or sticky unknown, canceled HTTP/receipt SQL fault/same-id retry/Offline replay, first acceptance and local accounting unchanged; loopback service, no central reply/ACK/full qualification");
}
