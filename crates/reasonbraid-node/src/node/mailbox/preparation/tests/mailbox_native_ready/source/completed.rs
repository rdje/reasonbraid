//! Actual original completion refusal, never copied source/answer DATA.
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
pub(super) async fn run(consumer: &crate::PreparedMailboxHostConsumer, context: &Context<'_>) {
    let cut = consumer.monotonic_deadline();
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
    context
        .node
        .publish_mailbox_source_dispatch(consumer)
        .await
        .unwrap();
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
