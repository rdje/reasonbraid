use super::*;
use crate::{MailboxHostStartupPhase, MailboxLiveStage, NodeState};
use reasonbraid_core::MailboxCommandId;
use std::time::Duration;

pub(in crate::node::mailbox) async fn assert_unknown_report(
    node: Node,
    foreign: Node,
    intent: super::super::MailboxHostLocalIntent,
    unconfirmed: MailboxCommandId,
    writer: sqlx::SqlitePool,
) {
    let host = intent.attachment();
    let command = host.local_hold().command_id;
    let before = node.pending_mailbox_host(unconfirmed).await.unwrap();
    assert!(matches!(
        foreign.record_mailbox_host_unknown(&host).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(matches!(
        node.record_mailbox_host_unknown(&before).await,
        Err(MailboxHostError::DispatchUnconfirmed)
    ));
    assert!(!before.host.context.closing.load(Ordering::Acquire));
    assert!(node
        .journal
        .mailbox_report(unconfirmed)
        .await
        .unwrap()
        .is_none());

    let hold = host.local_hold().clone();
    let parts = host.original_data().command().as_parts();
    let input = parts.input.as_parts();
    let root = node
        .journal
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &parts.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    let calls = || {
        sqlx::query_as::<_, (String, i64, i64, i64, i64, i64, i64)>(
            "SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes \
             FROM mailbox_host_call_holds WHERE command_id=? ORDER BY call_id",
        )
        .bind(command.to_string())
        .fetch_all(&writer)
    };
    let held_calls = calls().await.unwrap();
    assert_eq!(held_calls.len(), 1);
    assert_eq!(
        host.local_startup_phase(),
        MailboxHostStartupPhase::Unclaimed
    );

    // Actual report writer waits on this independent SQLite connection. Offline
    // does not prevent conservative reporting or turn it into current admission.
    *node.state.write().await = NodeState::Offline;
    let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let controller = node.clone();
    let alias = node.pending_mailbox_host(command).await.unwrap();
    let mut pending =
        tokio::spawn(async move { controller.record_mailbox_host_unknown(&alias).await });
    tokio::time::timeout(Duration::from_secs(5), async {
        while host.local_phase().await != MailboxHostLocalPhase::TerminalClaimed {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut pending)
            .await
            .is_err()
    );
    assert!(matches!(
        host.check_preparation().await,
        Err(MailboxHostError::Closing)
    ));
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    block.rollback().await.unwrap();
    assert_eq!(
        host.local_phase().await,
        MailboxHostLocalPhase::TerminalClaimed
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
    assert!(!first.recorded);
    assert_eq!(
        node.inspect_mailbox_original(command).await.unwrap().live,
        Some(MailboxLiveStage::HostTerminalPending)
    );

    let saved = node.record_mailbox_host_unknown(&host).await.unwrap();
    assert!(
        first.matches_saved(&saved),
        "retry must persist the first event/report/time"
    );
    assert_eq!(saved.report.usage, None);
    assert_eq!(
        saved.report.outcome,
        MailboxOutcome::OutcomeUnknown {
            reason: MailboxUnknownReason::CompletionUnavailable
        }
    );
    assert_eq!(
        node.record_mailbox_host_unknown(&host).await.unwrap(),
        saved
    );
    assert_eq!(
        host.local_phase().await,
        MailboxHostLocalPhase::TerminalRecorded
    );
    assert_eq!(
        node.inspect_mailbox_original(command).await.unwrap().live,
        Some(MailboxLiveStage::HostOutcomeUnknown)
    );
    let attempt = node
        .journal
        .mailbox_attempt(command)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(attempt.status, ProviderAttemptState::OutcomeUnknown);
    assert_eq!(attempt.transitions.len(), 3);
    assert_eq!(
        node.journal
            .mailbox_local_hold(command)
            .await
            .unwrap()
            .unwrap(),
        hold
    );
    assert_eq!(
        node.journal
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
    assert_eq!(calls().await.unwrap(), held_calls);
    assert!(matches!(
        host.record_local_start_intent().await,
        Err(MailboxHostError::Closing)
    ));
    assert!(matches!(
        intent
            .prepare_local_startup("target/unopened-preparation/startup.json")
            .await,
        Err(MailboxHostError::Closing)
    ));
    // An existing actual intent still has no permission after terminal choice.
    assert!(matches!(
        intent.check_local().await,
        Err(MailboxHostError::Closing)
    ));
    assert_eq!(
        host.local_startup_phase(),
        MailboxHostStartupPhase::Unclaimed
    );
    *node.state.write().await = NodeState::Schedulable;
    println!("mailbox unknown terminal witness: actual Node/host provenance, Prepared refusal, first event/report/time survives canceled SQLite writer, retry persists exactly once while Offline, OutcomeUnknown keeps full root and call holds; no start, ACK, usage settlement or native-join proof");
}
