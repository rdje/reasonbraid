//! Original completed DATA does not bypass the captured channel-pair fence.
use super::*;
use std::error::Error;
use std::io;

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; token replacement after actual source0/worker0"]
async fn original_mailbox_current_session_token_change_retains_guard_refusal() {
    super::protected_response::native(ExecutionCase::CompletedSessionTokenChanged).await;
}

#[tokio::test]
#[ignore = "optimized Rust, pinned assets/RAM admission; epoch replacement after actual source0/worker0"]
async fn original_mailbox_current_session_epoch_change_retains_guard_refusal() {
    super::protected_response::native(ExecutionCase::CompletedSessionEpochChanged).await;
}

fn assert_refusal(result: Result<(), MailboxHostError>, expected: &Arc<io::Error>) {
    let Err(MailboxHostError::Source(error)) = result else {
        panic!("original current session must refuse Source: {result:?}");
    };
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    let mut cause: Option<&(dyn Error + 'static)> = Some(&error);
    let mut retained = false;
    for _ in 0..16 {
        let Some(actual) = cause else { break };
        if let Some(io_error) = actual.downcast_ref::<io::Error>() {
            retained |= std::ptr::eq(io_error, expected.as_ref());
            cause = io_error
                .get_ref()
                .map(|inner| inner as &(dyn Error + 'static));
        } else if let Some(shared) = actual.downcast_ref::<Arc<io::Error>>() {
            cause = Some(shared.as_ref());
        } else {
            cause = actual.source();
        }
    }
    assert!(
        retained,
        "same actual original guard error required: {error}"
    );
}

pub(super) fn assert_cleanup(
    consumer: &crate::PreparedMailboxHostConsumer,
    result: Result<(), MailboxHostError>,
) {
    let first = consumer.source_native_failure_for_test().unwrap();
    assert_refusal(result, &first);
    assert_eq!(consumer.source_exit_for_test(), Some(0));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    println!("mailbox original session root witness: same actual retained PermissionDenied/SessionChanged guard cause survives root cleanup, source0/worker0/all native jobs joined/key Closed; previously accepted history unchanged/no historical first failure rewritten/full holds/zero reports");
}

pub(super) async fn run(
    consumer: &crate::PreparedMailboxHostConsumer,
    context: &mut Context<'_>,
    case: ExecutionCase,
) {
    let cut = consumer.monotonic_deadline();
    super::completed::positive(consumer, context).await;
    super::worker_terminal::accepted(consumer, context.node).await;
    assert!(consumer.source_native_failure_for_test().is_none());
    let report = consumer.source_completion_response_data().unwrap();
    let usage = consumer.source_completion_usage_data().unwrap();
    let answer = consumer.worker_completion_answer_data().unwrap();
    match case {
        ExecutionCase::CompletedSessionTokenChanged => context
            .node
            .channel()
            .install_mailbox_lease_for_test("controlled-post-completion-token".into(), 7),
        ExecutionCase::CompletedSessionEpochChanged => context
            .node
            .channel()
            .install_mailbox_lease_for_test(TOKEN.into(), 8),
        _ => panic!("fixed token/epoch session control required"),
    }
    let source = consumer.check_source_completion().await;
    let worker = consumer.check_worker_completion().await;
    // Restore the fixture pair before assertions. This never clears the actual
    // process's retained guard failure or reissues any original claim.
    context
        .node
        .channel()
        .install_mailbox_lease_for_test(TOKEN.into(), 7);
    let first = consumer.source_native_failure_for_test().unwrap();
    assert_eq!(first.kind(), io::ErrorKind::PermissionDenied);
    assert!(matches!(
        first
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<crate::MailboxExchangeError>()),
        Some(crate::MailboxExchangeError::SessionChanged)
    ));
    assert_refusal(source, &first);
    assert_refusal(worker, &first);
    assert_refusal(consumer.check_source_completion().await, &first);
    assert_refusal(consumer.check_worker_completion().await, &first);
    assert!(Arc::ptr_eq(
        &first,
        &consumer.source_native_failure_for_test().unwrap()
    ));
    assert_eq!(consumer.source_completion_response_data(), Some(report));
    assert_eq!(consumer.source_completion_usage_data(), Some(usage));
    assert!(std::ptr::eq(
        consumer.worker_completion_answer_data().unwrap(),
        answer
    ));
    assert!(consumer.source_completion_failure().is_none());
    assert!(consumer.worker_completion_failure().is_none());
    assert_eq!(consumer.monotonic_deadline(), cut);
    assert!(matches!(
        context
            .node
            .receive_mailbox_source_completion(consumer)
            .await,
        Err(MailboxHostError::SourceCompletionClaimed)
    ));
    assert!(matches!(
        context
            .node
            .receive_mailbox_worker_completion(consumer)
            .await,
        Err(MailboxHostError::WorkerCompletionClaimed)
    ));
    println!("mailbox original joined current-session witness: case={case:?}; actual source0/worker0/accepted history precede changed token at epoch7 or epoch8 with same token; both current completions refuse Source PermissionDenied with typed SessionChanged and same actual retained guard cause; restoring old tuple does not clear that cause/recover validation, historical response/usage/answer and absent historical first failures unchanged/same cut/spent claims; no signed re-handshake/new owner/work/Dispatch/hold/report/refund proof; actual root consumes same guard refusal and all joins/key closure follows");
}
