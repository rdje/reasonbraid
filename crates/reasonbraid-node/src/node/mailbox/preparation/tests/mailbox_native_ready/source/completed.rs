//! Actual original completion/refusal, never copied source/answer DATA.
use super::*;

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original source completion EOF/first cause/joins"]
async fn original_mailbox_source_completion_eof_preserves_original_claim_and_full_holds() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::SourceCompletionEof),
    )
    .await;
}
#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; actual original source0/TLS completion agreement"]
async fn original_mailbox_source_completion_releases_tls_and_agrees_after_source_exit() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    run_case(
        &assets,
        &artifacts,
        false,
        Some(ExecutionCase::SourceCompletionTls),
    )
    .await;
}

pub(super) fn assert_report(
    consumer: &crate::PreparedMailboxHostConsumer,
    fixture: &tls::TlsFixture,
) {
    // Independently hash the held fixture packet; these labels never enter an
    // original receipt factory or construct source/worker provenance.
    let (bytes, digest) = fixture.response_data();
    assert_eq!(
        consumer.source_completion_response_data(),
        Some((bytes, digest.as_str()))
    );
    assert_eq!(
        consumer.source_completion_usage_data(),
        Some(fixture.expected_usage())
    );
}

pub(super) async fn receive_after_release(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) -> Result<(), MailboxHostError> {
    context.tls.as_deref_mut().unwrap().post_arrived();
    let live_before_release = consumer.source_exit_for_test().is_none();
    let mut receiving = Box::pin(context.node.receive_mailbox_source_completion(consumer));
    let pending = tokio::time::timeout(Duration::from_millis(10), &mut receiving).await;
    // Always release and consume the actual fixture before asserting a missed
    // witness. This does not replace the original receive future or its cut.
    let stopped = context.tls.as_deref_mut().unwrap().finish();
    let (was_pending, result) = match pending {
        Ok(result) => (false, result),
        Err(_) => (true, receiving.await),
    };
    tls::assert_stopped(&stopped.unwrap());
    assert!(live_before_release && was_pending);
    result
}

pub(super) async fn positive(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    receive_after_release(consumer, context)
        .await
        .expect("actual original source0 completion agreement");
    consumer.check_source_completion().await.unwrap();
    assert_eq!(consumer.source_exit_for_test(), Some(0));
    assert_report(consumer, context.tls.as_deref().unwrap());
    // A joined successful source is no longer live. Terminal agreement must
    // remain valid without turning that liveness refusal into a first failure.
    assert!(
        matches!(consumer.check_local().await, Err(MailboxHostError::Source(error))
        if error.kind() == std::io::ErrorKind::BrokenPipe)
    );
    consumer.check_source_completion().await.unwrap();
    assert!(consumer.source_completion_failure().is_none());
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    let (response_bytes, response_sha256) = context.tls.as_deref().unwrap().response_data();
    let (calls, input_tokens, output_tokens) = context.tls.as_deref().unwrap().expected_usage();
    println!("mailbox original positive completion witness: held actual TLS POST with live original source; same original completion future registered/pending before fixture EOF release/actual fixture join; actual source0/native reader/source joins and current Node/request/budget/Dispatch/pin/first-cut agreement; response_bytes={response_bytes} response_sha256={response_sha256} calls={calls} input_tokens={input_tokens:?} output_tokens={output_tokens:?}; source-liveness check BrokenPipe while current completion still succeeds, no new grant/hold/cut/FIFO/outer terminal/refund proof");
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
    case: ExecutionCase,
) {
    let cut = consumer.monotonic_deadline();
    if case.protected_response() {
        super::protected_response::run(consumer, context, case).await;
        return;
    }
    if matches!(
        case,
        ExecutionCase::SourceWorkerTerminalCanceled | ExecutionCase::SourceWorkerCompletionTls
    ) {
        super::worker_terminal::unclaimed(consumer, context.node, context.foreign).await;
    }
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
    assert!(consumer.source_completion_failure().is_none());
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceDispatchIncomplete)
    ));
    // Missing Dispatch does not construct/spend a completion claim.
    if matches!(
        case,
        ExecutionCase::SourceCompletionTls
            | ExecutionCase::SourceWorkerTerminalCanceled
            | ExecutionCase::SourceWorkerCompletionTls
    ) {
        context.tls.as_deref_mut().unwrap().arm();
    }
    context
        .node
        .publish_mailbox_source_dispatch(consumer)
        .await
        .unwrap();
    if matches!(
        case,
        ExecutionCase::SourceCompletionTls
            | ExecutionCase::SourceWorkerTerminalCanceled
            | ExecutionCase::SourceWorkerCompletionTls
    ) {
        positive(consumer, context).await;
        if case == ExecutionCase::SourceWorkerTerminalCanceled {
            super::worker_terminal::canceled(consumer, context.node).await;
        } else if case == ExecutionCase::SourceWorkerCompletionTls {
            super::worker_terminal::accepted(consumer, context.node).await;
        }
        assert_eq!(consumer.monotonic_deadline(), cut);
        return;
    }
    refused(consumer, context).await;
}

pub(super) async fn refused(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
) {
    let cut = consumer.monotonic_deadline();
    let Err(MailboxHostError::SourceCompletionFailed(first)) = context
        .node
        .receive_mailbox_source_completion(consumer)
        .await
    else {
        panic!("actual original completion EOF refusal required");
    };
    let MailboxHostError::Source(error) = &*first else {
        panic!("actual source failure required: {first:?}");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
    assert!(Arc::ptr_eq(
        &first,
        &consumer.source_completion_failure().unwrap()
    ));
    let Err(MailboxHostError::SourceCompletionFailed(retained)) =
        consumer.check_source_completion().await
    else {
        panic!("same original completion failure required");
    };
    assert!(Arc::ptr_eq(&first, &retained));
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(consumer.source_dispatch_failure().is_none());
    assert!(matches!(
        consumer
            .source_dispatch_server_check_data()
            .unwrap()
            .result(),
        crate::MailboxWireMetadataResult::StartChecked { .. }
    ));
    assert!(
        consumer.source_completion_response_data().is_none()
            && consumer.source_completion_usage_data().is_none()
    );
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original completion EOF witness: same actual Node/request/budget/source/Ready/Dispatch/first cut; foreign Node refuses before claim, missing Dispatch does not spend completion; actual native source EOF retains first UnexpectedEof and spent original completion claim; no received metadata/report/renewed CheckStart/hold/cut/refund; completed Dispatch remains historical success");
}
