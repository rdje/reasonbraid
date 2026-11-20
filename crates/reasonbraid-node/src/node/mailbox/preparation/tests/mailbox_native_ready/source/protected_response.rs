//! Actual protected body/private reply/FIFO/full answer; no outer accounting proof.
use super::*;

pub(super) fn full_answer() -> String {
    let answer = format!("\r\n{}\t x\r\n", "\u{20ac}".repeat(21843));
    assert_eq!(answer.len(), 65536);
    assert!(std::str::from_utf8(&answer.as_bytes()[..1500]).is_err());
    answer
}

pub(super) async fn native(case: ExecutionCase) {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case(&assets, &artifacts, false, Some(case)).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original full protected response/65536 UTF8 answer"]
async fn original_mailbox_protected_response_full_answer_preserves_every_byte() {
    native(ExecutionCase::SourceResponseFull).await;
}
#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original full answer/canceled receipt/key joins"]
async fn original_mailbox_protected_response_full_answer_observer_loss_retains_original_custody() {
    native(ExecutionCase::SourceResponseFullCanceled).await;
}
#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual partial TLS body/source EOF refusal"]
async fn original_mailbox_protected_response_partial_body_refuses_original_completion() {
    native(ExecutionCase::SourceResponsePartial).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original unknown usage/source0/joins/full holds"]
async fn original_mailbox_nullable_usage_unknown_remains_unknown_after_original_completion() {
    native(ExecutionCase::SourceUsageUnknown).await;
}
#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original reported zero/source0/joins/full holds"]
async fn original_mailbox_nullable_usage_zero_remains_reported_zero_without_refund() {
    native(ExecutionCase::SourceUsageZero).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original input over-bound report/refusal/joins"]
async fn original_mailbox_over_bound_usage_input_refuses_original_completion() {
    native(ExecutionCase::SourceUsageOverInput).await;
}
#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original output over-bound report/refusal/joins"]
async fn original_mailbox_over_bound_usage_output_refuses_original_completion() {
    native(ExecutionCase::SourceUsageOverOutput).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual source EOF/canceled completion and host cleanup observers"]
async fn original_mailbox_protected_response_partial_observer_loss_retains_native_error() {
    native(ExecutionCase::SourceResponsePartialObserverLost).await;
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
    case: ExecutionCase,
) {
    let cut = consumer.monotonic_deadline();
    super::worker_terminal::unclaimed(consumer, context.node, context.foreign).await;
    assert!(matches!(
        consumer.check_source_completion().await,
        Err(MailboxHostError::SourceCompletionIncomplete)
    ));
    assert!(matches!(
        context
            .foreign
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceDispatchIncomplete)
    ));
    assert!(consumer.source_completion_failure().is_none());
    context.tls.as_deref_mut().unwrap().arm();
    context
        .node
        .publish_mailbox_source_dispatch(consumer)
        .await
        .unwrap();
    if case.known_report() {
        super::known::run(consumer, context, case).await;
        return;
    }
    if case == ExecutionCase::CompletedPolicyChanged {
        super::completion_current_guards::run(consumer, context).await;
        return;
    }
    if case == ExecutionCase::CompletedRequestReplaced {
        super::completion_current_guards::request_replaced(consumer, context).await;
        return;
    }
    if matches!(
        case,
        ExecutionCase::CompletedSelectedCertificateReplaced
            | ExecutionCase::CompletedWorkCertificateReplaced
    ) {
        super::completion_current_guards::certificate_replaced(consumer, context, case).await;
        return;
    }
    if case == ExecutionCase::CompletedCallIndexChanged {
        super::completion_current_guards::call_index_changed(consumer, context).await;
        return;
    }
    if case == ExecutionCase::CompletedInputOwnerChanged {
        super::completion_current_guards::input_owner_changed(consumer, context).await;
        return;
    }
    if case == ExecutionCase::CompletedNodeOffline {
        super::completion_current_guards::node_offline(consumer, context).await;
        return;
    }
    if case.completed_session_change() {
        super::completion_session_guards::run(consumer, context, case).await;
        return;
    }
    if case.over_bound_usage() {
        let Err(MailboxHostError::SourceCompletionFailed(first)) =
            super::completed::receive_after_release(consumer, context).await
        else {
            panic!("actual over-bound original report must refuse");
        };
        assert!(matches!(&*first, MailboxHostError::SourceCompletionRefused));
        assert_eq!(consumer.source_exit_for_test(), Some(0));
        let expected = if case == ExecutionCase::SourceUsageOverInput {
            (1, Some(11), Some(1))
        } else {
            (1, Some(1), Some(2049))
        };
        let (response_bytes, response_sha256) = context.tls.as_deref().unwrap().response_data();
        consumer
            .assert_physical_source_report_for_test(expected, (response_bytes, &response_sha256));
        let Err(MailboxHostError::SourceCompletionFailed(retained)) =
            consumer.check_source_completion().await
        else {
            panic!("first original completion refusal must remain");
        };
        assert!(Arc::ptr_eq(&first, &retained));
        assert!(matches!(
            context
                .node
                .receive_mailbox_source_completion(consumer)
                .await,
            Err(MailboxHostError::SourceCompletionClaimed)
        ));
        let Err(MailboxHostError::SourceCompletionFailed(worker_first)) = context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await
        else {
            panic!("unaccepted source must refuse original worker claim");
        };
        assert!(Arc::ptr_eq(&first, &worker_first));
        assert!(consumer.source_completion_response_data().is_none());
        assert!(consumer.source_completion_usage_data().is_none());
        assert!(consumer.worker_completion_answer_data().is_none());
        assert!(consumer.worker_completion_failure().is_none());
        assert!(matches!(
            consumer.check_worker_completion().await,
            Err(MailboxHostError::WorkerCompletionIncomplete)
        ));
        assert_eq!(consumer.monotonic_deadline(), cut);
        println!("mailbox original over-bound usage witness: case={case:?}; actual TLS/source0/joined physical report={expected:?} response_bytes={response_bytes} response_sha256={response_sha256} preserved without clamping; same original Node/completion refuses SourceCompletionRefused/first Arc/spent claim/no accepted source response or usage; worker factory retains same source cause before claim/no answer/worker failure, unchanged cut/full holds/no reports/settlement/refund");
        return;
    }
    if case.nullable_usage() {
        super::completed::positive(consumer, context).await;
        let expected = if case == ExecutionCase::SourceUsageUnknown {
            (1, None, None)
        } else {
            (1, Some(0), Some(0))
        };
        assert_eq!(consumer.source_completion_usage_data(), Some(expected));
        assert!(consumer.worker_completion_answer_data().is_none());
        assert!(consumer.worker_completion_failure().is_none());
        assert!(matches!(
            consumer.check_worker_completion().await,
            Err(MailboxHostError::WorkerCompletionIncomplete)
        ));
        assert_eq!(consumer.monotonic_deadline(), cut);
        println!("mailbox original nullable usage witness: case={case:?}; actual held TLS/source0/native/current original Node completion reports={expected:?}; totals/details do not fill missing counts, integer zero stays reported zero; same original Call/cut, no worker acceptance/outer terminal/report/settlement/refund, full holds retained through actual root joins");
        return;
    }
    if case.full_answer() {
        super::completed::positive(consumer, context).await;
        let expected = full_answer();
        let (response_bytes, response_sha256) = context.tls.as_deref().unwrap().response_data();
        assert!(response_bytes > 65536);
        if case == ExecutionCase::SourceResponseFull {
            super::worker_terminal::accepted_answer(consumer, context.node, &expected).await;
        } else {
            super::worker_terminal::canceled_answer(consumer, context.node, &expected).await;
        }
        assert_eq!(consumer.monotonic_deadline(), cut);
        println!("mailbox original protected full response witness: case={case:?}; actual TLS POST/held release/source0 and response packet bytes={response_bytes} sha256={response_sha256} match original source completion; original fixed worker private reply full digest/EOF and same VM FIFO/joins produce exact65536 UTF8 bytes including CRLF/tab/edge spaces and split scalar, worker0; accepted or canceled original claim as selected, actual native/key/root cleanup/full holds/no reports, same first cut; no outer terminal/accounting/refund proof");
        return;
    }
    if case == ExecutionCase::SourceResponsePartialObserverLost {
        super::completion_observer_loss::run(consumer, context).await;
        return;
    }
    context.tls.as_deref_mut().unwrap().post_arrived();
    let stopped = context.tls.as_deref_mut().unwrap().finish().unwrap();
    tls::assert_stopped(&stopped);
    super::completed::refused(consumer, context).await;
    let source_first = consumer.source_completion_failure().unwrap();
    let Err(MailboxHostError::SourceCompletionFailed(retained)) = context
        .node
        .receive_mailbox_worker_completion(consumer)
        .await
    else {
        panic!("unaccepted source must refuse original worker claim");
    };
    assert!(Arc::ptr_eq(&source_first, &retained));
    assert!(
        consumer.worker_completion_answer_data().is_none()
            && consumer.worker_completion_failure().is_none()
    );
    assert!(matches!(
        consumer.check_worker_completion().await,
        Err(MailboxHostError::WorkerCompletionIncomplete)
    ));
    super::completion_first_cause::run(consumer, context).await;
    context
        .tls
        .as_deref()
        .unwrap()
        .assert_partial_source_trace();
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original partial protected response witness: exact actual TLS POST/partial response write then protected provider response refused in original source trace; actual source EOF first cause/spent source claim/Dispatch historical, no source report or original worker acceptance/answer, original key/native/root cleanup/full holds; no missing bytes classified as success/unused/refund");
}
