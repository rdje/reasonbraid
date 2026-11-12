//! Actual original admission refusals/cancellation; positive TLS boundary stays next.
use super::*;

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; original source grant refusal/current SQL"]
async fn original_mailbox_source_admission_refusal_and_cancellation_keep_original_claim() {
    let artifacts = std::env::var("REASONBRAID_NATIVE_MAILBOX_ARTIFACTS")
        .expect("explicit pinned mailbox artifact");
    let assets = std::env::var("REASONBRAID_NATIVE_GUEST_ASSETS")
        .unwrap_or_else(|_| "target/harness-gateway-probes/assets".into());
    crate::configuration_path::relative(&artifacts).unwrap();
    crate::configuration_path::relative(&assets).unwrap();
    for case in [
        ExecutionCase::SourceDispatchDenied,
        ExecutionCase::SourceDispatchRevoked,
        ExecutionCase::SourceDispatchCanceled,
    ] {
        run_case(&assets, &artifacts, false, Some(case)).await;
    }
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    writer: &sqlx::SqlitePool,
    context: &Context<'_>,
    case: ExecutionCase,
) {
    let cut = consumer.monotonic_deadline();
    assert!(matches!(
        consumer.check_source_dispatch().await,
        Err(MailboxHostError::SourceDispatchIncomplete)
    ));
    assert!(matches!(
        context
            .foreign
            .publish_mailbox_source_dispatch(consumer)
            .await,
        Err(MailboxHostError::ForeignOriginal)
    ));
    assert!(consumer.source_dispatch_server_check_data().is_none());
    assert!(consumer.source_dispatch_failure().is_none());
    consumer.assert_no_dispatch_for_test();
    if case == ExecutionCase::SourceDispatchCanceled {
        let block = writer.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut publishing = Box::pin(context.node.publish_mailbox_source_dispatch(consumer));
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut publishing)
                .await
                .is_err()
        );
        drop(publishing);
        block.rollback().await.unwrap();
        assert!(consumer.source_dispatch_server_check_data().is_none());
        assert!(consumer.source_dispatch_failure().is_none());
        assert!(matches!(
            consumer.check_source_dispatch().await,
            Err(MailboxHostError::SourceDispatchIncomplete)
        ));
    } else {
        let Err(MailboxHostError::SourceDispatchFailed(first)) =
            context.node.publish_mailbox_source_dispatch(consumer).await
        else {
            panic!("actual fresh original source admission refusal required");
        };
        if case == ExecutionCase::SourceDispatchDenied {
            assert!(matches!(&*first, MailboxHostError::SourceDispatchRefused));
            assert!(matches!(
                consumer
                    .source_dispatch_server_check_data()
                    .unwrap()
                    .result(),
                crate::MailboxWireMetadataResult::NotFound {}
            ));
        } else {
            assert!(matches!(&*first, MailboxHostError::Budget(_)));
            assert!(matches!(
                consumer
                    .source_dispatch_server_check_data()
                    .unwrap()
                    .result(),
                crate::MailboxWireMetadataResult::StartChecked { .. }
            ));
            private_json(context.policy_path, context.policy_data);
        }
        assert!(Arc::ptr_eq(
            &first,
            &consumer.source_dispatch_failure().unwrap()
        ));
        let Err(MailboxHostError::SourceDispatchFailed(retained)) =
            consumer.check_source_dispatch().await
        else {
            panic!("same original first source admission cause required");
        };
        assert!(Arc::ptr_eq(&first, &retained));
    }
    assert!(matches!(
        context.node.publish_mailbox_source_dispatch(consumer).await,
        Err(MailboxHostError::SourceDispatchClaimed)
    ));
    consumer.assert_no_dispatch_for_test();
    assert_eq!(consumer.monotonic_deadline(), cut);
    println!("mailbox original source admission witness: actual original producer-backed Ready/Node; foreign same-label Node refuses before claim, original claim spent before SQL/fresh CheckStart, actual central denial or post-capture local revoke retains first cause, canceled initial SQL has no fresh metadata/native writer/Dispatch bytes; first cut/full hold unchanged; case={case:?}");
}

pub(super) fn assert_closed(
    consumer: &crate::PreparedMailboxHostConsumer,
    case: ExecutionCase,
    first: Option<Arc<MailboxHostError>>,
) {
    consumer.assert_no_dispatch_for_test();
    if case.refuses_source_dispatch() {
        assert!(Arc::ptr_eq(
            &first.unwrap(),
            &consumer.source_dispatch_failure().unwrap()
        ));
    } else {
        assert!(first.is_none() && consumer.source_dispatch_failure().is_none());
    }
    println!("mailbox original source refused/canceled admission joined: same original first cause/incomplete claim, no native publisher or Dispatch; root joins actual source/clock/preparation/Ready/drain and worker before key closure; case={case:?}");
}
