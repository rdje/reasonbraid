//! Actual Node terminal reports from original source/worker joins and conservative local accounting.
use super::*;
use reasonbraid_core::{MailboxOutcome, MailboxUnknownReason, MailboxUsage};

#[tokio::test]
#[ignore = "requires optimized Rust (--release), pinned assets/RAM admission; original Node known result/nullable usage/joins"]
async fn original_mailbox_node_known_report_requires_completion_and_preserves_first_result() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS").unwrap();
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    for case in [
        ExecutionCase::KnownReport,
        ExecutionCase::KnownReportUnknownUsage,
        ExecutionCase::KnownReportZeroUsage,
        ExecutionCase::KnownReportPriorUnknown,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
    case: ExecutionCase,
) {
    assert!(matches!(
        context.foreign.record_mailbox_host_known(consumer).await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(matches!(
        context.node.record_mailbox_host_known(consumer).await,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    super::completed::positive(consumer, context).await;
    let expected = if case == ExecutionCase::KnownReport {
        super::protected_response::full_answer()
    } else {
        "reasonbraid synthetic startup response".into()
    };
    super::worker_terminal::accepted_answer(consumer, context.node, &expected).await;
    let call = consumer.worker_completion_answer_data().unwrap();
    let host = context.cleanup_host.unwrap();
    let command = host.local_hold().command_id;
    let original = host.original_data().command().as_parts();
    let input = original.input.as_parts();
    let mut root = context
        .node
        .journal
        .mailbox_local_root(
            input.tenant_id,
            input.recipient_role,
            &original.root.root_message_id,
        )
        .await
        .unwrap()
        .unwrap();
    let holds = sqlx::query_as::<_, (String, i64, i64, i64, i64, i64, i64)>(
        "SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id")
        .fetch_all(context.writer).await.unwrap();
    let cut = consumer.monotonic_deadline();
    *context.node.state.write().await = NodeState::Offline;
    assert!(matches!(
        context.node.record_mailbox_host_known(consumer).await,
        Err(MailboxHostError::NotSchedulable)
    ));
    assert!(context
        .node
        .journal
        .mailbox_report(command)
        .await
        .unwrap()
        .is_none());
    *context.node.state.write().await = NodeState::Schedulable;
    let prior = if case == ExecutionCase::KnownReportPriorUnknown {
        Some(
            context
                .node
                .record_mailbox_host_unknown(&host)
                .await
                .unwrap(),
        )
    } else {
        None
    };
    let saved = if case == ExecutionCase::KnownReportUnknownUsage {
        crate::node::mailbox::host::assert_known_write_retry(
            context.node,
            &[consumer],
            &host,
            context.writer,
        )
        .await
    } else {
        context
            .node
            .record_mailbox_host_known(consumer)
            .await
            .unwrap()
    };
    if let Some(first) = prior {
        assert_eq!(saved, first);
        assert_eq!(
            saved.report.outcome,
            MailboxOutcome::OutcomeUnknown {
                reason: MailboxUnknownReason::CompletionUnavailable
            }
        );
        assert_eq!(saved.report.usage, None);
        host.finish_local_startup_cleanup().await.unwrap();
    } else {
        let MailboxOutcome::Answer { body } = &saved.report.outcome else {
            panic!("actual original bounded answer required");
        };
        assert_eq!(body.as_str(), expected);
        assert_eq!(
            host.local_startup_cleanup_phase(),
            crate::MailboxHostStartupCleanupPhase::Joined
        );
        let (calls, input_tokens, output_tokens) = context.tls.as_deref().unwrap().expected_usage();
        assert_eq!(
            saved.report.usage,
            Some(MailboxUsage {
                calls: Some(calls),
                input_tokens,
                output_tokens,
                wall_clock_seconds: None
            })
        );
    }
    if case != ExecutionCase::KnownReportPriorUnknown {
        let (calls, input_tokens, output_tokens) = context.tls.as_deref().unwrap().expected_usage();
        root.held.calls = 0;
        if input_tokens.is_some() {
            root.held.input_tokens = 0;
        }
        if output_tokens.is_some() {
            root.held.output_tokens = 0;
        }
        root.charged = reasonbraid_core::MailboxResources {
            calls,
            input_tokens: input_tokens.unwrap_or(0),
            output_tokens: output_tokens.unwrap_or(0),
            wall_clock_seconds: 0,
        };
        root.slots -= 1;
    }
    assert!(std::ptr::eq(
        consumer.worker_completion_answer_data().unwrap(),
        call
    ));
    assert!(consumer.check_worker_completion().await.is_err());
    *context.node.state.write().await = NodeState::Offline;
    assert_eq!(
        context
            .node
            .record_mailbox_host_known(consumer)
            .await
            .unwrap(),
        saved
    );
    assert_eq!(
        context
            .node
            .record_mailbox_host_unknown(&host)
            .await
            .unwrap(),
        saved
    );
    *context.node.state.write().await = NodeState::Schedulable;
    let inspected = context
        .node
        .inspect_mailbox_original(command)
        .await
        .unwrap();
    assert_eq!(
        inspected.live,
        Some(if case == ExecutionCase::KnownReportPriorUnknown {
            crate::MailboxLiveStage::HostOutcomeUnknown
        } else {
            crate::MailboxLiveStage::HostCompleted
        })
    );
    assert_eq!(
        context
            .node
            .journal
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
    assert_eq!(sqlx::query_as::<_, (String, i64, i64, i64, i64, i64, i64)>(
        "SELECT call_id,calls,input_tokens,output_tokens,wall_clock_seconds,request_bytes,response_bytes FROM mailbox_host_call_holds ORDER BY call_id")
        .fetch_all(context.writer).await.unwrap(), holds);
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert_eq!(
        context
            .node
            .journal
            .mailbox_report(command)
            .await
            .unwrap()
            .unwrap(),
        saved
    );
    println!("mailbox Node known report witness: case={case:?}; foreign/incomplete refuses; actual TLS/source0/worker0/VM/reader joins and original current completion, exact full answer/nullable usage; first report replay after cleanup/Offline, prior unknown immutable, known dimensions charged once, unknown dimensions retained, known slot released versus prior unknown full hold/slot, immutable call maxima and cut; no ACK/report delivery/full feature qualification");
}
